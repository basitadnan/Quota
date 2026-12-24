use chrono::{Local, NaiveDate};
use serde_json::json;
use token_usage::model::UsageEvent;
use token_usage::prices::PriceBook;
use token_usage::snapshot::{self, BuildInfo, ScanInfo};

fn event(id: &str, variant: &str, tokens: i64) -> UsageEvent {
    UsageEvent {
        tool: "workbuddy".to_string(),
        request_id: id.to_string(),
        ts_ms: Local::now().timestamp_millis(),
        model_key: "hy4-flash".to_string(),
        model_name: "HY4 Flash".to_string(),
        variant_key: variant.to_string(),
        new_input: tokens / 4,
        cache_read: tokens / 2,
        cache_write: 0,
        output: tokens / 8,
        reasoning: tokens / 8,
    }
}

#[test]
fn frozen_snapshot_shape_and_cost_integrity() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    let events = vec![
        event("free-1", "workbuddy/hy4flash-free", 400),
        event("free-2", "workbuddy/hy4flash-free", 200),
        event("unpriced-1", "workbuddy/hy4flash-paid", 400),
    ];
    let prices = PriceBook::from_toml(
        r#"[rates."workbuddy/hy4flash-free"]
input = 0.0
cache_read = 0.0
cache_write = 0.0
output = 0.0
"#,
    )
    .unwrap();
    let snapshot = snapshot::build(
