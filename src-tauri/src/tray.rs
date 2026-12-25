use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, Manager,
};

pub const MENU_SHOW: &str = "show";
pub const MENU_WIDGET: &str = "widget";
pub const MENU_REFRESH: &str = "refresh";
pub const MENU_QUIT: &str = "quit";

/// Keeps the tray check item in sync with settings and widget close actions.
#[derive(Clone)]
pub struct TrayState {
    pub widget_item: CheckMenuItem<tauri::Wry>,
}

/// Installs the system tray icon with Show / Widget / Refresh / Quit actions.
pub fn install(app: &App) -> Result<(), String> {
    let visible =
        crate::settings::load(&app.state::<crate::commands::AppState>().paths.settings_path)
            .widget_visible;
    let show = MenuItem::with_id(app, MENU_SHOW, "Show Dashboard", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let widget_item = CheckMenuItem::with_id(
        app,
        MENU_WIDGET,
        "Desktop Widget",
        true,
        visible,
        None::<&str>,
    )
    .map_err(|error| error.to_string())?;
    let refresh = MenuItem::with_id(app, MENU_REFRESH, "Refresh Data", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit Token Usage", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let menu = Menu::with_items(app, &[&show, &widget_item, &refresh, &quit])
        .map_err(|error| error.to_string())?;
    app.manage(TrayState {
        widget_item: widget_item.clone(),
    });

    let icon = app
        .default_window_icon()
        .ok_or("default window icon missing")?
        .clone();

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("Token Usage")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            MENU_SHOW => crate::widget::open_dashboard(app),
            MENU_WIDGET => {
                let next = !widget_item.is_checked().unwrap_or(false);
                if let Err(error) = crate::widget::set_visible(app, next) {
                    eprintln!("Could not toggle desktop widget: {error}");
                }
            }
            MENU_REFRESH => {
                crate::widget::open_dashboard(app);
                crate::refresh::trigger_refresh(app);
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
                crate::widget::open_dashboard(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|error| error.to_string())?;

    Ok(())
}
