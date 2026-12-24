use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::model::{normalize_model, opencode_variant, UsageEvent};
use crate::Result;

pub fn scan(path: &Path) -> Result<Vec<UsageEvent>> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(5))?;

    let mut stmt = conn.prepare(
        "SELECT id, time_created, data FROM session_message WHERE type IN ('assistant', 'compaction')",
    )?;
    let mut rows = stmt.query([])?;
    let mut events = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let ts_ms: i64 = row.get(1)?;
        let data: String = row.get(2)?;
        if let Some(event) = parse_row(&id, ts_ms, &data) {
            events.push(event);
        }
    }
    Ok(events)
}

pub fn parse_row(request_id: &str, ts_ms: i64, data: &str) -> Option<UsageEvent> {
    let value: Value = serde_json::from_str(data).ok()?;
    let tokens = value.get("tokens")?;
    if tokens.is_null() {
        return None;
    }

    let token = |key: &str| tokens.get(key).and_then(Value::as_i64).unwrap_or(0);
    let new_input = token("input");
    let output = token("output");
    let reasoning = token("reasoning");
    let cache_read = tokens
        .get("cache")
        .and_then(|cache| cache.get("read"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let cache_write = tokens
        .get("cache")
        .and_then(|cache| cache.get("write"))
        .and_then(Value::as_i64)
        .unwrap_or(0);

    if new_input + output + reasoning + cache_read + cache_write == 0 {
        return None;
    }

    let model = value.get("model");
    let provider = model
        .and_then(|m| m.get("providerID"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown");
    let model_id = model
        .and_then(|m| m.get("id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown");
    let (model_key, model_name) = normalize_model(model_id);

    Some(UsageEvent {
        tool: "opencode".to_string(),
        request_id: request_id.to_string(),
        ts_ms,
        model_key,
        model_name,
        variant_key: opencode_variant(provider, model_id),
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

    #[test]
    fn opencode_input_and_output_semantics() {
        let data = r#"{
            "model":{"id":"deepseek-v4-1-flash","providerID":"opencode"},
            "tokens":{"input":2645,"output":102,"reasoning":122,"cache":{"read":35808,"write":5}}
        }"#;
        let event = parse_row("msg_1", 1_700_000_000_000, data).unwrap();
        assert_eq!(event.new_input, 2645);
        assert_eq!(event.cache_read, 35808);
        assert_eq!(event.cache_write, 5);
        assert_eq!(event.output, 102);
        assert_eq!(event.reasoning, 122);
        assert_eq!(event.total_tokens(), 38682);
        assert_eq!(event.model_key, "deepseek-v4.1-flash");
        assert_eq!(event.variant_key, "opencode/opencode/deepseek-v4-1-flash");
    }

    #[test]
    fn skips_null_and_zero_tokens() {
        assert!(parse_row("a", 0, r#"{"tokens":null}"#).is_none());
        assert!(parse_row("b", 0, r#"{"tokens":{"input":0,"output":0}}"#).is_none());
    }
}
