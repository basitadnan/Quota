#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageEvent {
    pub tool: String,
    pub request_id: String,
    pub ts_ms: i64,
    pub model_key: String,
    pub model_name: String,
    pub variant_key: String,
    pub new_input: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub output: i64,
    pub reasoning: i64,
}

impl UsageEvent {
    pub fn total_tokens(&self) -> i64 {
        self.new_input + self.cache_read + self.cache_write + self.output + self.reasoning
    }
}

/// Returns the merged model key and display name for a provider model id.
pub fn normalize_model(raw: &str) -> (String, String) {
    let mut key = raw.trim().to_ascii_lowercase();
    if let Some((_, last)) = key.rsplit_once('/') {
        key = last.to_string();
    }
    if let Some(rest) = key.strip_prefix("custom-local:") {
        key = rest.to_string();
    }

    loop {
        let before = key.clone();
        if let Some(rest) = key.strip_suffix(":free") {
            key = rest.to_string();
        }
        for suffix in ["-free", "-sg"] {
            if let Some(rest) = key.strip_suffix(suffix) {
                key = rest.to_string();
            }
        }
        if let Some((head, tail)) = key.rsplit_once('-') {
            if tail.len() == 4 && tail.bytes().all(|b| b.is_ascii_digit()) {
                key = head.to_string();
            }
        }
        if key == before {
            break;
        }
    }

    if key.contains("-v4-1-") {
        key = key.replace("-v4-1-", "-v4.1-");
    }
    key = match key.as_str() {
        "hy4flash" => "hy4-flash".to_string(),
        "hy4free" => "hy4".to_string(),
        _ => key,
    };

    let name = match key.as_str() {
        "deepseek-v4.1-flash" => "DeepSeek V4.1 Flash",
        "deepseek-v4-flash" => "DeepSeek V4 Flash",
        "glm-5.3-flash" => "GLM 5.3 Flash",
        "gemini-4-argon" => "Gemini 4 Argon",
        "gemini-3.5-flash" => "Gemini 3.5 Flash",
        "gemini-3-pro-image-preview" => "Gemini 3 Pro Image Preview",
        "gemini-3.1-pro-preview-customtools" => "Gemini 3.1 Pro Preview Customtools",
        "minimax-m3.1-flash" => "MiniMax M3.1 Flash",
        "big-pickle" => "Big Pickle",
        "mimo-v2.5" => "MiMo V2.5",
        "hy3" => "HY3",
        "hy4" => "HY4",
        "hy4-flash" => "HY4 Flash",
        "hy4-preview" => "HY4 Preview",
        "north-mini-code" => "North Mini Code",
        "nemotron-3-ultra" => "Nemotron 3 Ultra",
        "qwen3.8-max" => "Qwen3.8 Max",
        "kimi-k3.2-flash" => "Kimi K3.2 Flash",
        _ => return (key.clone(), key),
    };

    (key, name.to_string())
}

pub fn opencode_variant(provider: &str, model_id: &str) -> String {
    format!("opencode/{provider}/{model_id}")
}

pub fn workbuddy_variant(raw_model: &str) -> String {
    let raw = raw_model.strip_prefix("custom-local:").unwrap_or(raw_model).trim();
    let raw = if raw.is_empty() { "unknown" } else { raw };
    format!("workbuddy/{raw}")
}

pub fn zcode_variant(provider: Option<&str>, model_id: &str, variant: Option<&str>) -> String {
    let tier = variant
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            provider
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "unknown".to_string());
    format!("zcode/{tier}/{model_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_merges_observed_variants() {
        for raw in [
            "deepseek-v4.1-flash",
            "deepseek-v4.1-flash-free",
            "deepseek-v4.1-flash-sg",
            "deepseek/deepseek-v4.1-flash:free",
            "deepseek-v4-1-flash-1017",
            "custom-local:deepseek-v4-1-flash-1017",
        ] {
            let (key, name) = normalize_model(raw);
            assert_eq!(key, "deepseek-v4.1-flash", "raw={raw}");
            assert_eq!(name, "DeepSeek V4.1 Flash", "raw={raw}");
        }

        assert_eq!(normalize_model("deepseek-v4-flash-free").0, "deepseek-v4-flash");
        assert_ne!(normalize_model("deepseek-v4-flash").0, normalize_model("deepseek-v4-1-flash-1017").0);
        assert_eq!(normalize_model("glm-5.3-flash-free").0, "glm-5.3-flash");
        assert_eq!(normalize_model("hy4flash-free"), ("hy4-flash".to_string(), "HY4 Flash".to_string()));
        assert_eq!(normalize_model("hy4free"), ("hy4".to_string(), "HY4".to_string()));
        assert_eq!(normalize_model("hy4-flash-free").0, "hy4-flash");
        assert_ne!(normalize_model("hy4-free").0, normalize_model("hy4-flash-free").0);
        assert_eq!(normalize_model("custom-local:gemini-4-argon").0, "gemini-4-argon");
    }
}
