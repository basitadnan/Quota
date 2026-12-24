use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::model::UsageEvent;
use crate::Result;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PriceEntry {
    pub input: Option<f64>,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
    pub output: Option<f64>,
}

#[derive(Debug, Deserialize, Default)]
struct PriceFile {
    #[serde(default)]
    rates: BTreeMap<String, PriceEntry>,
}

#[derive(Debug, Default)]
pub struct PriceBook {
    rates: BTreeMap<String, PriceEntry>,
}

impl PriceBook {
    pub fn from_toml(text: &str) -> Result<Self> {
        let file: PriceFile = toml::from_str(text)?;
        Ok(Self { rates: file.rates })
    }

    pub fn load(path: &Path) -> Result<Self> {
        Self::from_toml(&fs::read_to_string(path)?)
    }

    /// Configured non-empty rates for one variant, keyed by token category.
    pub fn rates_for(&self, variant_key: &str) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let Some(entry) = self.rates.get(variant_key) else {
            return out;
        };
        for (name, value) in [
            ("input", entry.input),
            ("cache_read", entry.cache_read),
            ("cache_write", entry.cache_write),
            ("output", entry.output),
        ] {
            if let Some(rate) = value {
                out.insert(name.to_string(), rate);
            }
        }
        out
    }

    /// USD cost for one request, or `None` when a used token category has no rate.
    pub fn cost(&self, event: &UsageEvent) -> Option<f64> {
        let entry = self.rates.get(&event.variant_key)?;
        let mut cost = 0.0;
        if event.new_input > 0 {
            cost += entry.input? * event.new_input as f64;
        }
        if event.cache_read > 0 {
            cost += entry.cache_read? * event.cache_read as f64;
        }
        if event.cache_write > 0 {
            cost += entry.cache_write? * event.cache_write as f64;
        }
        let output_tokens = event.output + event.reasoning;
        if output_tokens > 0 {
            cost += entry.output? * output_tokens as f64;
        }
        Some(cost / 1_000_000.0)
    }
}

/// Creates the editable `prices.toml` on first run; returns `true` if created.
pub fn ensure_config(path: &Path, variants: &[(String, String)]) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut out = String::new();
    out.push_str("# token-usage estimated prices: USD per 1,000,000 tokens.\n");
    out.push_str("# Rates are per exact model variant. Leave a rate out and any cost using it shows as unknown.\n");
    out.push_str("# Reasoning tokens are billed at the `output` rate.\n");
    out.push_str("# Variants containing `free` are pre-filled at 0.0; all other rates are blank on purpose.\n\n");

    let mut variants = variants.to_vec();
    variants.sort();
    variants.dedup();
    let mut last_model: Option<String> = None;
    for (model_name, variant_key) in &variants {
        if last_model.as_deref() != Some(model_name.as_str()) {
            out.push_str(&format!("# {model_name}\n"));
            last_model = Some(model_name.clone());
        }
        out.push_str(&format!("[rates.{}]\n", toml_key(variant_key)));
        if variant_key.to_ascii_lowercase().contains("free") {
            out.push_str("input = 0.0\ncache_read = 0.0\ncache_write = 0.0\noutput = 0.0\n\n");
        } else {
            out.push_str("# input = \n# cache_read = \n# cache_write = \n# output = \n\n");
        }
    }
    if variants.is_empty() {
        out.push_str("[rates]\n");
    }

    fs::write(path, out)?;
    Ok(true)
}

fn toml_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 2);
    out.push('"');
    for ch in key.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn event(variant_key: &str) -> UsageEvent {
        UsageEvent {
            tool: "workbuddy".to_string(),
            request_id: "r".to_string(),
            ts_ms: 0,
            model_key: "deepseek-v4.1-flash".to_string(),
            model_name: "DeepSeek V4.1 Flash".to_string(),
            variant_key: variant_key.to_string(),
            new_input: 1_000_000,
            cache_read: 0,
            cache_write: 0,
            output: 500_000,
            reasoning: 100_000,
        }
    }

    #[test]
    fn cost_requires_a_rate_for_every_used_category() {
        let book = PriceBook::from_toml(
            r#"[rates."x"]
input = 1.0
output = 2.0
"#,
        )
        .unwrap();
        // 1M input * $1 + (500k output + 100k reasoning) * $2 = $2.20
        let cost = book.cost(&event("x")).unwrap();
        assert!((cost - 2.2).abs() < 1e-9, "cost={cost}");

        let partial = PriceBook::from_toml("[rates.\"x\"]\ninput = 1.0\n").unwrap();
        assert_eq!(partial.cost(&event("x")), None);
        assert_eq!(book.cost(&event("missing")), None);
    }

    #[test]
    fn rates_for_lists_only_configured_categories() {
        let book = PriceBook::from_toml(
            r#"[rates."x"]
input = 1.5
output = 2.0
"#,
        )
        .unwrap();
        let rates = book.rates_for("x");
        assert_eq!(rates.get("input"), Some(&1.5));
        assert_eq!(rates.get("output"), Some(&2.0));
        assert!(!rates.contains_key("cache_read"));
        assert!(book.rates_for("missing").is_empty());
    }

    #[test]
    fn generated_config_prefills_free_and_leaves_paid_unknown() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "token-usage-prices-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prices.toml");
        let variants = vec![
            (
                "DeepSeek V4.1 Flash".to_string(),
                "workbuddy/deepseek-v4.1-flash".to_string(),
            ),
            (
                "DeepSeek V4.1 Flash".to_string(),
                "workbuddy/deepseek/deepseek-v4.1-flash:free".to_string(),
            ),
        ];

        assert!(ensure_config(&path, &variants).unwrap());
        assert!(!ensure_config(&path, &variants).unwrap());

        let book = PriceBook::load(&path).unwrap();
        assert_eq!(book.cost(&event("workbuddy/deepseek/deepseek-v4.1-flash:free")), Some(0.0));
        assert_eq!(book.cost(&event("workbuddy/deepseek-v4.1-flash")), None);

        fs::remove_dir_all(&dir).unwrap();
    }
}
