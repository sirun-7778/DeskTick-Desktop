use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::{SecondsFormat, Utc};

use crate::calendar_sync::ScheduleCache;
use crate::config::AppConfig;
use crate::protocol::{AgentRuntimeState, FocusState};
use crate::weather_service::WeatherSnapshot;

pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 全应用共享的运行期状态（Tauri managed state 与 Axum state 共用）。
pub struct Runtime {
    pub config_dir: PathBuf,
    pub config: Mutex<AppConfig>,
    pub agent: Mutex<AgentRuntimeState>,
    pub focus: Mutex<FocusState>,
    pub schedule_cache: Mutex<ScheduleCache>,
    pub weather_cache: Mutex<Option<WeatherSnapshot>>,
    pub http_handle: Mutex<Option<tokio::task::AbortHandle>>,
    pub last_calendar_attempts: Mutex<HashMap<String, Instant>>,
    pub last_todo_attempts: Mutex<HashMap<String, Instant>>,
    pub last_weather_attempt: Mutex<Option<Instant>>,
    pub sync_lock: tokio::sync::Mutex<()>,
    pub todo_sync_lock: tokio::sync::Mutex<()>,
}

impl Runtime {
    pub fn new(
        config_dir: PathBuf,
        config: AppConfig,
        schedule_cache: ScheduleCache,
        weather_cache: Option<WeatherSnapshot>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config_dir,
            config: Mutex::new(config),
            agent: Mutex::new(AgentRuntimeState::default()),
            focus: Mutex::new(FocusState::default()),
            schedule_cache: Mutex::new(schedule_cache),
            weather_cache: Mutex::new(weather_cache),
            http_handle: Mutex::new(None),
            last_calendar_attempts: Mutex::new(HashMap::new()),
            last_todo_attempts: Mutex::new(HashMap::new()),
            last_weather_attempt: Mutex::new(None),
            sync_lock: tokio::sync::Mutex::new(()),
            todo_sync_lock: tokio::sync::Mutex::new(()),
        })
    }

    pub fn config_snapshot(&self) -> AppConfig {
        self.config.lock().expect("config lock poisoned").clone()
    }

    /// 当前生效的 UI 值（Agent 覆盖优先）。
    pub fn effective_ui(&self) -> (crate::config::ThemeId, Option<String>, crate::config::LayoutPresetId) {
        let config = self.config_snapshot();
        let agent = self.agent.lock().expect("agent lock poisoned");
        let override_ui = agent.ui_override.as_ref();
        let theme = override_ui.and_then(|ui| ui.theme).unwrap_or(config.theme);
        let accent = override_ui
            .and_then(|ui| ui.accent_color.clone())
            .or(config.accent_color_override.clone());
        let layout = override_ui
            .and_then(|ui| ui.layout_preset)
            .unwrap_or(config.layout_preset);
        (theme, accent, layout)
    }
}
