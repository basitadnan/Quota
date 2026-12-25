mod commands;
mod export;
mod refresh;
mod settings;
mod tray;
mod widget;

use token_usage::paths::AppPaths;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = AppPaths::discover().expect("could not resolve local app data folders");
    let state = commands::AppState::new(paths);

    tauri::Builder::default()
        .manage(state)
        .setup(|app| {
            tray::install(app)?;
            widget::create(app)?;
            widget::hide_main_on_close(app);
            refresh::spawn_auto_refresh(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_snapshot,
            commands::refresh_data,
            commands::get_app_settings,
            commands::save_app_settings,
            commands::open_dashboard,
            commands::open_prices,
            commands::reveal_prices,
            commands::reveal_database,
            commands::export_data,
            commands::get_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Token Usage");
}
