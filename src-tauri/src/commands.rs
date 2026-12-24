use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use token_usage::ingest;
use token_usage::paths::AppPaths;
use token_usage::snapshot::ScanInfo;

use crate::{export, settings};

#[derive(Debug, Clone)]
pub struct AppState {
    pub paths: AppPaths,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Self {
        Self { paths }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshStatus {
    pub opencode_scanned: usize,
    pub workbuddy_scanned: usize,
    pub stored_events: usize,
    pub warnings: Vec<String>,
    pub prices_created: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostics {
    pub version: String,
    pub database_path: String,
    pub database_exists: bool,
    pub prices_path: String,
    pub prices_exists: bool,
    pub settings_path: String,
    pub settings_exists: bool,
    pub opencode_path: String,
    pub opencode_exists: bool,
    pub workbuddy_roots: Vec<String>,
    pub downloads_dir: String,
    pub settings: settings::Settings,
    pub warnings: Vec<String>,
    pub scanned: ScanInfo,
}

/// Builds the serializable dashboard snapshot from local storage.
pub fn snapshot_value(paths: &AppPaths, rescan: bool) -> Result<Value, String> {
    let snapshot = ingest::snapshot(paths, rescan).map_err(|error| error.to_string())?;
    serde_json::to_value(snapshot).map_err(|error| format!("Could not encode snapshot: {error}"))
}

/// Rescans local AI tools and returns both the fresh snapshot and a short report.
pub fn refresh_value(paths: &AppPaths) -> Result<(Value, RefreshStatus), String> {
    let outcome = ingest::refresh(paths, true).map_err(|error| error.to_string())?;
    let today = chrono::Local::now().date_naive();
    let info = token_usage::snapshot::BuildInfo {
        warnings: outcome.report.warnings.clone(),
        scanned: token_usage::snapshot::ScanInfo {
            opencode: outcome.report.opencode_count,
            workbuddy: outcome.report.workbuddy_count,
            stored: outcome.report.stored_count,
        },
        database_path: Some(paths.database_path.display().to_string()),
        prices_path: Some(paths.prices_path.display().to_string()),
    };
    let snapshot = token_usage::snapshot::build(&outcome.events, &outcome.prices, today, &info);
    let value =
        serde_json::to_value(snapshot).map_err(|error| format!("Could not encode snapshot: {error}"))?;
    let status = RefreshStatus {
        opencode_scanned: outcome.report.opencode_count,
        workbuddy_scanned: outcome.report.workbuddy_count,
        stored_events: outcome.report.stored_count,
        warnings: outcome.report.warnings,
        prices_created: outcome.report.config_created,
    };
    Ok((value, status))
}

pub fn get_settings(paths: &AppPaths) -> settings::Settings {
    settings::load(&paths.settings_path)
}

pub fn save_settings_value(paths: &AppPaths, value: settings::Settings) -> Result<settings::Settings, String> {
    settings::save(&paths.settings_path, &value)
}

pub fn ensure_prices(paths: &AppPaths) -> Result<PathBuf, String> {
    ingest::ensure_prices_file(paths).map_err(|error| error.to_string())
}

pub fn export_value(paths: &AppPaths, format: &str) -> Result<export::ExportResult, String> {
    let snapshot = ingest::snapshot(paths, false).map_err(|error| error.to_string())?;
    export::export(&paths.downloads_dir, format, &snapshot, chrono::Local::now())
}

