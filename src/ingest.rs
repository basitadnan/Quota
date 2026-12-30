use std::path::PathBuf;

use chrono::Local;

use crate::model::UsageEvent;
use crate::paths::AppPaths;
use crate::prices::{self, PriceBook};
use crate::snapshot::{self, BuildInfo, ScanInfo, Snapshot};
use crate::store::Store;
use crate::{opencode, workbuddy, zcode, Result};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefreshReport {
    pub opencode_count: usize,
    pub workbuddy_count: usize,
    pub zcode_count: usize,
    pub stored_count: usize,
    pub warnings: Vec<String>,
    pub config_created: bool,
}

#[derive(Debug)]
pub struct RefreshOutcome {
    pub events: Vec<UsageEvent>,
    pub prices: PriceBook,
    pub report: RefreshReport,
}

/// Scans local AI tools (when `rescan` is true), upserts events, and loads rates.
///
/// Source failures are collected as warnings so stored history can still be shown.
pub fn refresh(paths: &AppPaths, rescan: bool) -> Result<RefreshOutcome> {
    let mut source_events = Vec::new();
    let mut warnings = Vec::new();
    let mut opencode_count = 0usize;
    let mut workbuddy_count = 0usize;
    let mut zcode_count = 0usize;

    if rescan {
        if paths.opencode_path.is_file() {
            match opencode::scan(&paths.opencode_path) {
                Ok(events) => {
                    opencode_count = events.len();
                    source_events.extend(events);
                }
                Err(error) => warnings.push(format!(
                    "OpenCode scan failed for {}: {error}",
                    paths.opencode_path.display()
                )),
            }
        } else {
            warnings.push(format!(
                "OpenCode database not found: {}",
                paths.opencode_path.display()
            ));
        }

        if paths.workbuddy_roots.is_empty() {
            warnings.push(format!(
                "no WorkBuddy projects directory found under {}",
                paths.home.display()
            ));
        } else {
            let scanned = workbuddy::scan_roots(&paths.workbuddy_roots);
            for warning in scanned.warnings {
                warnings.push(format!("WorkBuddy: {warning}"));
            }
            workbuddy_count = scanned.events.len();
            source_events.extend(scanned.events);
        }

        if paths.zcode_path.is_file() {
            match zcode::scan(&paths.zcode_path) {
                Ok(events) => {
                    zcode_count = events.len();
                    source_events.extend(events);
                }
                Err(error) => warnings.push(format!(
                    "ZCode scan failed for {}: {error}",
                    paths.zcode_path.display()
                )),
            }
        } else {
            warnings.push(format!(
                "ZCode database not found: {}",
                paths.zcode_path.display()
            ));
        }
    }

    let mut store = Store::open(&paths.database_path)?;
    if rescan && !source_events.is_empty() {
        store.upsert(&source_events)?;
    }
    let events = store.events()?;
    let models = store.models()?;
    let stored_count = events.len();
    let config_created = prices::ensure_config(&paths.prices_path, &models)?;
    let prices = PriceBook::load(&paths.prices_path)?;

    Ok(RefreshOutcome {
        events,
        prices,
        report: RefreshReport {
            opencode_count,
            workbuddy_count,
            zcode_count,
            stored_count,
            warnings,
            config_created,
        },
    })
}

/// Ensures the editable prices file exists so the UI can open it.
pub fn ensure_prices_file(paths: &AppPaths) -> Result<PathBuf> {
    let store = Store::open(&paths.database_path)?;
    let models = store.models()?;
    prices::ensure_config(&paths.prices_path, &models)?;
    Ok(paths.prices_path.clone())
}

/// Refreshes local data and builds the dashboard snapshot for the current local day.
pub fn snapshot(paths: &AppPaths, rescan: bool) -> Result<Snapshot> {
    let RefreshOutcome {
        events,
        prices,
        report,
    } = refresh(paths, rescan)?;
    let info = BuildInfo {
        warnings: report.warnings.clone(),
        scanned: ScanInfo {
            opencode: report.opencode_count,
            workbuddy: report.workbuddy_count,
            zcode: report.zcode_count,
            stored: report.stored_count,
        },
        database_path: Some(paths.database_path.display().to_string()),
        prices_path: Some(paths.prices_path.display().to_string()),
    };
    let today = Local::now().date_naive();
    Ok(snapshot::build(&events, &prices, today, &info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_paths(tag: &str) -> AppPaths {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "quota-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let home = root.join("home");
        AppPaths::from_roots(&home, &root.join("roaming"), &root.join("local"))
    }

    fn sample_event(request_id: &str) -> UsageEvent {
        UsageEvent {
            tool: "workbuddy".to_string(),
            request_id: request_id.to_string(),
            ts_ms: Local::now().timestamp_millis(),
            model_key: "hy4-flash".to_string(),
            model_name: "HY4 Flash".to_string(),
            variant_key: "workbuddy/hy4flash-free".to_string(),
            new_input: 100,
            cache_read: 400,
            cache_write: 0,
            output: 50,
            reasoning: 50,
        }
    }

    #[test]
    fn refresh_reports_missing_sources_and_keeps_stored_events() {
        let paths = temp_paths("refresh");
        let first = refresh(&paths, true).unwrap();
        assert_eq!(first.report.opencode_count, 0);
        assert_eq!(first.report.workbuddy_count, 0);
        assert_eq!(first.report.zcode_count, 0);
        assert_eq!(first.report.stored_count, 0);
        assert!(first.report.config_created);
        assert_eq!(first.report.warnings.len(), 3);
        assert!(first.events.is_empty());
        assert!(paths.prices_path.is_file());

        let mut store = Store::open(&paths.database_path).unwrap();
        store.upsert(&[sample_event("r-1")]).unwrap();
        drop(store);

        let second = refresh(&paths, false).unwrap();
        assert!(second.report.warnings.is_empty());
        assert!(!second.report.config_created);
        assert_eq!(second.events.len(), 1);

        let snapshot = snapshot(&paths, false).unwrap();
        assert_eq!(snapshot.periods.all.total.requests, 1);
        assert_eq!(snapshot.periods.all.total.tokens, 600);
        assert_eq!(
            snapshot.meta.prices_path.as_deref(),
            Some(paths.prices_path.to_string_lossy().as_ref())
        );
        assert_eq!(snapshot.meta.scanned.stored, 1);
        assert_eq!(snapshot.meta.scanned.opencode, 0);
        assert_eq!(snapshot.meta.scanned.zcode, 0);

        let prices_file = ensure_prices_file(&paths).unwrap();
        assert_eq!(prices_file, paths.prices_path);

        let _ = fs::remove_dir_all(paths.home.parent().unwrap());
    }
}
