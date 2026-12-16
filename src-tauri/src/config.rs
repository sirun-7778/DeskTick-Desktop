use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::protocol::is_valid_hex_color;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SceneMode {
    #[default]
    Work,
    Study,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    Obsidian,
    Braun,
    NightFocus,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayoutPresetId {
    #[default]
    #[serde(rename = "standard_3col")]
    Standard3col,
    AgentWide,
    FocusMinimal,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CalendarSourceType {
    #[default]
    Ics,
    Caldav,
    /// Exchange ActiveSync (used by WeCom's current "同步至其他日历" Exchange account).
    Exchange,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WeatherProvider {
    #[default]
    OpenMeteo,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarSource {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: CalendarSourceType,
    pub url: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    pub enabled: bool,
    pub sync_interval_minutes: u32,
}

impl Default for CalendarSource {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: CalendarSourceType::Ics,
            url: String::new(),
            username: None,
            password: None,
            enabled: true,
            sync_interval_minutes: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TodoFeedConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub sync_interval_minutes: u32,
}

impl Default for TodoFeedConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "滴答清单待办".into(),
            url: String::new(),
            enabled: true,
            sync_interval_minutes: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WeatherConfig {
    pub provider: WeatherProvider,
    pub city_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub refresh_minutes: u32,
    /// 扩展字段：custom 服务时的 Open-Meteo 兼容接口地址。
    #[serde(default)]
    pub custom_api_url: Option<String>,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            provider: WeatherProvider::OpenMeteo,
            city_name: "北京".into(),
            latitude: 39.9042,
            longitude: 116.4074,
            refresh_minutes: 60,
            custom_api_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NightSleepConfig {
    pub enabled: bool,
    pub start_hour: u8,
    pub end_hour: u8,
    pub dim_opacity: f64,
    pub wake_seconds: u32,
}

impl Default for NightSleepConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            start_hour: 23,
            end_hour: 7,
            dim_opacity: 0.15,
            wake_seconds: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PixelShiftConfig {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub max_offset_px: u32,
}

impl Default for PixelShiftConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_minutes: 30,
            max_offset_px: 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HotkeyConfig {
    pub toggle_focus: String,
    pub toggle_pin: String,
    pub select_prev: String,
    pub select_next: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            toggle_focus: "Alt+F".into(),
            toggle_pin: "Alt+P".into(),
            select_prev: "Alt+Up".into(),
            select_next: "Alt+Down".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub version: String,
    pub mode: SceneMode,
    pub theme: ThemeId,
    pub layout_preset: LayoutPresetId,
    #[serde(default)]
    pub accent_color_override: Option<String>,
    pub target_monitor_index: Option<usize>,
    pub always_on_top: bool,
    #[serde(default)]
    pub exam_or_milestone_title: Option<String>,
    #[serde(default)]
    pub exam_or_milestone_date: Option<String>,
    pub hotkeys: HotkeyConfig,
    pub night_sleep: NightSleepConfig,
    pub pixel_shift: PixelShiftConfig,
    pub weather: WeatherConfig,
    pub calendars: Vec<CalendarSource>,
    #[serde(default)]
    pub todo_feeds: Vec<TodoFeedConfig>,
    pub local_http_port: u16,
    pub agent_timeout_seconds: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").into(),
            mode: SceneMode::Work,
            theme: ThemeId::Obsidian,
            layout_preset: LayoutPresetId::Standard3col,
            accent_color_override: None,
            target_monitor_index: None,
            always_on_top: false,
            exam_or_milestone_title: None,
            exam_or_milestone_date: None,
            hotkeys: HotkeyConfig::default(),
            night_sleep: NightSleepConfig::default(),
            pixel_shift: PixelShiftConfig::default(),
            weather: WeatherConfig::default(),
            calendars: Vec::new(),
            todo_feeds: Vec::new(),
            local_http_port: 18480,
            agent_timeout_seconds: 600,
        }
    }
}

/// 配置目录：Windows `%APPDATA%/DeskTick`，macOS `~/Library/Application Support/DeskTick`，
/// Linux `~/.config/desktick`。
pub fn default_config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    #[cfg(target_os = "linux")]
    let name = "desktick";
    #[cfg(not(target_os = "linux"))]
    let name = "DeskTick";
    base.join(name)
}

fn is_http_url(value: &str) -> bool {
    reqwest::Url::parse(value)
        .map(|url| matches!(url.scheme(), "http" | "https"))
        .unwrap_or(false)
}

pub fn validate_config(config: &AppConfig) -> Vec<String> {
    let mut errors = Vec::new();

    if config.version.trim().is_empty() {
        errors.push("version 不能为空".into());
    }
    if let Some(color) = &config.accent_color_override {
        if !color.is_empty() && !is_valid_hex_color(color) {
            errors.push("强调色必须是 #RRGGBB 格式".into());
        }
    }
    if let Some(date) = &config.exam_or_milestone_date {
        if !date.is_empty()
            && (date.len() != 10 || NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
        {
            errors.push("目标日期需为合法的 YYYY-MM-DD".into());
        }
    }

    if config.night_sleep.start_hour > 23 {
        errors.push("休眠开始小时需在 0~23 之间".into());
    }
    if config.night_sleep.end_hour > 23 {
        errors.push("休眠结束小时需在 0~23 之间".into());
    }
    if !(0.05..=0.95).contains(&config.night_sleep.dim_opacity) {
        errors.push("休眠可见度需在 0.05~0.95 之间".into());
    }
    if !(1..=3600).contains(&config.night_sleep.wake_seconds) {
        errors.push("临时唤醒秒数需在 1~3600 之间".into());
    }

    if !(1..=1440).contains(&config.pixel_shift.interval_minutes) {
        errors.push("像素偏移周期需在 1~1440 分钟之间".into());
    }
    if config.pixel_shift.max_offset_px > 8 {
        errors.push("像素偏移幅度需在 0~8 之间".into());
    }

    if config.weather.city_name.trim().is_empty() {
        errors.push("城市名称不能为空".into());
    }
    if !config.weather.latitude.is_finite()
        || !(-90.0..=90.0).contains(&config.weather.latitude)
    {
        errors.push("纬度需在 -90~90 之间".into());
    }
    if !config.weather.longitude.is_finite()
        || !(-180.0..=180.0).contains(&config.weather.longitude)
    {
        errors.push("经度需在 -180~180 之间".into());
    }
    if !(1..=1440).contains(&config.weather.refresh_minutes) {
        errors.push("天气刷新周期需在 1~1440 分钟之间".into());
    }
    if let Some(url) = &config.weather.custom_api_url {
        if !url.is_empty() && !is_http_url(url) {
            errors.push("自定义天气接口必须是 http(s) 地址".into());
        }
    }

    let mut ids = HashSet::new();
    for (index, source) in config.calendars.iter().enumerate() {
        let label = format!("日历源 #{}", index + 1);
        if source.id.trim().is_empty() {
            errors.push(format!("{label} 缺少 id"));
        } else if !ids.insert(source.id.clone()) {
            errors.push(format!("{label} 的 id 重复"));
        }
        if source.name.trim().is_empty() {
            errors.push(format!("{label} 缺少名称"));
        }
        if !is_http_url(&source.url) {
            errors.push(format!("{label} 的地址必须是 http(s) URL"));
        }
        if !(1..=1440).contains(&source.sync_interval_minutes) {
            errors.push(format!("{label} 的同步周期需在 1~1440 分钟之间"));
        }
    }

    let mut todo_feed_ids = HashSet::new();
    for (index, feed) in config.todo_feeds.iter().enumerate() {
        let label = format!("待办同步源 #{}", index + 1);
        if feed.id.trim().is_empty() {
            errors.push(format!("{label} 缺少 id"));
        } else if !todo_feed_ids.insert(feed.id.clone()) {
            errors.push(format!("{label} 的 id 重复"));
        }
        if feed.name.trim().is_empty() {
            errors.push(format!("{label} 缺少名称"));
        }
        if !is_http_url(&feed.url) {
            errors.push(format!("{label} 的订阅链接必须是 http(s) URL"));
        }
        if !(1..=1440).contains(&feed.sync_interval_minutes) {
            errors.push(format!("{label} 的同步周期需在 1~1440 分钟之间"));
        }
    }

    if config.hotkeys.toggle_focus.trim().is_empty() {
        errors.push("聚焦快捷键不能为空".into());
    }
    if config.hotkeys.toggle_pin.trim().is_empty() {
        errors.push("置顶快捷键不能为空".into());
    }
    if config.hotkeys.select_prev.trim().is_empty() {
        errors.push("上一项快捷键不能为空".into());
    }
    if config.hotkeys.select_next.trim().is_empty() {
        errors.push("下一项快捷键不能为空".into());
    }

    if config.local_http_port < 1024 {
        errors.push("本地 HTTP 端口需在 1024~65535 之间".into());
    }
    if !(10..=86400).contains(&config.agent_timeout_seconds) {
        errors.push("Agent 心跳超时需在 10~86400 秒之间".into());
    }

    errors
}

/// 对从磁盘读入的配置做容错纠正，避免手工改坏后应用无法启动。
pub fn sanitize_config(mut config: AppConfig) -> AppConfig {
    let defaults = AppConfig::default();
    if config.version.trim().is_empty() {
        config.version = defaults.version;
    }
    if config.accent_color_override.as_deref().is_some_and(|color| color.is_empty() || !is_valid_hex_color(color)) {
        config.accent_color_override = None;
    }
    if config
        .exam_or_milestone_date
        .as_deref()
        .is_some_and(|date| date.is_empty() || NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
    {
        config.exam_or_milestone_date = None;
    }
    if config.exam_or_milestone_title.as_deref().is_some_and(|title| title.trim().is_empty()) {
        config.exam_or_milestone_title = None;
    }
    config.night_sleep.start_hour = config.night_sleep.start_hour.min(23);
    config.night_sleep.end_hour = config.night_sleep.end_hour.min(23);
    if !config.night_sleep.dim_opacity.is_finite() {
        config.night_sleep.dim_opacity = 0.15;
    }
    config.night_sleep.dim_opacity = config.night_sleep.dim_opacity.clamp(0.05, 0.95);
    config.night_sleep.wake_seconds = config.night_sleep.wake_seconds.clamp(1, 3600);
    config.pixel_shift.interval_minutes = config.pixel_shift.interval_minutes.clamp(1, 1440);
    config.pixel_shift.max_offset_px = config.pixel_shift.max_offset_px.min(8);
    if config.weather.city_name.trim().is_empty() {
        config.weather.city_name = defaults.weather.city_name;
    }
    if !config.weather.latitude.is_finite() {
        config.weather.latitude = defaults.weather.latitude;
    }
    if !config.weather.longitude.is_finite() {
        config.weather.longitude = defaults.weather.longitude;
    }
    config.weather.latitude = config.weather.latitude.clamp(-90.0, 90.0);
    config.weather.longitude = config.weather.longitude.clamp(-180.0, 180.0);
    config.weather.refresh_minutes = config.weather.refresh_minutes.clamp(1, 1440);
    if config
        .weather
        .custom_api_url
        .as_deref()
        .is_some_and(|url| url.is_empty() || !is_http_url(url))
    {
        config.weather.custom_api_url = None;
    }
    if config.hotkeys.toggle_focus.trim().is_empty() {
        config.hotkeys.toggle_focus = defaults.hotkeys.toggle_focus;
    }
    if config.hotkeys.toggle_pin.trim().is_empty() {
        config.hotkeys.toggle_pin = defaults.hotkeys.toggle_pin;
    }
    if config.hotkeys.select_prev.trim().is_empty() {
        config.hotkeys.select_prev = defaults.hotkeys.select_prev;
    }
    if config.hotkeys.select_next.trim().is_empty() {
        config.hotkeys.select_next = defaults.hotkeys.select_next;
    }
    if config.local_http_port < 1024 {
        config.local_http_port = defaults.local_http_port;
    }
    config.agent_timeout_seconds = config.agent_timeout_seconds.clamp(10, 86400);
    // WeCom's current "同步至其他日历" page hands out an Exchange account.
    // Older DeskTick versions stored that flow as a CalDAV source pointing at
    // caldav.wecom.work; migrate it transparently so existing setups keep working.
    for source in &mut config.calendars {
        if source.kind == CalendarSourceType::Caldav {
            let lower = source.url.trim().to_ascii_lowercase();
            if lower.contains("caldav.wecom.work")
                || lower == "wecom.work"
                || lower.contains("://wecom.work")
            {
                source.kind = CalendarSourceType::Exchange;
                source.url = "https://wecom.work".into();
            }
        }
    }
    config
}

pub fn config_file(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn load_config(dir: &Path) -> AppConfig {
    let path = config_file(dir);
    let parsed = match fs::read_to_string(&path) {
        Ok(text) => match parse_config_text(&text) {
            Ok(config) => sanitize_config(config),
            Err(error) => {
                log::warn!("config.json 解析失败，使用默认配置：{error}");
                AppConfig::default()
            }
        },
        Err(_) => AppConfig::default(),
    };
    parsed
}

fn parse_config_text(text: &str) -> Result<AppConfig, serde_json::Error> {
    let mut value: serde_json::Value = serde_json::from_str(text)?;
    // Agent mode was removed in v0.1.1. Keep the rest of a legacy config but
    // fall back to the normal work scene instead of failing to deserialize it.
    if value.get("mode").and_then(|mode| mode.as_str()) == Some("agent") {
        value["mode"] = serde_json::Value::String("work".into());
    }
    serde_json::from_value(value)
}

pub fn save_config(dir: &Path, config: &AppConfig) -> Result<(), String> {
    let errors = validate_config(config);
    if !errors.is_empty() {
        return Err(errors.join("；"));
    }
    fs::create_dir_all(dir).map_err(|error| format!("无法创建配置目录：{error}"))?;
    let json = serde_json::to_string_pretty(config).map_err(|error| format!("序列化配置失败：{error}"))?;
    let destination = config_file(dir);
    let temp = dir.join("config.json.tmp");
    fs::write(&temp, &json).map_err(|error| format!("写入配置临时文件失败：{error}"))?;
    match fs::rename(&temp, &destination) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::write(&destination, &json).map_err(|error| format!("写入配置失败：{error}"))?;
            let _ = fs::remove_file(&temp);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid_and_camel_case() {
        let config = AppConfig::default();
        assert!(validate_config(&config).is_empty());
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["localHttpPort"], 18480);
        assert_eq!(json["layoutPreset"], "standard_3col");
        assert_eq!(json["weather"]["provider"], "open-meteo");
        assert_eq!(json["nightSleep"]["wakeSeconds"], 10);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let config: AppConfig = serde_json::from_str(r#"{"mode":"study","localHttpPort":19000}"#).unwrap();
        assert_eq!(config.mode, SceneMode::Study);
        assert_eq!(config.local_http_port, 19000);
        assert_eq!(config.theme, ThemeId::Obsidian);
        assert_eq!(config.hotkeys.toggle_focus, "Alt+F");
        assert_eq!(config.agent_timeout_seconds, 600);
    }

    #[test]
    fn rejects_invalid_values() {
        let mut config = AppConfig::default();
        config.accent_color_override = Some("orange".into());
        config.local_http_port = 80;
        config.weather.latitude = 100.0;
        config.calendars.push(CalendarSource {
            id: "x".into(),
            name: "".into(),
            url: "not-a-url".into(),
            ..Default::default()
        });
        let errors = validate_config(&config);
        assert!(errors.iter().any(|e| e.contains("强调色")));
        assert!(errors.iter().any(|e| e.contains("端口")));
        assert!(errors.iter().any(|e| e.contains("纬度")));
        assert!(errors.iter().any(|e| e.contains("日历源")));
    }

    #[test]
    fn sanitize_clamps_values() {
        let mut config = AppConfig::default();
        config.night_sleep.dim_opacity = 5.0;
        config.agent_timeout_seconds = 1;
        config.local_http_port = 80;
        config.accent_color_override = Some("bad".into());
        let config = sanitize_config(config);
        assert_eq!(config.night_sleep.dim_opacity, 0.95);
        assert_eq!(config.agent_timeout_seconds, 10);
        assert_eq!(config.local_http_port, 18480);
        assert_eq!(config.accent_color_override, None);
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn saves_and_loads_roundtrip() {
        let dir = test_dir("config-roundtrip");
        let mut config = AppConfig::default();
        config.mode = SceneMode::Study;
        config.local_http_port = 19001;
        save_config(&dir, &config).unwrap();
        let loaded = load_config(&dir);
        assert_eq!(loaded.mode, SceneMode::Study);
        assert_eq!(loaded.local_http_port, 19001);
        assert!(config_file(&dir).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_agent_mode_migrates_to_work_without_losing_settings() {
        let legacy = r#"{"version":"0.1.0","mode":"agent","localHttpPort":19123}"#;
        let config = sanitize_config(parse_config_text(legacy).unwrap());
        assert_eq!(config.mode, SceneMode::Work);
        assert_eq!(config.local_http_port, 19123);
    }

    #[test]
    fn migrates_legacy_wecom_caldav_source_to_exchange() {
        let mut config = AppConfig::default();
        config.calendars.push(CalendarSource {
            id: "wecom".into(),
            name: "企业微信日程".into(),
            kind: CalendarSourceType::Caldav,
            url: "https://caldav.wecom.work".into(),
            username: Some("user@example.wecom.work".into()),
            password: Some("secret".into()),
            ..Default::default()
        });
        let config = sanitize_config(config);
        assert_eq!(config.calendars[0].kind, CalendarSourceType::Exchange);
        assert_eq!(config.calendars[0].url, "https://wecom.work");
        assert_eq!(
            config.calendars[0].username.as_deref(),
            Some("user@example.wecom.work")
        );
        assert!(validate_config(&config).is_empty());
    }
}
