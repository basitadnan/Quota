use std::fs;
use std::path::Path;

use chrono::Local;
use serde::Serialize;
use token_usage::snapshot::Snapshot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportResult {
    pub path: String,
    pub format: String,
    pub bytes: usize,
}

pub fn export(
    directory: &Path,
    format: &str,
    snapshot: &Snapshot,
    now: chrono::DateTime<Local>,
) -> Result<ExportResult, String> {
    let format = format.trim().to_ascii_lowercase();
    let (extension, body) = match format.as_str() {
        "json" => (
            "json",
            serde_json::to_string_pretty(snapshot)
                .map_err(|error| format!("Could not encode snapshot JSON: {error}"))?,
        ),
        "csv" => ("csv", models_csv(snapshot)),
        _ => return Err("Export format must be json or csv.".into()),
    };
    fs::create_dir_all(directory)
        .map_err(|error| format!("Could not create export folder: {error}"))?;
    let stamp = now.format("%Y%m%d-%H%M%S");
    let stem = if format == "json" {
        "token-usage-snapshot"
    } else {
        "token-usage-models"
    };
    let path = directory.join(format!("{stem}-{stamp}.{extension}"));
    fs::write(&path, body.as_bytes()).map_err(|error| format!("Could not write export: {error}"))?;
    Ok(ExportResult {
        path: path.display().to_string(),
        format,
        bytes: body.len(),
    })
}

pub fn models_csv(snapshot: &Snapshot) -> String {
    let all_tokens = snapshot.periods.all.total.tokens;
    let mut out = String::from(
        "rank,model,model_key,tokens,share_pct,requests,coverage_pct,cost_state,known_cost_usd,opencode_tokens,workbuddy_tokens,variants\n",
    );
    for (index, model) in snapshot.models.iter().enumerate() {
        let share = if all_tokens > 0 {
            model.metric.tokens as f64 / all_tokens as f64 * 100.0
        } else {
            0.0
        };
        let variants = model.variants.join(";");
        out.push_str(&format!(
            "{},{},{},{},{:.2},{},{:.1},{},{:.6},{},{},{}\n",
            index + 1,
            csv_field(&model.model_name),
            csv_field(&model.model_key),
            model.metric.tokens,
            share,
            model.metric.requests,
            model.metric.coverage,
            csv_field(&model.metric.cost_state),
            model.metric.known_cost,
            model.tool_tokens.opencode,
            model.tool_tokens.workbuddy,
            csv_field(&variants),
        ));
    }
    out
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use std::time::{SystemTime, UNIX_EPOCH};
    use token_usage::model::UsageEvent;
    use token_usage::prices::PriceBook;
    use token_usage::snapshot::{self, BuildInfo};

    fn sample_snapshot() -> Snapshot {
        let day = Local
            .with_ymd_and_hms(2026, 12, 24, 12, 0, 0)
            .single()
            .unwrap();
        let event = UsageEvent {
            tool: "workbuddy".to_string(),
            request_id: "r-1".to_string(),
            ts_ms: day.timestamp_millis(),
            model_key: "model,with-comma".to_string(),
            model_name: "Model, \"Quoted\"".to_string(),
            variant_key: "workbuddy/model-free".to_string(),
            new_input: 100,
            cache_read: 400,
            cache_write: 0,
            output: 50,
            reasoning: 50,
        };
        snapshot::build(
            &[event],
            &PriceBook::default(),
            day.date_naive(),
            &BuildInfo::default(),
        )
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "token-usage-export-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn exports_valid_json_and_csv_with_escaping() {
        let snapshot = sample_snapshot();
        let dir = temp_dir("files");
        let now = Local.with_ymd_and_hms(2026, 12, 24, 15, 20, 5).single().unwrap();

        let json = export(&dir, "json", &snapshot, now).unwrap();
        assert!(json.path.ends_with("token-usage-snapshot-20261224-152005.json"));
        let parsed: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&json.path).unwrap()).unwrap();
        assert_eq!(parsed["periods"]["all"]["total"]["tokens"], 600);
        assert_eq!(parsed["models"][0]["model_name"], "Model, \"Quoted\"");

        let csv = export(&dir, "csv", &snapshot, now).unwrap();
        assert!(csv.path.ends_with("token-usage-models-20261224-152005.csv"));
        let body = fs::read_to_string(&csv.path).unwrap();
        assert!(body.starts_with("rank,model,model_key,tokens,share_pct,requests,coverage_pct,cost_state,known_cost_usd,opencode_tokens,workbuddy_tokens,variants\n"));
        assert!(body.contains("1,\"Model, \"\"Quoted\"\"\",\"model,with-comma\",600,100.00,1,0.0,unknown,0.000000,0,600,workbuddy/model-free"));
        assert!(csv.bytes > 100);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unknown_export_formats() {
        let snapshot = sample_snapshot();
        let dir = temp_dir("format");
        let now = Local::now();
        assert!(export(&dir, "xml", &snapshot, now).is_err());
        assert!(!dir.exists());
    }
}
