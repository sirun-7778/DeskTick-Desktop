use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SceneMode {
    #[default]
    Work,
    Student,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SkinId {
    #[default]
    Eink,
    Braun,
    Cyber,
    Qinghua,
    Peach,
    Bamboo,
}

/// Which pill/source colour an item belongs to in the dashboard UI.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SourceKey {
    Wecom,
    Feishu,
    Dingtalk,
    Dida,
    #[default]
    Personal,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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
    /// Colour/filter category: 企微蓝 / 飞书绿 / 钉钉橙 / 个人紫。
    #[serde(default)]
    pub source_key: SourceKey,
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
            source_key: SourceKey::Personal,
            enabled: true,
            sync_interval_minutes: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WeatherConfig {
    pub city_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub refresh_minutes: u32,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            city_name: "北京".into(),
            latitude: 39.9042,
            longitude: 116.4074,
            refresh_minutes: 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub version: String,
    /// Kept for the live UI mode switch (work / student).
    pub mode: SceneMode,
    pub skin: SkinId,
    pub target_monitor_index: Option<usize>,
    pub always_on_top: bool,
    pub weather: WeatherConfig,
    pub calendars: Vec<CalendarSource>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").into(),
            mode: SceneMode::Work,
            skin: SkinId::Eink,
            target_monitor_index: None,
            always_on_top: false,
            weather: WeatherConfig::default(),
            calendars: Vec::new(),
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
    if config.weather.city_name.trim().is_empty() {
        errors.push("城市名称不能为空".into());
    }
    if !config.weather.latitude.is_finite() || !(-90.0..=90.0).contains(&config.weather.latitude) {
        errors.push("纬度需在 -90~90 之间".into());
    }
    if !config.weather.longitude.is_finite() || !(-180.0..=180.0).contains(&config.weather.longitude) {
        errors.push("经度需在 -180~180 之间".into());
    }
    if !(1..=1440).contains(&config.weather.refresh_minutes) {
        errors.push("天气刷新周期需在 1~1440 分钟之间".into());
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

    errors
}

fn infer_source_key(source: &CalendarSource) -> SourceKey {
    let text = format!("{} {} {}", source.name, source.url, source.username.clone().unwrap_or_default())
        .to_ascii_lowercase();
    if text.contains("wecom") || text.contains("weixin") || text.contains("企业微信") || text.contains("企微") {
        SourceKey::Wecom
    } else if text.contains("feishu") || text.contains("lark") || text.contains("飞书") {
        SourceKey::Feishu
    } else if text.contains("dingtalk") || text.contains("钉钉") {
        SourceKey::Dingtalk
    } else if text.contains("滴答") || text.contains("dida") || text.contains("ticktick") {
        SourceKey::Dida
    } else {
        SourceKey::Personal
    }
}

/// 对从磁盘读入的配置做容错纠正，避免手工改坏后应用无法启动。
pub fn sanitize_config(mut config: AppConfig) -> AppConfig {
    let defaults = AppConfig::default();
    if config.version.trim().is_empty() {
        config.version = defaults.version;
    }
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

    for source in &mut config.calendars {
        // WeCom's current "同步至其他日历" page hands out an Exchange account.
        // Older DeskTick versions stored that flow as a CalDAV source pointing at
        // caldav.wecom.work; migrate it transparently so existing setups keep working.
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
        // Configs created before source colour categories existed get inferred
        // from the provider name/URL; explicit non-personal choices are kept.
        if source.source_key == SourceKey::Personal {
            source.source_key = infer_source_key(source);
        }
    }
    config
}

pub fn config_file(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn load_config(dir: &Path) -> AppConfig {
    let path = config_file(dir);
    match fs::read_to_string(&path) {
        Ok(text) => match parse_config_text(&text) {
            Ok(config) => sanitize_config(config),
            Err(error) => {
                log::warn!("config.json 解析失败，使用默认配置：{error}");
                AppConfig::default()
            }
        },
        Err(_) => AppConfig::default(),
    }
}

fn parse_config_text(text: &str) -> Result<AppConfig, serde_json::Error> {
    let mut value: serde_json::Value = serde_json::from_str(text)?;
    match value.get("mode").and_then(|mode| mode.as_str()) {
        // Older DeskTick versions used "study"; Agent mode was removed earlier.
        Some("study") => value["mode"] = serde_json::Value::String("student".into()),
        Some("agent") => value["mode"] = serde_json::Value::String("work".into()),
        _ => {}
    }
    serde_json::from_value(value)
}

pub fn save_config(dir: &Path, config: &AppConfig) -> Result<(), String> {
    let errors = validate_config(config);
    if !errors.is_empty() {
        return Err(errors.join("；"));
    }
    fs::create_dir_all(dir).map_err(|error| format!("无法创建配置目录：{error}"))?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|error| format!("序列化配置失败：{error}"))?;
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
        assert_eq!(json["mode"], "work");
        assert_eq!(json["skin"], "eink");
        assert!(json.get("weather").and_then(|weather| weather.get("cityName")).is_some());
        assert!(json.get("targetMonitorIndex").is_some());
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let config: AppConfig = parse_config_text(r#"{"mode":"student"}"#).unwrap();
        assert_eq!(config.mode, SceneMode::Student);
        assert_eq!(config.weather.city_name, "北京");
        assert!(config.calendars.is_empty());
        assert_eq!(config.skin, SkinId::Eink);
    }

    #[test]
    fn sanitize_clamps_values() {
        let config = AppConfig {
            weather: WeatherConfig {
                city_name: "  ".into(),
                latitude: 999.0,
                longitude: -999.0,
                refresh_minutes: 99999,
            },
            ..AppConfig::default()
        };
        let clean = sanitize_config(config);
        assert_eq!(clean.weather.city_name, "北京");
        assert_eq!(clean.weather.latitude, 90.0);
        assert_eq!(clean.weather.longitude, -180.0);
        assert_eq!(clean.weather.refresh_minutes, 1440);
    }

    #[test]
    fn rejects_invalid_values() {
        let mut config = AppConfig::default();
        config.weather.city_name.clear();
        config.calendars.push(CalendarSource {
            id: "a".into(),
            name: "A".into(),
            url: "ftp://example.com/calendar.ics".into(),
            ..CalendarSource::default()
        });
        let errors = validate_config(&config);
        assert!(errors.iter().any(|error| error.contains("城市")));
        assert!(errors.iter().any(|error| error.contains("http(s)")));
    }

    #[test]
    fn saves_and_loads_roundtrip() {
        let dir = test_dir("config-roundtrip");
        let mut config = AppConfig::default();
        config.mode = SceneMode::Student;
        config.weather.city_name = "威海".into();
        save_config(&dir, &config).unwrap();
        let loaded = load_config(&dir);
        assert_eq!(loaded.mode, SceneMode::Student);
        assert_eq!(loaded.weather.city_name, "威海");
        assert!(config_file(&dir).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_study_and_agent_modes() {
        let study: AppConfig = parse_config_text(r#"{"mode":"study","weather":{"cityName":"威海"}}"#).unwrap();
        assert_eq!(study.mode, SceneMode::Student);
        assert_eq!(study.weather.city_name, "威海");

        let agent: AppConfig = parse_config_text(r#"{"mode":"agent","weather":{"cityName":"威海"}}"#).unwrap();
        assert_eq!(agent.mode, SceneMode::Work);
        assert_eq!(agent.weather.city_name, "威海");
    }

    #[test]
    fn loads_three_ui_skins() {
        let cyber: AppConfig = parse_config_text(r#"{"skin":"cyber"}"#).unwrap();
        assert_eq!(cyber.skin, SkinId::Cyber);
        let braun: AppConfig = parse_config_text(r#"{"mode":"work","skin":"braun"}"#).unwrap();
        assert_eq!(braun.skin, SkinId::Braun);
        for (raw, expected) in [
            ("qinghua", SkinId::Qinghua),
            ("peach", SkinId::Peach),
            ("bamboo", SkinId::Bamboo),
        ] {
            let config: AppConfig =
                parse_config_text(&format!(r#"{{"skin":"{raw}"}}"#)).unwrap();
            assert_eq!(config.skin, expected);
        }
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
            ..CalendarSource::default()
        });
        let config = sanitize_config(config);
        assert_eq!(config.calendars[0].kind, CalendarSourceType::Exchange);
        assert_eq!(config.calendars[0].url, "https://wecom.work");
        assert_eq!(config.calendars[0].source_key, SourceKey::Wecom);
        assert_eq!(config.calendars[0].username.as_deref(), Some("user@example.wecom.work"));
        assert!(validate_config(&config).is_empty());
    }

    #[test]
    fn infers_source_colours_from_name_or_url() {
        let sources = [
            ("飞书日历", SourceKey::Feishu),
            ("钉钉日历", SourceKey::Dingtalk),
            ("滴答清单", SourceKey::Dida),
            ("企业微信日程", SourceKey::Wecom),
            ("个人课表", SourceKey::Personal),
        ];
        for (name, expected) in sources {
            let mut config = AppConfig::default();
            config.calendars.push(CalendarSource {
                id: "s".into(),
                name: name.into(),
                url: "https://calendar.example.com/".into(),
                ..CalendarSource::default()
            });
            let clean = sanitize_config(config);
            assert_eq!(clean.calendars[0].source_key, expected, "{name}");
        }
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }
}
