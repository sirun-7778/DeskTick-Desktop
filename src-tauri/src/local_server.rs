use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::config::AppConfig;
use crate::protocol::{
    apply_agent_payload, AgentPayload, AgentState, AgentUpdateEvent, FocusStartEvent,
    FocusStatus,
};
use crate::state::{now_iso, Runtime};
use crate::window::show_main;

/// 内嵌在二进制中的后端 Web 设置页面。
const SETTINGS_HTML: &str = include_str!("../web-settings/index.html");

#[derive(Clone)]
pub struct ServerState {
    pub app: AppHandle,
    pub runtime: Arc<Runtime>,
}

fn state_snapshot(runtime: &Arc<Runtime>) -> Value {
    let config = runtime.config_snapshot();
    let (theme, accent, layout) = runtime.effective_ui();
    let agent = runtime.agent.lock().expect("agent lock poisoned");
    let focus = runtime.focus.lock().expect("focus lock poisoned").clone();
    json!({
        "mode": config.mode,
        "theme": theme,
        "accentColor": accent,
        "layoutPreset": layout,
        "agent": agent.state,
        "uiOverride": agent.ui_override,
        "focus": focus,
        "localHttpPort": config.local_http_port,
    })
}

async fn health(State(state): State<ServerState>) -> Json<Value> {
    let config = state.runtime.config_snapshot();
    Json(json!({
        "status": "ok",
        "mode": config.mode,
        "version": env!("CARGO_PKG_VERSION"),
        "port": config.local_http_port,
    }))
}

async fn get_state(State(state): State<ServerState>) -> Json<Value> {
    Json(state_snapshot(&state.runtime))
}

async fn settings_page() -> Html<&'static str> {
    Html(SETTINGS_HTML)
}

async fn get_config(State(state): State<ServerState>) -> Json<AppConfig> {
    Json(state.runtime.config_snapshot())
}

async fn post_config(
    State(state): State<ServerState>,
    payload: Result<Json<AppConfig>, JsonRejection>,
) -> Response {
    let Json(config) = match payload {
        Ok(value) => value,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("请求体无效：{}", error.body_text()) })),
            )
                .into_response();
        }
    };

    match crate::commands::save_config_for_app(&state.app, &state.runtime, config, true).await {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response(),
    }
}

async fn get_monitors(State(state): State<ServerState>) -> Response {
    match crate::window::list_monitors_for_app(&state.app) {
        Ok(monitors) => (StatusCode::OK, Json(monitors)).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error })),
        )
            .into_response(),
    }
}

async fn post_agent(
    State(state): State<ServerState>,
    payload: Result<Json<AgentPayload>, JsonRejection>,
) -> Response {
    let Json(payload) = match payload {
        Ok(value) => value,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("请求体无效：{}", error.body_text()) })),
            )
                .into_response();
        }
    };

    let now = now_iso();
    let event = {
        let mut agent = state.runtime.agent.lock().expect("agent lock poisoned");
        if let Err(error) = apply_agent_payload(&payload, &mut agent, now.clone()) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": error })),
            )
                .into_response();
        }
        AgentUpdateEvent {
            agent: agent.state.clone(),
            ui_override: agent.ui_override.clone(),
            at: now,
        }
    };

    if let Err(error) = state.app.emit("agent://updated", event) {
        log::warn!("推送 agent://updated 失败：{error}");
    }

    (StatusCode::OK, Json(state_snapshot(&state.runtime))).into_response()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FocusStartRequest {
    #[serde(default)]
    minutes: Option<i64>,
    #[serde(default = "default_auto_start")]
    auto_start: bool,
}

fn default_auto_start() -> bool {
    true
}

async fn post_focus_start(
    State(state): State<ServerState>,
    payload: Result<Json<FocusStartRequest>, JsonRejection>,
) -> Response {
    let Json(request) = match payload {
        Ok(value) => value,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("请求体无效：{}", error.body_text()) })),
            )
                .into_response();
        }
    };

    let minutes = request.minutes.unwrap_or(25);
    if !(1..=120).contains(&minutes) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "minutes 必须在 1~120 之间" })),
        )
            .into_response();
    }
    let minutes = minutes as u32;
    let auto_start = request.auto_start;

    {
        let mut focus = state.runtime.focus.lock().expect("focus lock poisoned");
        focus.status = if auto_start {
            FocusStatus::Running
        } else {
            FocusStatus::Idle
        };
        focus.duration_minutes = minutes;
        focus.remaining_seconds = minutes * 60;
    }

    show_main(&state.app);
    if let Err(error) = state.app.emit(
        "focus://start",
        FocusStartEvent {
            minutes,
            auto_start,
        },
    ) {
        log::warn!("推送 focus://start 失败：{error}");
    }

    (
        StatusCode::OK,
        Json(json!({ "ok": true, "minutes": minutes, "autoStart": auto_start })),
    )
        .into_response()
}

pub fn router(state: ServerState) -> Router {
    Router::new()
        .route("/", get(settings_page))
        .route("/settings", get(settings_page))
        .route("/health", get(health))
        .route("/api/state", get(get_state))
        .route("/api/config", get(get_config).post(post_config))
        .route("/api/monitors", get(get_monitors))
        .route("/api/agent", post(post_agent))
        .route("/api/focus/start", post(post_focus_start))
        .with_state(state)
}

/// 在已绑定的 listener 上启动 Axum 服务，返回可用于关闭的句柄。
pub fn spawn_on(
    listener: tokio::net::TcpListener,
    app: AppHandle,
    runtime: Arc<Runtime>,
) -> tokio::task::AbortHandle {
    let router = router(ServerState { app, runtime });
    let handle = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            log::error!("本地 HTTP 服务异常退出：{error}");
        }
    });
    handle.abort_handle()
}

pub async fn bind_listener(port: u16) -> Result<tokio::net::TcpListener, String> {
    tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|error| format!("无法监听 127.0.0.1:{port}：{error}"))
}

/// 启动本地服务并记录句柄；修改端口时可用返回/记录的新句柄替换。
pub async fn start(app: AppHandle, runtime: Arc<Runtime>) -> Result<(), String> {
    let port = runtime.config_snapshot().local_http_port;
    let handle = bind_and_spawn(port, app, runtime.clone()).await?;
    *runtime.http_handle.lock().expect("http handle lock poisoned") = Some(handle);
    log::info!("本地 HTTP 服务已监听 http://127.0.0.1:{port}");
    Ok(())
}

pub async fn bind_and_spawn(
    port: u16,
    app: AppHandle,
    runtime: Arc<Runtime>,
) -> Result<tokio::task::AbortHandle, String> {
    let listener = bind_listener(port).await?;
    Ok(spawn_on(listener, app, runtime))
}

/// 每 15 秒检查一次 Agent 心跳；超时后回落 idle + sleep 并清空 UI 覆盖。
pub fn spawn_watchdog(app: AppHandle, runtime: Arc<Runtime>) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let timeout = runtime.config_snapshot().agent_timeout_seconds as u64;

            let should_reset = {
                let agent = runtime.agent.lock().expect("agent lock poisoned");
                agent
                    .last_heartbeat
                    .is_some_and(|instant| instant.elapsed().as_secs() >= timeout)
            };
            if !should_reset {
                continue;
            }

            let now = now_iso();
            let event = {
                let mut agent = runtime.agent.lock().expect("agent lock poisoned");
                agent.last_heartbeat = None;
                agent.ui_override = None;
                let state = AgentState {
                    updated_at: Some(now.clone()),
                    ..AgentState::default()
                };
                agent.state = state.clone();
                AgentUpdateEvent {
                    agent: state,
                    ui_override: None,
                    at: now,
                }
            };
            if let Err(error) = app.emit("agent://updated", event) {
                log::warn!("推送心跳超时事件失败：{error}");
            }
            log::info!("Agent 心跳超时，已回落 idle + sleep");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::state::Runtime;

    #[test]
    fn settings_page_is_embedded() {
        assert!(SETTINGS_HTML.contains("后端 Web 设置"));
        assert!(SETTINGS_HTML.contains("saveButton"));
        assert!(SETTINGS_HTML.contains("/api/config"));
    }

    #[test]
    fn snapshot_contains_expected_fields() {
        let runtime = Runtime::new(
            std::env::temp_dir(),
            AppConfig::default(),
            Default::default(),
            None,
        );
        let snapshot = state_snapshot(&runtime);
        assert_eq!(snapshot["mode"], "work");
        assert_eq!(snapshot["theme"], "obsidian");
        assert_eq!(snapshot["layoutPreset"], "standard_3col");
        assert_eq!(snapshot["agent"]["status"], "idle");
        assert_eq!(snapshot["focus"]["status"], "IDLE");
        assert_eq!(snapshot["localHttpPort"], 18480);
    }
}
