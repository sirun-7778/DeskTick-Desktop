use std::sync::Arc;

use chrono::Local;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::calendar_sync::{self, CalendarSyncResult};
use crate::config::{self, AppConfig};
use crate::hotkeys;
use crate::local_server;
use crate::protocol::{AgentState, FocusState, UiOverride};
use crate::state::Runtime;
use crate::weather_service::{self, WeatherSnapshot};
use crate::window::{self, MonitorInfo};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub agent: AgentState,
    pub focus: FocusState,
    pub ui_override: Option<UiOverride>,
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
    let (agent_state, ui_override) = {
        let agent = runtime.agent.lock().expect("agent lock poisoned");
        (agent.state.clone(), agent.ui_override.clone())
    };
    let focus = runtime.focus.lock().expect("focus lock poisoned").clone();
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

    Snapshot {
        agent: agent_state,
        focus,
        ui_override,
        schedule,
        weather,
    }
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

    // 端口变化：先在新端口绑定并启动，成功后再切换，失败时保持旧服务不变。
    let mut new_server_handle = None;
    if config.local_http_port != previous.local_http_port {
        match local_server::bind_and_spawn(
            config.local_http_port,
            app.clone(),
            runtime.inner().clone(),
        )
        .await
        {
            Ok(handle) => new_server_handle = Some(handle),
            Err(error) => return Err(error),
        }
    }

    if let Err(error) = config::save_config(&runtime.config_dir, &config) {
        if let Some(handle) = new_server_handle.take() {
            handle.abort();
        }
        return Err(error);
    }

    *runtime.config.lock().expect("config lock poisoned") = config.clone();

    if let Some(handle) = new_server_handle {
        if let Some(old) = runtime
            .http_handle
            .lock()
            .expect("http handle lock poisoned")
            .replace(handle)
        {
            old.abort();
        }
    }

    if previous.weather != config.weather {
        let weather_app = app.clone();
        let weather_runtime = Arc::clone(runtime.inner());
        tauri::async_runtime::spawn(async move {
            if let Err(error) = weather_service::refresh(&weather_app, &weather_runtime, true).await {
                log::warn!("天气配置变更后刷新失败：{error}");
            }
        });
    }

    if previous.todo_feeds != config.todo_feeds {
        let todo_app = app.clone();
        let todo_runtime = Arc::clone(runtime.inner());
        tauri::async_runtime::spawn(async move {
            if let Err(error) = crate::todo_sync::sync_all(&todo_app, &todo_runtime).await {
                log::warn!("待办配置变更后同步失败：{error}");
            }
        });
    }

    if previous.hotkeys.toggle_focus != config.hotkeys.toggle_focus
        || previous.hotkeys.toggle_pin != config.hotkeys.toggle_pin
    {
        warnings.extend(hotkeys::register_global_hotkeys(&app, &config.hotkeys));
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

#[tauri::command]
pub async fn sync_todo_feeds(
    app: AppHandle,
    runtime: State<'_, Arc<Runtime>>,
) -> Result<crate::todo_sync::TodoSyncResult, String> {
    crate::todo_sync::sync_all(&app, runtime.inner()).await
}

#[tauri::command]
pub fn set_focus_state(
    runtime: State<'_, Arc<Runtime>>,
    state: FocusState,
) -> Result<(), String> {
    if !(1..=120).contains(&state.duration_minutes) {
        return Err("聚焦时长需在 1~120 分钟之间".into());
    }
    if state.remaining_seconds > state.duration_minutes * 60 {
        return Err("remainingSeconds 超出范围".into());
    }
    *runtime.focus.lock().expect("focus lock poisoned") = state;
    Ok(())
}
