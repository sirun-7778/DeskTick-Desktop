use std::sync::Arc;

use chrono::Local;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::calendar_sync::{self, CalendarSyncResult};
use crate::config::{self, AppConfig};
use crate::state::Runtime;
use crate::weather_service::{self, WeatherSnapshot};
use crate::window::{self, MonitorInfo};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub schedule: CalendarSyncResult,
    pub weather: Option<WeatherSnapshot>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveConfigResult {
    pub config: AppConfig,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub fn get_config(runtime: State<'_, Arc<Runtime>>) -> AppConfig {
    runtime.config_snapshot()
}

#[tauri::command]
pub fn get_snapshot(runtime: State<'_, Arc<Runtime>>) -> Snapshot {
    let config = runtime.config_snapshot();
    let schedule = {
        let cache = runtime
            .schedule_cache
            .lock()
            .expect("schedule cache lock poisoned");
        calendar_sync::cached_result(&config, &cache, Local::now())
    };
    let weather = runtime
        .weather_cache
        .lock()
        .expect("weather cache lock poisoned")
        .clone();

    Snapshot { schedule, weather }
}

#[tauri::command]
pub async fn save_config(
    app: AppHandle,
    runtime: State<'_, Arc<Runtime>>,
    config: AppConfig,
) -> Result<SaveConfigResult, String> {
    let errors = config::validate_config(&config);
    if !errors.is_empty() {
        return Err(errors.join("；"));
    }

    if let Some(index) = config.target_monitor_index {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| "主窗口不存在".to_string())?;
        let monitors = window
            .available_monitors()
            .map_err(|error| format!("枚举显示器失败：{error}"))?;
        if index >= monitors.len() {
            return Err(format!(
                "目标显示器索引 {index} 不存在（仅检测到 {} 台显示器）",
                monitors.len()
            ));
        }
    }

    let previous = runtime.config_snapshot();
    let mut warnings = Vec::new();

    config::save_config(&runtime.config_dir, &config)?;
    *runtime.config.lock().expect("config lock poisoned") = config.clone();

    if previous.weather != config.weather {
        let weather_app = app.clone();
        let weather_runtime = Arc::clone(runtime.inner());
        tauri::async_runtime::spawn(async move {
            if let Err(error) = weather_service::refresh(&weather_app, &weather_runtime, true).await {
                log::warn!("天气配置变更后刷新失败：{error}");
            }
        });
    }

    if previous.calendars != config.calendars {
        let calendar_app = app.clone();
        let calendar_runtime = Arc::clone(runtime.inner());
        tauri::async_runtime::spawn(async move {
            if let Err(error) = calendar_sync::sync_all(&calendar_app, &calendar_runtime).await {
                log::warn!("日历配置变更后同步失败：{error}");
            }
        });
    }

    if let Err(error) = window::apply_display_settings(
        &app,
        config.target_monitor_index,
        config.always_on_top,
    ) {
        warnings.push(format!("窗口显示设置应用失败：{error}"));
    }

    if let Err(error) = app.emit("config://updated", &config) {
        log::warn!("推送 config://updated 失败：{error}");
    }

    Ok(SaveConfigResult { config, warnings })
}

#[tauri::command]
pub fn list_monitors(app: AppHandle) -> Result<Vec<MonitorInfo>, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    window::list_monitors(&window)
}

#[tauri::command]
pub fn apply_display_settings(
    app: AppHandle,
    target_monitor_index: Option<usize>,
    always_on_top: bool,
) -> Result<(), String> {
    window::apply_display_settings(&app, target_monitor_index, always_on_top)
}

#[tauri::command]
pub async fn sync_calendars(
    app: AppHandle,
    runtime: State<'_, Arc<Runtime>>,
) -> Result<CalendarSyncResult, String> {
    calendar_sync::sync_all(&app, runtime.inner()).await
}

#[tauri::command]
pub async fn sync_weather(
    app: AppHandle,
    runtime: State<'_, Arc<Runtime>>,
) -> Result<Option<WeatherSnapshot>, String> {
    weather_service::refresh(&app, runtime.inner(), true).await
}

#[tauri::command]
pub async fn geocode_city(query: String) -> Result<Vec<weather_service::GeocodeResult>, String> {
    weather_service::geocode_city(&query).await
}
