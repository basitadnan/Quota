use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::model::{normalize_model, zcode_variant, UsageEvent};
use crate::Result;

pub fn scan(path: &Path) -> Result<Vec<UsageEvent>> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(5))?;

    let mut stmt = conn.prepare(
        "SELECT logical_request_id, started_at, provider_id, model_id, variant, \
         input_tokens, output_tokens, reasoning_tokens, cache_creation_input_tokens, cache_read_input_tokens \
         FROM model_usage WHERE status = 'completed'",
    )?;
    let mut rows = stmt.query([])?;
    let mut seen_request_ids = HashSet::new();
    let mut events = Vec::new();
    while let Some(row) = rows.next()? {
        let request_id: String = row.get(0)?;
        let ts_ms: i64 = row.get(1)?;
        let provider_id: Option<String> = row.get(2)?;
        let model_id: Option<String> = row.get(3)?;
        let variant: Option<String> = row.get(4)?;
        let input_tokens: i64 = row.get(5)?;
        let output_tokens: i64 = row.get(6)?;
        let reasoning_tokens: i64 = row.get(7)?;
        let cache_write: i64 = row.get(8)?;
        let cache_read: i64 = row.get(9)?;
        if let Some(event) = build_event(
            &request_id,
            ts_ms,
            provider_id.as_deref(),
            model_id.as_deref(),
            variant.as_deref(),
            input_tokens,
            output_tokens,
            reasoning_tokens,
            cache_write,
            cache_read,
        ) {
            // One logical request can surface more than once; count it once.
            if seen_request_ids.insert(event.request_id.clone()) {
                events.push(event);
            }
        }
    }
    Ok(events)
}

#[allow(clippy::too_many_arguments)]
fn build_event(
    request_id: &str,
    ts_ms: i64,
    provider_id: Option<&str>,
    model_id: Option<&str>,
    variant: Option<&str>,
    input_tokens: i64,
    output_tokens: i64,
    reasoning_tokens: i64,
    cache_write: i64,
    cache_read: i64,
) -> Option<UsageEvent> {
    // ZCode input includes cache reads and output includes reasoning.
    let reasoning = reasoning_tokens.max(0);
    let cache_read = cache_read.max(0);
    let cache_write = cache_write.max(0);
    let new_input = (input_tokens - cache_read).max(0);
    let output = (output_tokens - reasoning).max(0);
    if new_input + cache_read + cache_write + output + reasoning == 0 {
        return None;
    }

    let model_id = model_id.filter(|s| !s.is_empty()).unwrap_or("unknown");
    let (model_key, model_name) = normalize_model(model_id);

    Some(UsageEvent {
        tool: "zcode".to_string(),
        request_id: request_id.to_string(),
        ts_ms,
        model_key,
        model_name,
        variant_key: zcode_variant(provider_id, model_id, variant),
        new_input,
        cache_read,
        cache_write,
        output,
        reasoning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "quota-zcode-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE model_usage (
                id TEXT PRIMARY KEY,
                logical_request_id TEXT,
                status TEXT,
                started_at INTEGER,
                provider_id TEXT,
                model_id TEXT,
                variant TEXT,
                input_tokens INTEGER,
                output_tokens INTEGER,
                reasoning_tokens INTEGER,
                cache_creation_input_tokens INTEGER,
                cache_read_input_tokens INTEGER
            );",
        )
        .unwrap();
        path
    }

    #[test]
    fn zcode_input_and_output_semantics() {
        let db = temp_db("semantics");
        {
            let conn = Connection::open(&db).unwrap();
            conn.execute(
                "INSERT INTO model_usage (id, logical_request_id, status, started_at, provider_id, model_id, variant, input_tokens, output_tokens, reasoning_tokens, cache_creation_input_tokens, cache_read_input_tokens)
                 VALUES ('u1', 'req-1', 'completed', 1700000000000, 'new-provider', 'kimi-k3-cheap:free', 'max', 28784, 96, 61, 0, 28736)",
                [],
            ).unwrap();
            // Duplicate logical request id (retry attempt) counted once.
            conn.execute(
                "INSERT INTO model_usage (id, logical_request_id, status, started_at, provider_id, model_id, variant, input_tokens, output_tokens, reasoning_tokens, cache_creation_input_tokens, cache_read_input_tokens)
                 VALUES ('u2', 'req-1', 'completed', 1700000000001, 'new-provider', 'kimi-k3-cheap:free', 'max', 28784, 96, 61, 0, 28736)",
                [],
            ).unwrap();
            // Non-completed status ignored.
            conn.execute(
                "INSERT INTO model_usage (id, logical_request_id, status, started_at, provider_id, model_id, variant, input_tokens, output_tokens, reasoning_tokens, cache_creation_input_tokens, cache_read_input_tokens)
                 VALUES ('u3', 'req-err', 'error', 1700000000002, 'new-provider', 'kimi-k3-cheap:free', 'max', 500, 0, 0, 0, 0)",
                [],
            ).unwrap();
            // Zero-token row ignored.
            conn.execute(
                "INSERT INTO model_usage (id, logical_request_id, status, started_at, provider_id, model_id, variant, input_tokens, output_tokens, reasoning_tokens, cache_creation_input_tokens, cache_read_input_tokens)
                 VALUES ('u4', 'req-zero', 'completed', 1700000000003, 'new-provider', 'kimi-k3-cheap:free', 'max', 0, 0, 0, 0, 0)",
                [],
            ).unwrap();
        }

        let events = scan(&db).unwrap();
        let _ = fs::remove_dir_all(db.parent().unwrap());

        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.tool, "zcode");
        assert_eq!(event.request_id, "req-1");
        assert_eq!(event.new_input, 48);
        assert_eq!(event.cache_read, 28736);
        assert_eq!(event.cache_write, 0);
        assert_eq!(event.output, 35);
        assert_eq!(event.reasoning, 61);
        assert_eq!(event.total_tokens(), 28880);
        assert_eq!(event.model_key, "kimi-k3-cheap");
        assert_eq!(event.variant_key, "zcode/max/kimi-k3-cheap:free");
    }
}
