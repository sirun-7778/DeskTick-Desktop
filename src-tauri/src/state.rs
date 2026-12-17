use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::{SecondsFormat, Utc};

use crate::calendar_sync::ScheduleCache;
use crate::config::AppConfig;
use crate::weather_service::WeatherSnapshot;

pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 全应用共享的运行期状态。
pub struct Runtime {
    pub config_dir: PathBuf,
    pub config: Mutex<AppConfig>,
    pub schedule_cache: Mutex<ScheduleCache>,
    pub weather_cache: Mutex<Option<WeatherSnapshot>>,
    pub last_calendar_attempts: Mutex<HashMap<String, Instant>>,
    pub last_weather_attempt: Mutex<Option<Instant>>,
    pub sync_lock: tokio::sync::Mutex<()>,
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
            schedule_cache: Mutex::new(schedule_cache),
            weather_cache: Mutex::new(weather_cache),
            last_calendar_attempts: Mutex::new(HashMap::new()),
            last_weather_attempt: Mutex::new(None),
            sync_lock: tokio::sync::Mutex::new(()),
        })
    }

    pub fn config_snapshot(&self) -> AppConfig {
        self.config.lock().expect("config lock poisoned").clone()
    }
}
