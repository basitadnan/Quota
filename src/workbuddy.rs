use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::{normalize_model, workbuddy_variant, UsageEvent};

pub struct ScanResult {
    pub events: Vec<UsageEvent>,
    pub warnings: Vec<String>,
}

pub fn default_roots(home: &Path) -> Vec<PathBuf> {
    [
        home.join(".workbuddy").join("projects"),
        home.join(".workbuddy-ai").join("projects"),
    ]
    .into_iter()
    .filter(|path| path.is_dir())
    .collect()
}

pub fn scan_roots(roots: &[PathBuf]) -> ScanResult {
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    for root in roots {
        collect_jsonl(root, &mut files, &mut warnings);
    }
    files.sort();
    files.dedup();

    let mut seen_message_ids = HashSet::new();
    let mut events = Vec::new();
    for file in files {
        scan_file(&file, &mut seen_message_ids, &mut events, &mut warnings);
    }

    ScanResult { events, warnings }
}

fn collect_jsonl(dir: &Path, files: &mut Vec<PathBuf>, warnings: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            warnings.push(format!("cannot read directory {}: {err}", dir.display()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                warnings.push(format!("cannot read entry in {}: {err}", dir.display()));
                continue;
            }
        };
        let path = entry.path();
        match entry.file_type() {
            Ok(file_type) if file_type.is_dir() => collect_jsonl(&path, files, warnings),
            Ok(file_type) if file_type.is_file() => {
                let is_jsonl = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"));
                if is_jsonl {
                    files.push(path);
                }
            }
            Err(err) => warnings.push(format!("cannot inspect {}: {err}", path.display())),
            _ => {}
        }
    }
}

fn scan_file(
    path: &Path,
    seen_message_ids: &mut HashSet<String>,
    events: &mut Vec<UsageEvent>,
    warnings: &mut Vec<String>,
) {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) => {
            warnings.push(format!("cannot open {}: {err}", path.display()));
            return;
        }
    };

    let mut malformed = 0usize;
    for line in BufReader::new(file).lines() {
        let line = match line {
            Ok(line) => line,
            Err(err) => {
                warnings.push(format!("read error in {}: {err}", path.display()));
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(record) = serde_json::from_str::<Value>(&line) else {
            malformed += 1;
            continue;
        };
        let Some(event) = event_from_record(&record) else {
            continue;
        };
        // One response can be persisted on a function_call record and/or its
        // assistant message with the same messageId; count that response once.
        if !seen_message_ids.insert(event.request_id.clone()) {
            continue;
        }
        events.push(event);
    }

    if malformed > 0 {
        warnings.push(format!(
            "{}: skipped {malformed} malformed JSON line(s)",
            path.display()
        ));
    }
}

fn event_from_record(record: &Value) -> Option<UsageEvent> {
    if let Some(status) = record.get("status").and_then(Value::as_str) {
        if status != "completed" {
            return None;
        }
    }

    let provider_data = record.get("providerData");
    let friendly_usage = provider_data
        .and_then(|data| data.get("usage"))
        .filter(|usage| usage.is_object());
    let message_usage = at(record, &["message", "usage"]).filter(|usage| usage.is_object());
    let raw_usage = provider_data
        .and_then(|data| data.get("rawUsage"))
        .filter(|usage| usage.is_object());

    let usage = friendly_usage.or(message_usage).or(raw_usage)?;
    let raw = raw_usage;

    let input_total = int(usage, &["inputTokens"])
        .or_else(|| int(usage, &["prompt_tokens"]))
        .or_else(|| int(usage, &["input_tokens"]))?;
    let output_total = int(usage, &["outputTokens"])
        .or_else(|| int(usage, &["completion_tokens"]))
        .or_else(|| int(usage, &["output_tokens"]))?;

    let cache_read = int(usage, &["inputTokensDetails", "0", "cached_tokens"])
        .or_else(|| raw.and_then(|r| int(r, &["prompt_tokens_details", "cached_tokens"])))
        .or_else(|| raw.and_then(|r| int(r, &["prompt_cache_hit_tokens"])))
        .or_else(|| int(usage, &["prompt_tokens_details", "cached_tokens"]))
        .or_else(|| int(usage, &["prompt_cache_hit_tokens"]))
        .or_else(|| int(usage, &["cache_read_input_tokens"]))
        .or_else(|| raw.and_then(|r| int(r, &["cache_read_input_tokens"])))
        .or_else(|| int(usage, &["cached_tokens"]))
        .or_else(|| raw.and_then(|r| int(r, &["cached_tokens"])))
        .unwrap_or(0)
        .max(0);

    let reasoning = int(usage, &["outputTokensDetails", "0", "reasoning_tokens"])
        .or_else(|| raw.and_then(|r| int(r, &["completion_tokens_details", "reasoning_tokens"])))
        .or_else(|| int(usage, &["completion_tokens_details", "reasoning_tokens"]))
        .or_else(|| raw.and_then(|r| int(r, &["completion_thinking_tokens"])))
        .or_else(|| int(usage, &["completion_thinking_tokens"]))
        .or_else(|| raw.and_then(|r| int(r, &["reasoning_tokens"])))
        .or_else(|| int(usage, &["reasoning_tokens"]))
        .unwrap_or(0)
        .max(0);

    let cache_write = raw
        .and_then(|r| int(r, &["prompt_tokens_details", "cache_write_tokens"]))
        .or_else(|| raw.and_then(|r| int(r, &["prompt_cache_write_tokens"])))
        .or_else(|| raw.and_then(|r| int(r, &["cache_creation_input_tokens"])))
        .or_else(|| int(usage, &["prompt_tokens_details", "cache_write_tokens"]))
        .or_else(|| int(usage, &["cache_creation_input_tokens"]))
        .or_else(|| int(usage, &["prompt_cache_write_tokens"]))
        .or_else(|| int(usage, &["cacheWriteTokens"]))
        .unwrap_or(0)
        .max(0);

    // WorkBuddy input includes cached reads and output includes reasoning.
    let new_input = (input_total - cache_read).max(0);
    let output = (output_total - reasoning).max(0);
    if new_input + cache_read + cache_write + output + reasoning == 0 {
        return None;
    }

    let ts_ms = record.get("timestamp").and_then(Value::as_i64)?;
    let request_id = provider_data
        .and_then(|data| data.get("messageId"))
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .or_else(|| {
            provider_data
                .and_then(|data| data.get("conversationRequestId"))
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
        })
        .or_else(|| record.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()))?
        .to_string();

    let raw_model = provider_data
        .and_then(|data| data.get("requestModelId"))
        .and_then(Value::as_str)
        .filter(|model| !model.is_empty())
        .or_else(|| {
            provider_data
                .and_then(|data| data.get("model"))
                .and_then(Value::as_str)
                .filter(|model| !model.is_empty())
        })
        .unwrap_or("unknown");
    let (model_key, model_name) = normalize_model(raw_model);

    Some(UsageEvent {
        tool: "workbuddy".to_string(),
        request_id,
        ts_ms,
        model_key,
        model_name,
        variant_key: workbuddy_variant(raw_model),
        new_input,
        cache_read,
        cache_write,
        output,
        reasoning,
    })
}

fn at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for key in path {
        current = if let Ok(index) = key.parse::<usize>() {
            current.get(index)?
        } else {
            current.get(*key)?
        };
    }
    Some(current)
}

fn int(value: &Value, path: &[&str]) -> Option<i64> {
    at(value, path).and_then(Value::as_i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "token-usage-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_jsonl(root: &Path, relative: &str, contents: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    #[test]
    fn workbuddy_counts_usage_on_function_call_records() {
        let root = temp_root("function-call");
        let record = r#"{"id":"fc-1","type":"function_call","timestamp":1793538242224,"sessionId":"s-1","providerData":{"messageId":"m-1","model":"deepseek-v4.1-flash","requestModelId":"deepseek-v4.1-flash","usage":{"inputTokens":42765,"outputTokens":1143,"totalTokens":43908,"inputTokensDetails":[{"cached_tokens":41984}],"outputTokensDetails":[{"reasoning_tokens":459}]},"rawUsage":{"prompt_tokens":42765,"completion_tokens":1143,"total_tokens":43908,"prompt_tokens_details":{"cached_tokens":41984},"completion_tokens_details":{"reasoning_tokens":459},"prompt_cache_hit_tokens":41984}},"message":{"usage":{"input_tokens":42765,"output_tokens":1143}}}"#;
        write_jsonl(&root, "project-a/session-a.jsonl", &format!("{record}\n"));

        let result = scan_roots(&[root.clone()]);
        fs::remove_dir_all(&root).unwrap();

        assert!(result.warnings.is_empty(), "warnings: {:?}", result.warnings);
        assert_eq!(result.events.len(), 1);
        let event = &result.events[0];
        assert_eq!(event.tool, "workbuddy");
        assert_eq!(event.request_id, "m-1");
        assert_eq!(event.new_input, 781);
        assert_eq!(event.cache_read, 41984);
        assert_eq!(event.cache_write, 0);
        assert_eq!(event.output, 684);
        assert_eq!(event.reasoning, 459);
        assert_eq!(event.total_tokens(), 43908);
        assert_eq!(event.model_key, "deepseek-v4.1-flash");
        assert_eq!(event.model_name, "DeepSeek V4.1 Flash");
        assert_eq!(event.variant_key, "workbuddy/deepseek-v4.1-flash");
    }

    #[test]
    fn workbuddy_counts_duplicate_message_ids_once() {
        let root = temp_root("duplicate-message-id");
        let function_call = r#"{"id":"fc-dup","type":"function_call","timestamp":1793538242224,"sessionId":"s-1","providerData":{"messageId":"same-message","requestModelId":"deepseek-v4.1-flash","usage":{"inputTokens":100,"outputTokens":20,"inputTokensDetails":[{"cached_tokens":40}],"outputTokensDetails":[{"reasoning_tokens":5}]}}}"#;
        let assistant_message = r#"{"id":"msg-dup","type":"message","role":"assistant","status":"completed","timestamp":1793538242225,"sessionId":"s-1","providerData":{"messageId":"same-message","requestModelId":"deepseek-v4.1-flash","usage":{"inputTokens":100,"outputTokens":20,"inputTokensDetails":[{"cached_tokens":40}],"outputTokensDetails":[{"reasoning_tokens":5}]}}}"#;
        write_jsonl(
            &root,
            "project-a/session-a.jsonl",
            &format!("{function_call}\n"),
        );
        write_jsonl(
            &root,
            "project-b/session-b.jsonl",
            &format!("{assistant_message}\n"),
        );

        let result = scan_roots(&[root.clone()]);
        fs::remove_dir_all(&root).unwrap();

        assert!(result.warnings.is_empty(), "warnings: {:?}", result.warnings);
        assert_eq!(result.events.len(), 1);
        assert_eq!(result.events[0].request_id, "same-message");
        assert_eq!(result.events[0].total_tokens(), 120);
    }
}
