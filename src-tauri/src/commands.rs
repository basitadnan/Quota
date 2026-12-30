use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};
use quota::ingest;
use quota::paths::AppPaths;
use quota::snapshot::ScanInfo;

use crate::refresh::RefreshCoordinator;
use crate::{export, refresh, settings};

#[derive(Clone)]
pub struct AppState {
    pub paths: AppPaths,
    pub refresh: Arc<RefreshCoordinator>,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Self {
        let refresh = Arc::new(RefreshCoordinator::new(paths.clone()));
        Self { paths, refresh }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshStatus {
    pub opencode_scanned: usize,
    pub workbuddy_scanned: usize,
    pub zcode_scanned: usize,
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
    pub zcode_path: String,
    pub zcode_exists: bool,
    pub workbuddy_roots: Vec<String>,
    pub downloads_dir: String,
    pub settings: settings::Settings,
    pub warnings: Vec<String>,
    pub scanned: ScanInfo,
}

/// Builds the serializable dashboard snapshot from local storage.
#[cfg(test)]
pub fn snapshot_value(paths: &AppPaths, rescan: bool) -> Result<Value, String> {
    let snapshot = ingest::snapshot(paths, rescan).map_err(|error| error.to_string())?;
    serde_json::to_value(snapshot).map_err(|error| format!("Could not encode snapshot: {error}"))
}

/// Rescans local AI tools and returns both the fresh snapshot and a short report.
pub fn refresh_value(paths: &AppPaths) -> Result<(Value, RefreshStatus), String> {
    let outcome = ingest::refresh(paths, true).map_err(|error| error.to_string())?;
    let today = chrono::Local::now().date_naive();
    let info = quota::snapshot::BuildInfo {
        warnings: outcome.report.warnings.clone(),
        scanned: quota::snapshot::ScanInfo {
            opencode: outcome.report.opencode_count,
            workbuddy: outcome.report.workbuddy_count,
            zcode: outcome.report.zcode_count,
            stored: outcome.report.stored_count,
        },
        database_path: Some(paths.database_path.display().to_string()),
        prices_path: Some(paths.prices_path.display().to_string()),
    };
    let snapshot = quota::snapshot::build(&outcome.events, &outcome.prices, today, &info);
    let value =
        serde_json::to_value(snapshot).map_err(|error| format!("Could not encode snapshot: {error}"))?;
    let status = RefreshStatus {
        opencode_scanned: outcome.report.opencode_count,
        workbuddy_scanned: outcome.report.workbuddy_count,
        zcode_scanned: outcome.report.zcode_count,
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

pub fn diagnostics_value(paths: &AppPaths) -> Diagnostics {
    let snapshot = ingest::snapshot(paths, false);
    let (warnings, scanned) = match snapshot {
        Ok(value) => (value.meta.warnings, value.meta.scanned),
        Err(error) => (vec![format!("Snapshot failed: {error}")], ScanInfo::default()),
    };
    Diagnostics {
        version: env!("CARGO_PKG_VERSION").to_string(),
        database_path: display(&paths.database_path),
        database_exists: paths.database_path.is_file(),
        prices_path: display(&paths.prices_path),
        prices_exists: paths.prices_path.is_file(),
        settings_path: display(&paths.settings_path),
        settings_exists: paths.settings_path.is_file(),
        opencode_path: display(&paths.opencode_path),
        opencode_exists: paths.opencode_path.is_file(),
        zcode_path: display(&paths.zcode_path),
        zcode_exists: paths.zcode_path.is_file(),
        workbuddy_roots: paths.workbuddy_roots.iter().map(|p| display(p)).collect(),
        downloads_dir: display(&paths.downloads_dir),
        settings: get_settings(paths),
        warnings,
        scanned,
    }
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(windows)]
fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    std::process::Command::new("explorer.exe")
        .arg("/select,")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open Explorer: {error}"))
}

#[cfg(not(windows))]
fn reveal_in_explorer(_path: &Path) -> Result<(), String> {
    Err("Revealing files is Windows only".into())
}

#[cfg(windows)]
fn open_with_default_app(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("{} does not exist", path.display()));
    }
    std::process::Command::new("cmd.exe")
        .args(["/C", "start", ""])
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open file: {error}"))
}

#[cfg(not(windows))]
fn open_with_default_app(_path: &Path) -> Result<(), String> {
    Err("Opening files is Windows only".into())
}

#[tauri::command]
pub async fn load_snapshot(
    state: State<'_, AppState>,
    rescan: Option<bool>,
) -> Result<Value, String> {
    let coordinator = state.refresh.clone();
    let rescan = rescan.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || coordinator.get(rescan))
        .await
        .map_err(|error| format!("Snapshot task failed: {error}"))?
}

#[tauri::command]
pub async fn refresh_data(app: AppHandle) -> Result<Value, String> {
    refresh::refresh_and_broadcast(&app).await
}

#[tauri::command]
pub async fn get_app_settings(state: State<'_, AppState>) -> Result<settings::Settings, String> {
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || Ok(get_settings(&paths)))
        .await
        .map_err(|error| format!("Settings task failed: {error}"))?
}

#[tauri::command]
pub async fn save_app_settings(
    state: State<'_, AppState>,
    app: AppHandle,
    value: settings::Settings,
) -> Result<settings::Settings, String> {
    let paths = state.paths.clone();
    let coordinator = state.refresh.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || save_settings_value(&paths, value))
        .await
        .map_err(|error| format!("Settings task failed: {error}"))??;
    coordinator.notify_settings_changed();
    let _ = crate::widget::sync_visibility(&app, saved.widget_visible);
    let _ = app.emit(refresh::SETTINGS_UPDATED_EVENT, &saved);
    Ok(saved)
}

#[tauri::command]
pub fn open_dashboard(app: AppHandle) {
    crate::widget::open_dashboard(&app);
}

#[tauri::command]
pub async fn open_prices(state: State<'_, AppState>) -> Result<String, String> {
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let file = ensure_prices(&paths)?;
        open_with_default_app(&file)?;
        Ok(display(&file))
    })
    .await
    .map_err(|error| format!("Open prices task failed: {error}"))?
}

#[tauri::command]
pub async fn reveal_prices(state: State<'_, AppState>) -> Result<String, String> {
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let file = ensure_prices(&paths)?;
        reveal_in_explorer(&file)?;
        Ok(display(&file))
    })
    .await
    .map_err(|error| format!("Reveal prices task failed: {error}"))?
}

#[tauri::command]
pub async fn reveal_database(state: State<'_, AppState>) -> Result<String, String> {
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        reveal_in_explorer(&paths.database_path)?;
        Ok(display(&paths.database_path))
    })
    .await
    .map_err(|error| format!("Reveal database task failed: {error}"))?
}

#[tauri::command]
pub async fn export_data(
    state: State<'_, AppState>,
    format: String,
) -> Result<export::ExportResult, String> {
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || export_value(&paths, &format))
        .await
        .map_err(|error| format!("Export task failed: {error}"))?
}

#[tauri::command]
pub async fn get_diagnostics(state: State<'_, AppState>) -> Result<Diagnostics, String> {
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || Ok(diagnostics_value(&paths)))
        .await
        .map_err(|error| format!("Diagnostics task failed: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};
    use quota::model::UsageEvent;
    use quota::store::Store;

    fn temp_paths(tag: &str) -> AppPaths {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root: PathBuf = std::env::temp_dir().join(format!(
            "quota-commands-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let home = root.join("home");
        AppPaths::from_roots(&home, &root.join("roaming"), &root.join("local"))
    }

    fn cleanup(paths: &AppPaths) {
        let _ = fs::remove_dir_all(paths.home.parent().unwrap());
    }

    #[test]
    fn snapshot_value_handles_empty_and_seeded_storage() {
        let empty_paths = temp_paths("empty");
        let empty = snapshot_value(&empty_paths, true).unwrap();
        assert_eq!(empty["periods"]["all"]["total"]["tokens"], 0);
        assert_eq!(empty["models"].as_array().unwrap().len(), 0);
        assert!(empty["peak"].is_null());
        assert_eq!(empty["meta"]["warnings"].as_array().unwrap().len(), 3);
        assert!(empty["meta"]["prices_path"].as_str().unwrap().ends_with("prices.toml"));
        cleanup(&empty_paths);

        let paths = temp_paths("seeded");
        let mut store = Store::open(&paths.database_path).unwrap();
        store
            .upsert(&[UsageEvent {
                tool: "workbuddy".to_string(),
                request_id: "r-1".to_string(),
                ts_ms: chrono::Local::now().timestamp_millis(),
                model_key: "hy4-flash".to_string(),
                model_name: "HY4 Flash".to_string(),
                variant_key: "workbuddy/hy4flash-free".to_string(),
                new_input: 100,
                cache_read: 400,
                cache_write: 0,
                output: 50,
                reasoning: 50,
            }])
            .unwrap();
        drop(store);

        let seeded = snapshot_value(&paths, true).unwrap();
        assert_eq!(seeded["periods"]["all"]["total"]["tokens"], 600);
        assert_eq!(seeded["periods"]["all"]["total"]["cost_state"], "known");
        let cost = seeded["periods"]["all"]["total"]["known_cost"].as_f64().unwrap();
        assert!((cost - 0.0000363).abs() < 1e-12, "cost={cost}");
        assert_eq!(seeded["models"][0]["model_name"], "HY4 Flash");
        assert_eq!(seeded["peak"]["tokens"], 600);
        assert_eq!(seeded["daily"].as_array().unwrap().len(), 1);
        cleanup(&paths);
    }

    #[test]
    fn settings_round_trip_and_validation() {
        let paths = temp_paths("settings");
        assert_eq!(get_settings(&paths), settings::Settings::default());

        let updated = settings::Settings {
            fx_pkr_per_usd: 300.0,
            auto_refresh_minutes: 10,
            default_range: "month".into(),
            theme: "light".into(),
            widget_visible: false,
        };
        assert_eq!(save_settings_value(&paths, updated.clone()).unwrap(), updated);
        assert_eq!(get_settings(&paths), updated);

        assert!(save_settings_value(
            &paths,
            settings::Settings {
                fx_pkr_per_usd: -1.0,
                ..updated.clone()
            }
        )
        .is_err());
        assert_eq!(get_settings(&paths), updated);
        cleanup(&paths);
    }

    #[test]
    fn refresh_export_diagnostics_and_prices_helpers() {
        let paths = temp_paths("helpers");
        let (snapshot, status) = refresh_value(&paths).unwrap();
        assert_eq!(snapshot["meta"]["scanned"]["stored"], 0);
        assert!(status.prices_created);
        assert_eq!(status.warnings.len(), 3);
        assert_eq!(ensure_prices(&paths).unwrap(), paths.prices_path);

        let json = export_value(&paths, "json").unwrap();
        assert_eq!(json.format, "json");
        assert!(json.bytes > 0);
        assert!(fs::remove_file(&json.path).is_ok());
        assert!(export_value(&paths, "xml").is_err());

        let diag = diagnostics_value(&paths);
        assert_eq!(diag.version, "1.0.0");
        assert!(diag.prices_exists);
        assert!(diag.database_exists);
        assert_eq!(diag.settings, settings::Settings::default());
        assert!(diag.warnings.is_empty());
        cleanup(&paths);
    }
}
