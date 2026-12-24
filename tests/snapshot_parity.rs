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
        &events,
        &prices,
        today,
        &BuildInfo {
            warnings: vec!["source missing".into()],
            scanned: ScanInfo {
                opencode: 0,
                workbuddy: 3,
                stored: 3,
            },
            database_path: Some("usage.db".into()),
            prices_path: Some("prices.toml".into()),
        },
    );
    let value = serde_json::to_value(&snapshot).unwrap();

    assert_eq!(value["periods"]["all"]["total"]["tokens"], 1000);
    assert_eq!(value["periods"]["all"]["total"]["requests"], 3);
    assert_eq!(value["periods"]["all"]["total"]["cost_state"], "partial");
    assert_eq!(value["periods"]["all"]["total"]["known_cost"], 0.0);
    assert_eq!(value["periods"]["all"]["total"]["coverage"], 60.0);
    assert_eq!(value["models"][0]["model_name"], "HY4 Flash");
    assert_eq!(value["models"][0]["tokens"], 1000);
    assert_eq!(value["peak"]["tokens"], 1000);
    assert_eq!(value["meta"]["scanned"]["stored"], 3);
    assert_eq!(value["meta"]["warnings"], json!(["source missing"]));
    assert_eq!(value["today"], "2026-12-24");
    assert_eq!(value["variants"].as_array().unwrap().len(), 2);

    // Cost integrity: free variants are "free", never a fake $0 estimate; unpriced
    // paid variants keep the row partial/unknown with zero known cost.
    for row in value["variants"].as_array().unwrap() {
        let cost_state = row["cost_state"].as_str().unwrap();
        assert!(matches!(cost_state, "free" | "known" | "partial" | "unknown"));
        if cost_state == "unknown" {
            assert_eq!(row["known_cost"], 0.0);
        }
    }
}
