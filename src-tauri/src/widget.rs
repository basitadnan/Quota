use tauri::{App, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::commands::AppState;
use crate::settings;

pub const WIDGET_LABEL: &str = "widget";
const WIDGET_WIDTH: f64 = 372.0;
const WIDGET_HEIGHT: f64 = 216.0;

/// Creates the frameless always-on-top widget and wires close-to-hide behavior.
pub fn create(app: &App) -> Result<(), String> {
    let visible = settings::load(&app.state::<AppState>().paths.settings_path).widget_visible;
    let window = WebviewWindowBuilder::new(
        app,
        WIDGET_LABEL,
        WebviewUrl::App("widget.html".into()),
    )
    .title("Token Usage Widget")
    .inner_size(WIDGET_WIDTH, WIDGET_HEIGHT)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .shadow(true)
    .visible(false)
    .build()
    .map_err(|error| format!("Could not create widget window: {error}"))?;

    #[cfg(windows)]
    apply_windows_glass(&window);

    let close_handle = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = set_visible(close_handle.app_handle(), false);
        }
    });

    if visible {
        show_window(&window);
    }
    Ok(())
}

/// Hides the dashboard to the tray instead of destroying it.
pub fn hide_main_on_close(app: &App) {
    if let Some(main) = app.get_webview_window("main") {
        let window = main.clone();
        main.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        });
    }
}

/// Shows and focuses the dashboard. Called only by the explicit open button or tray.
pub fn open_dashboard(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Shows or hides the widget and persists the choice shared with tray and settings.
pub fn set_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    apply_visibility(app, visible)?;
    let paths = app.state::<AppState>().paths.clone();
    let mut current = settings::load(&paths.settings_path);
    if current.widget_visible != visible {
        current.widget_visible = visible;
        let saved = settings::save(&paths.settings_path, &current)?;
        let _ = app.emit(crate::refresh::SETTINGS_UPDATED_EVENT, &saved);
    }
    Ok(())
}

/// Applies an already-persisted visibility value from the settings command.
pub fn sync_visibility(app: &AppHandle, visible: bool) -> Result<(), String> {
    apply_visibility(app, visible)
}

fn apply_visibility(app: &AppHandle, visible: bool) -> Result<(), String> {
    let window = app
        .get_webview_window(WIDGET_LABEL)
        .ok_or_else(|| "Desktop widget window is unavailable.".to_string())?;
    if visible {
        show_window(&window);
    } else {
        window
            .hide()
            .map_err(|error| format!("Could not hide desktop widget: {error}"))?;
    }
    if let Some(state) = app.try_state::<crate::tray::TrayState>() {
        let _ = state.widget_item.set_checked(visible);
    }
    Ok(())
}

fn show_window(window: &WebviewWindow) {
    let _ = window.set_always_on_top(true);
    let _ = window.show();
}

#[cfg(windows)]
fn apply_windows_glass(window: &WebviewWindow) {
    if let Err(error) = window_vibrancy::apply_acrylic(window, Some((12, 20, 44, 150))) {
        eprintln!("widget: native acrylic unavailable, using translucent CSS surface: {error}");
    }

    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    if let Ok(hwnd) = window.hwnd() {
        let preference = DWMWCP_ROUND;
        let result = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &preference as *const _ as *const _,
                std::mem::size_of_val(&preference) as u32,
            )
        };
        if let Err(error) = result {
            eprintln!("widget: rounded corners unavailable: {error}");
        }
    }
}
