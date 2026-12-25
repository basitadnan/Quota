use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use token_usage::paths::AppPaths;

use crate::commands::{refresh_value, AppState};
use crate::settings;

pub const USAGE_UPDATED_EVENT: &str = "usage-updated";
pub const SETTINGS_UPDATED_EVENT: &str = "settings-updated";

type Loader = Arc<dyn Fn(&AppPaths) -> Result<Value, String> + Send + Sync>;

struct Cache {
    snapshot: Value,
}

struct Inner {
    cache: Option<Cache>,
    running: bool,
    last_error: Option<String>,
}

/// Single-flight snapshot cache shared by every window, tray action and timer.
pub struct RefreshCoordinator {
    paths: AppPaths,
    loader: Loader,
    inner: Mutex<Inner>,
    done: Condvar,
    settings_changed: tokio::sync::Notify,
}

impl RefreshCoordinator {
    pub fn new(paths: AppPaths) -> Self {
        Self::with_loader(
            paths,
            Arc::new(|paths| refresh_value(paths).map(|(snapshot, _status)| snapshot)),
        )
    }

    fn with_loader(paths: AppPaths, loader: Loader) -> Self {
        Self {
            paths,
            loader,
            inner: Mutex::new(Inner {
                cache: None,
                running: false,
                last_error: None,
            }),
            done: Condvar::new(),
            settings_changed: tokio::sync::Notify::new(),
        }
    }

    /// Returns the cached snapshot, refreshing once if the cache is empty or
    /// `rescan` is requested. Concurrent refreshes share a single loader call.
    pub fn get(&self, rescan: bool) -> Result<Value, String> {
        let mut inner = self.lock();
        loop {
            if let Some(cache) = &inner.cache {
                if !rescan {
                    return Ok(cache.snapshot.clone());
                }
                if !inner.running {
                    break;
                }
            }
            if !inner.running {
                break;
            }
            inner = self
                .done
                .wait(inner)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(error) = inner.last_error.clone() {
                return Err(error);
            }
            if let Some(cache) = &inner.cache {
                return Ok(cache.snapshot.clone());
            }
        }

        inner.running = true;
        inner.last_error = None;
        drop(inner);

        let result = (self.loader)(&self.paths);

        let mut inner = self.lock();
        inner.running = false;
        let outcome = match result {
            Ok(snapshot) => {
                inner.cache = Some(Cache {
                    snapshot: snapshot.clone(),
                });
                inner.last_error = None;
                Ok(snapshot)
            }
            Err(error) => {
                inner.last_error = Some(error.clone());
                Err(error)
            }
        };
        self.done.notify_all();
        outcome
    }

    pub fn notify_settings_changed(&self) {
        self.settings_changed.notify_one();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Refreshes through the coordinator and broadcasts the result to all windows.
pub async fn refresh_and_broadcast(app: &AppHandle) -> Result<Value, String> {
    let coordinator = app.state::<AppState>().refresh.clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || coordinator.get(true))
        .await
        .map_err(|error| format!("Refresh task failed: {error}"))??;
    let _ = app.emit(USAGE_UPDATED_EVENT, &snapshot);
    Ok(snapshot)
}

/// Fire-and-forget refresh used by tray actions and the backend timer.
pub fn trigger_refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = refresh_and_broadcast(&app).await;
    });
}

/// Starts the backend-owned auto-refresh loop. Settings changes wake the loop.
pub fn spawn_auto_refresh(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let (paths, coordinator) = {
                let state = app.state::<AppState>();
                (state.paths.clone(), state.refresh.clone())
            };
            let minutes = settings::load(&paths.settings_path).auto_refresh_minutes;
            if minutes == 0 {
                coordinator.settings_changed.notified().await;
                continue;
            }
            let delay = Duration::from_secs(u64::from(minutes) * 60);
            tokio::select! {
                _ = tokio::time::sleep(delay) => {
                    let _ = refresh_and_broadcast(&app).await;
                }
                _ = coordinator.settings_changed.notified() => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Barrier;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_paths(tag: &str) -> AppPaths {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "token-usage-refresh-{tag}-{}-{nanos}",
            std::process::id()
        ));
        AppPaths::from_roots(&root.join("home"), &root.join("roaming"), &root.join("local"))
    }

    #[test]
    fn concurrent_loads_share_one_refresh_and_cache_until_forced() {
        let calls = Arc::new(AtomicUsize::new(0));
        let loader_calls = calls.clone();
        let coordinator = Arc::new(RefreshCoordinator::with_loader(
            temp_paths("single-flight"),
            Arc::new(move |_paths| {
                let call = loader_calls.fetch_add(1, Ordering::SeqCst) + 1;
                std::thread::sleep(Duration::from_millis(80));
                Ok(json!({ "call": call }))
            }),
        ));

        let barrier = Arc::new(Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let coordinator = coordinator.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    coordinator.get(false).unwrap()
                })
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap()["call"], 1);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        assert_eq!(coordinator.get(false).unwrap()["call"], 1);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let barrier = Arc::new(Barrier::new(6));
        let handles: Vec<_> = (0..6)
            .map(|_| {
                let coordinator = coordinator.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    coordinator.get(true).unwrap()
                })
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap()["call"], 2);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn failed_refresh_is_reported_and_a_later_call_retries() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let loader_attempts = attempts.clone();
        let coordinator = RefreshCoordinator::with_loader(
            temp_paths("retry"),
            Arc::new(move |_paths| {
                let attempt = loader_attempts.fetch_add(1, Ordering::SeqCst) + 1;
                if attempt == 1 {
                    Err("temporary failure".to_string())
                } else {
                    Ok(json!({ "attempt": attempt }))
                }
            }),
        );

        assert_eq!(coordinator.get(false).unwrap_err(), "temporary failure");
        assert_eq!(coordinator.get(false).unwrap()["attempt"], 2);
        assert_eq!(coordinator.get(false).unwrap()["attempt"], 2);
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
    }
}
