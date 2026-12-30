use chrono::{Local, NaiveDate};
use serde_json::json;
use quota::model::UsageEvent;
use quota::prices::PriceBook;
use quota::snapshot::{self, BuildInfo, ScanInfo};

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
fn frozen_snapshot_shape_and_model_cost_estimates() {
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
                zcode: 0,
                stored: 3,
            },
            database_path: Some("usage.db".into()),
            prices_path: Some("prices.toml".into()),
        },
    );
    let value = serde_json::to_value(&snapshot).unwrap();

    assert_eq!(value["periods"]["all"]["total"]["tokens"], 1000);
    assert_eq!(value["periods"]["all"]["total"]["requests"], 3);
    // Built-in HY4 Flash model rate prices free-tagged and paid variants alike.
    assert_eq!(value["periods"]["all"]["total"]["cost_state"], "known");
    let cost = value["periods"]["all"]["total"]["known_cost"].as_f64().unwrap();
    assert!((cost - 0.00008925).abs() < 1e-12, "cost={cost}");
    assert!(value["periods"]["all"]["total"].get("coverage").is_none());
    assert_eq!(value["models"][0]["model_name"], "HY4 Flash");
    assert_eq!(value["models"][0]["tokens"], 1000);
    assert_eq!(value["peak"]["tokens"], 1000);
    assert_eq!(value["meta"]["scanned"]["stored"], 3);
    assert_eq!(value["meta"]["warnings"], json!(["source missing"]));
    assert_eq!(value["today"], "2026-12-24");
    assert_eq!(value["variants"].as_array().unwrap().len(), 2);
    assert!(value["meta"].get("priced_tokens").is_none());

    for row in value["variants"].as_array().unwrap() {
        let cost_state = row["cost_state"].as_str().unwrap();
        assert_eq!(cost_state, "known");
        assert!(row["known_cost"].as_f64().unwrap() > 0.0);
        assert_eq!(row["rates"]["input"], 0.07);
        assert_eq!(row["rates"]["output"], 0.281);
        assert!(row.get("free_rule").is_none());
    }
}
