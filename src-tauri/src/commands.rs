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
