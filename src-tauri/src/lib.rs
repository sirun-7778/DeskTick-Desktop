pub mod calendar_sync;
pub mod commands;
pub mod config;
pub mod eas_sync;
pub mod scheduler;
pub mod state;
pub mod weather_service;
pub mod window;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, WindowEvent};

use crate::state::Runtime;

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "显示 DeskTick", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &settings_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("DeskTick")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => window::show_main(app),
            "settings" => {
                window::show_main(app);
                use tauri::Emitter;
                let _ = app.emit("tray://open-settings", ());
            }
            "quit" => app.exit(0),
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    tauri::Builder::default()
        .setup(|app| {
            let config_dir = config::default_config_dir();
            let config = config::load_config(&config_dir);
            let schedule_cache = calendar_sync::load_cache(&config_dir);
            let weather_cache = weather_service::load_cache(&config_dir);
            let runtime = Runtime::new(config_dir, config.clone(), schedule_cache, weather_cache);
            app.manage(runtime.clone());

            if let Err(error) = setup_tray(app) {
                log::error!("系统托盘初始化失败：{error}");
            }

            if let Some(window) = app.get_webview_window("main") {
                let window_for_event = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_for_event.hide();
                    }
                });
            }

            if let Err(error) = window::apply_display_settings(
                app.handle(),
                config.target_monitor_index,
                config.always_on_top,
            ) {
                log::warn!("启动时应用显示设置失败：{error}");
            }

            scheduler::spawn(app.handle().clone(), runtime);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::get_snapshot,
            commands::save_config,
            commands::list_monitors,
            commands::apply_display_settings,
            commands::sync_calendars,
            commands::sync_weather,
            commands::geocode_city
        ])
        .run(tauri::generate_context!())
        .expect("error while running DeskTick");
}
