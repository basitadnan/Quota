use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, Emitter, Manager,
};

pub const MENU_SHOW: &str = "show";
pub const MENU_REFRESH: &str = "refresh";
pub const MENU_QUIT: &str = "quit";

/// Installs the system tray icon with Show / Refresh / Quit actions.
pub fn install(app: &App) -> Result<(), String> {
    let show = MenuItem::with_id(app, MENU_SHOW, "Show Dashboard", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let refresh = MenuItem::with_id(app, MENU_REFRESH, "Refresh Data", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit Token Usage", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let menu = Menu::with_items(app, &[&show, &refresh, &quit])
        .map_err(|error| error.to_string())?;

    let icon = app
        .default_window_icon()
        .ok_or("default window icon missing")?
        .clone();

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("Token Usage")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_SHOW => show_window(app),
            MENU_REFRESH => {
                show_window(app);
                let _ = app.emit("tray-refresh", ());
            }
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|error| error.to_string())?;

    Ok(())
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
