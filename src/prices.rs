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

struct BuiltinRate {
    key: &'static str,
    name: &'static str,
    input: f64,
    cache_read: f64,
    cache_write: f64,
    output: f64,
}

// Published model-level list prices, USD per 1M tokens (December 2026).
// `shortcut:` static list prices; update this table when providers change rates.
const BUILTIN_RATES: &[BuiltinRate] = &[
    BuiltinRate { key: "big-pickle", name: "Big Pickle", input: 0.0, cache_read: 0.0, cache_write: 0.0, output: 0.0 },
    BuiltinRate { key: "deepseek-v4-flash", name: "DeepSeek V4 Flash", input: 0.14, cache_read: 0.018, cache_write: 0.0, output: 0.28 },
    BuiltinRate { key: "deepseek-v4.1-flash", name: "DeepSeek V4.1 Flash", input: 0.30, cache_read: 0.006, cache_write: 0.0, output: 1.20 },
    BuiltinRate { key: "gemini-3.5-flash", name: "Gemini 3.5 Flash", input: 1.50, cache_read: 0.15, cache_write: 0.0833, output: 9.00 },
    BuiltinRate { key: "gemini-4-argon", name: "Gemini 4 Argon", input: 4.00, cache_read: 0.20, cache_write: 0.0, output: 20.00 },
    BuiltinRate { key: "glm-5.3", name: "GLM 5.3", input: 1.40, cache_read: 0.26, cache_write: 0.0, output: 4.40 },
    BuiltinRate { key: "glm-5.3-flash", name: "GLM 5.3 Flash", input: 0.15, cache_read: 0.03, cache_write: 0.0, output: 0.50 },
    BuiltinRate { key: "hy3", name: "HY3", input: 0.14, cache_read: 0.014, cache_write: 0.0, output: 0.58 },
    BuiltinRate { key: "hy4", name: "HY4", input: 0.834, cache_read: 0.042, cache_write: 0.0, output: 2.501 },
    BuiltinRate { key: "hy4-flash", name: "HY4 Flash", input: 0.07, cache_read: 0.003, cache_write: 0.0, output: 0.281 },
    BuiltinRate { key: "hy4-preview", name: "HY4 Preview", input: 0.834, cache_read: 0.042, cache_write: 0.0, output: 2.501 },
    BuiltinRate { key: "hy4.1-flash", name: "HY4.1 Flash", input: 0.07, cache_read: 0.003, cache_write: 0.0, output: 0.281 },
    BuiltinRate { key: "kimi-k3.2-flash", name: "Kimi K3.2 Flash", input: 0.30, cache_read: 0.006, cache_write: 0.0, output: 1.20 },
    BuiltinRate { key: "mimo-v2.5", name: "MiMo V2.5", input: 0.14, cache_read: 0.0028, cache_write: 0.0, output: 0.28 },
    BuiltinRate { key: "minimax-m3.1-flash", name: "MiniMax M3.1 Flash", input: 0.15, cache_read: 0.015, cache_write: 0.0, output: 0.60 },
    BuiltinRate { key: "nemotron-3-ultra", name: "Nemotron 3 Ultra", input: 0.60, cache_read: 0.12, cache_write: 0.0, output: 2.40 },
    BuiltinRate { key: "nemotron-3-ultra-550b-a55b", name: "Nemotron 3 Ultra 550B A55B", input: 0.60, cache_read: 0.12, cache_write: 0.0, output: 2.40 },
    BuiltinRate { key: "north-mini-code", name: "North Mini Code", input: 0.0, cache_read: 0.0, cache_write: 0.0, output: 0.0 },
    BuiltinRate { key: "qwen3.8-max", name: "Qwen3.8 Max", input: 2.00, cache_read: 0.25, cache_write: 0.0, output: 6.00 },
];

fn builtin_rate(model_key: &str) -> Option<PriceEntry> {
    BUILTIN_RATES.iter().find(|rate| rate.key == model_key).map(|rate| PriceEntry {
        input: Some(rate.input),
        cache_read: Some(rate.cache_read),
        cache_write: Some(rate.cache_write),
        output: Some(rate.output),
    })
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

    /// Built-in model rate overlaid with any `[rates."<model_key>"]` overrides.
    fn effective(&self, model_key: &str) -> Option<PriceEntry> {
        let mut merged = builtin_rate(model_key).unwrap_or_default();
        if let Some(custom) = self.rates.get(model_key) {
            if custom.input.is_some() {
                merged.input = custom.input;
            }
            if custom.cache_read.is_some() {
                merged.cache_read = custom.cache_read;
            }
            if custom.cache_write.is_some() {
                merged.cache_write = custom.cache_write;
            }
            if custom.output.is_some() {
                merged.output = custom.output;
            }
        }
        if merged.input.is_none()
            && merged.cache_read.is_none()
            && merged.cache_write.is_none()
            && merged.output.is_none()
        {
            None
        } else {
            Some(merged)
        }
    }

    /// Effective non-empty model rates, keyed by token category.
    pub fn rates_for(&self, model_key: &str) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let Some(entry) = self.effective(model_key) else {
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

    /// USD estimate for one request from its model's input/output and cache rates.
    pub fn cost(&self, event: &UsageEvent) -> Option<f64> {
        let entry = self.effective(&event.model_key)?;
        let cache_read = entry.cache_read.or(entry.input);
        let cache_write = entry.cache_write.or(entry.input);
        let mut cost = 0.0;
        if event.new_input > 0 {
            cost += entry.input? * event.new_input as f64;
        }
        if event.cache_read > 0 {
            cost += cache_read? * event.cache_read as f64;
        }
        if event.cache_write > 0 {
            cost += cache_write? * event.cache_write as f64;
        }
        let output_tokens = event.output + event.reasoning;
        if output_tokens > 0 {
            cost += entry.output? * output_tokens as f64;
        }
        Some(cost / 1_000_000.0)
    }
}

/// Creates the editable `prices.toml` on first run; returns `true` if created.
pub fn ensure_config(path: &Path, models: &[(String, String)]) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut entries: BTreeMap<String, String> = BTreeMap::new();
    for rate in BUILTIN_RATES {
        entries.insert(rate.key.to_string(), rate.name.to_string());
    }
    for (model_name, model_key) in models {
        entries
            .entry(model_key.clone())
            .or_insert_with(|| model_name.clone());
    }

    let mut out = String::new();
    out.push_str("# token-usage estimated prices: USD per 1,000,000 tokens.\n");
    out.push_str("# Rates apply per model family to every variant; `free` variant tags are ignored.\n");
    out.push_str("# Input and output are required for an estimate; cache_read/cache_write fall back to input.\n");
    out.push_str("# Reasoning tokens are billed at the `output` rate. Edit a value to override the built-in list price.\n\n");

    for (model_key, model_name) in &entries {
        out.push_str(&format!("# {model_name}\n"));
        out.push_str(&format!("[rates.{}]\n", toml_key(model_key)));
        if let Some(rate) = BUILTIN_RATES.iter().find(|rate| rate.key == model_key) {
            out.push_str(&format!("input = {}\n", rate.input));
            out.push_str(&format!("cache_read = {}\n", rate.cache_read));
            out.push_str(&format!("cache_write = {}\n", rate.cache_write));
            out.push_str(&format!("output = {}\n\n", rate.output));
        } else {
            out.push_str("# input = \n# cache_read = \n# cache_write = \n# output = \n\n");
        }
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

    fn event(model_key: &str, variant_key: &str) -> UsageEvent {
        UsageEvent {
            tool: "workbuddy".to_string(),
            request_id: "r".to_string(),
            ts_ms: 0,
            model_key: model_key.to_string(),
            model_name: model_key.to_string(),
            variant_key: variant_key.to_string(),
            new_input: 1_000_000,
            cache_read: 0,
            cache_write: 0,
            output: 500_000,
            reasoning: 100_000,
        }
    }

    #[test]
    fn costs_use_model_rates_overrides_and_cache_fallback() {
        let book = PriceBook::from_toml(
            r#"[rates."x"]
input = 1.0
output = 2.0
"#,
        )
        .unwrap();
        // 1M input * $1 + (500k output + 100k reasoning) * $2 = $2.20
        let cost = book.cost(&event("x", "variant/ignored")).unwrap();
        assert!((cost - 2.2).abs() < 1e-9, "cost={cost}");

        let partial = PriceBook::from_toml("[rates.\"x\"]\ninput = 1.0\n").unwrap();
        assert_eq!(partial.cost(&event("x", "v")), None);
        assert_eq!(book.cost(&event("missing", "v")), None);

        // Built-in model prices ignore configured free-variant zero entries.
        let free_zero = PriceBook::from_toml(
            r#"[rates."workbuddy/hy4flash-free"]
input = 0.0
cache_read = 0.0
cache_write = 0.0
output = 0.0
"#,
        )
        .unwrap();
        // HY4 Flash: 1M * $0.07 + 600k * $0.281 = $0.2386
        let hy4 = free_zero.cost(&event("hy4-flash", "workbuddy/hy4flash-free")).unwrap();
        assert!((hy4 - 0.2386).abs() < 1e-9, "cost={hy4}");

        // Custom model rate override merges with built-in cache rates.
        let override_book = PriceBook::from_toml(
            r#"[rates."deepseek-v4.1-flash"]
input = 1.0
output = 2.0
"#,
        )
        .unwrap();
        let mut ev = event("deepseek-v4.1-flash", "v");
        ev.cache_read = 1_000_000;
        // 1M * $1 input + 1M * $0.006 cache_read + 600k * $2 output = $2.206
        let cost = override_book.cost(&ev).unwrap();
        assert!((cost - 2.206).abs() < 1e-9, "cost={cost}");
    }

    #[test]
    fn effective_rates_include_builtin_and_overrides() {
        let book = PriceBook::default();
        let rates = book.rates_for("hy4-flash");
        assert_eq!(rates.get("input"), Some(&0.07));
        assert_eq!(rates.get("output"), Some(&0.281));
        assert!(rates.get("cache_read").is_some());
        let alias = book.rates_for("nemotron-3-ultra-550b-a55b");
        assert_eq!(alias.get("input"), Some(&0.60));
        assert_eq!(alias.get("output"), Some(&2.40));

        let custom = PriceBook::from_toml(
            r#"[rates."x"]
input = 1.5
output = 2.0
"#,
        )
        .unwrap();
        let rates = custom.rates_for("x");
        assert_eq!(rates.get("input"), Some(&1.5));
        assert_eq!(rates.get("output"), Some(&2.0));
        assert!(!rates.contains_key("cache_read"));
        assert!(custom.rates_for("missing").is_empty());
    }

    #[test]
    fn generated_config_lists_model_rates_and_stored_unknowns() {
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
        let models = vec![(
            "Custom Local".to_string(),
            "custom-local-model".to_string(),
        )];

        assert!(ensure_config(&path, &models).unwrap());
        assert!(!ensure_config(&path, &models).unwrap());

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[rates.\"deepseek-v4.1-flash\"]"));
        assert!(text.contains("[rates.\"custom-local-model\"]"));
        assert!(text.contains("# input = "));

        let book = PriceBook::load(&path).unwrap();
        let cost = book
            .cost(&event("deepseek-v4.1-flash", "workbuddy/deepseek-v4.1-flash-free"))
            .unwrap();
        assert!((cost - 1.02).abs() < 1e-9, "cost={cost}");
        assert_eq!(book.cost(&event("custom-local-model", "v")), None);

        fs::remove_dir_all(&dir).unwrap();
    }
}
