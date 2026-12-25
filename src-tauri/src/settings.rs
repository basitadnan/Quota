use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const DEFAULT_FX_PKR_PER_USD: f64 = 278.5;
pub const DEFAULT_AUTO_REFRESH_MINUTES: u32 = 5;
pub const DEFAULT_RANGE: &str = "all";
pub const DEFAULT_THEME: &str = "dark";
pub const DEFAULT_WIDGET_VISIBLE: bool = true;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub fx_pkr_per_usd: f64,
    pub auto_refresh_minutes: u32,
    pub default_range: String,
    pub theme: String,
    pub widget_visible: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fx_pkr_per_usd: DEFAULT_FX_PKR_PER_USD,
            auto_refresh_minutes: DEFAULT_AUTO_REFRESH_MINUTES,
            default_range: DEFAULT_RANGE.to_string(),
            theme: DEFAULT_THEME.to_string(),
            widget_visible: DEFAULT_WIDGET_VISIBLE,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if !self.fx_pkr_per_usd.is_finite()
            || self.fx_pkr_per_usd < 0.01
            || self.fx_pkr_per_usd > 1_000_000.0
        {
            return Err("FX rate must be a number between 0.01 and 1,000,000 PKR per USD.".into());
        }
        if self.auto_refresh_minutes > 24 * 60 {
            return Err("Auto-refresh must be between 0 and 1,440 minutes.".into());
        }
        if !matches!(self.default_range.as_str(), "today" | "month" | "all") {
            return Err("Default range must be today, month or all.".into());
        }
        if !matches!(self.theme.as_str(), "dark" | "light") {
            return Err("Theme must be dark or light.".into());
        }
        Ok(())
    }
}

/// Loads settings from JSON, falling back to defaults when the file is missing or invalid.
pub fn load(path: &Path) -> Settings {
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    let Ok(settings) = serde_json::from_str::<Settings>(&text) else {
        return Settings::default();
    };
    if settings.validate().is_err() {
        return Settings::default();
    }
    settings
}

/// Validates and persists settings, creating the parent directory when needed.
pub fn save(path: &Path, settings: &Settings) -> Result<Settings, String> {
    settings.validate()?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create settings folder: {error}"))?;
        }
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|error| format!("Could not encode settings: {error}"))?;
    fs::write(path, json).map_err(|error| format!("Could not save settings: {error}"))?;
    Ok(settings.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("token-usage-settings-{tag}-{}-{nanos}", std::process::id()))
            .join("settings.json")
    }

    #[test]
    fn defaults_use_manual_fx_and_periodic_refresh() {
        let settings = Settings::default();
        assert_eq!(settings.fx_pkr_per_usd, 278.5);
        assert_eq!(settings.auto_refresh_minutes, 5);
        assert_eq!(settings.default_range, "all");
        assert_eq!(settings.theme, "dark");
        assert!(settings.widget_visible);
        assert!(settings.validate().is_ok());
        assert_eq!(load(Path::new("missing-settings-file.json")), settings);
    }

    #[test]
    fn saves_and_reloads_valid_settings() {
        let path = temp_file("roundtrip");
        let settings = Settings {
            fx_pkr_per_usd: 280.25,
            auto_refresh_minutes: 15,
            default_range: "month".to_string(),
            theme: "light".to_string(),
            widget_visible: true,
        };
        let saved = save(&path, &settings).unwrap();
        assert_eq!(saved, settings);
        assert_eq!(load(&path), settings);

        let updated = Settings {
            fx_pkr_per_usd: 281.0,
            auto_refresh_minutes: 0,
            default_range: "today".to_string(),
            theme: "dark".to_string(),
            widget_visible: false,
        };
        save(&path, &updated).unwrap();
        assert_eq!(load(&path), updated);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn legacy_settings_without_widget_flag_default_to_visible() {
        let path = temp_file("legacy");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            r#"{"fx_pkr_per_usd":278.5,"auto_refresh_minutes":5,"default_range":"all","theme":"dark"}"#,
        )
        .unwrap();
        let loaded = load(&path);
        assert!(loaded.widget_visible);
        assert_eq!(loaded.fx_pkr_per_usd, 278.5);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn rejects_invalid_settings_and_ignores_corrupt_files() {
        let path = temp_file("invalid");
        let invalid = Settings {
            fx_pkr_per_usd: 0.0,
            auto_refresh_minutes: 0,
            default_range: "all".to_string(),
            theme: "dark".to_string(),
            widget_visible: true,
        };
        assert!(save(&path, &invalid).is_err());

        let invalid = Settings {
            fx_pkr_per_usd: 278.5,
            auto_refresh_minutes: 1441,
            default_range: "all".to_string(),
            theme: "dark".to_string(),
            widget_visible: true,
        };
        assert!(save(&path, &invalid).is_err());

        let invalid = Settings {
            fx_pkr_per_usd: 278.5,
            auto_refresh_minutes: 5,
            default_range: "week".to_string(),
            theme: "dark".to_string(),
            widget_visible: true,
        };
        assert!(save(&path, &invalid).is_err());

        let invalid = Settings {
            fx_pkr_per_usd: 278.5,
            auto_refresh_minutes: 5,
            default_range: "all".to_string(),
            theme: "neon".to_string(),
            widget_visible: true,
        };
        assert!(save(&path, &invalid).is_err());

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ not json").unwrap();
        assert_eq!(load(&path), Settings::default());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
