use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::config::{WeatherConfig, WeatherProvider};
use crate::state::{now_iso, Runtime};

pub const CACHE_FILE: &str = "cache_weather.json";
const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/forecast";
const GEOCODING_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const FETCH_TIMEOUT_SECS: u64 = 12;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    pub temperature_c: f64,
    pub temp_min_c: f64,
    pub temp_max_c: f64,
    pub weather_code: i64,
    pub description: String,
    pub updated_at: String,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeocodeResult {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default)]
    pub admin1: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub timezone: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GeocodeItem {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    admin1: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GeocodeResponse {
    results: Option<Vec<GeocodeItem>>,
}

fn build_geocode_results(body: &str) -> Result<Vec<GeocodeResult>, String> {
    let response: GeocodeResponse = serde_json::from_str(body)
        .map_err(|error| format!("城市搜索响应解析失败：{error}"))?;
    let results: Vec<GeocodeResult> = response
        .results
        .unwrap_or_default()
        .into_iter()
        .filter(|item| {
            item.latitude.is_finite()
                && item.longitude.is_finite()
                && (-90.0..=90.0).contains(&item.latitude)
                && (-180.0..=180.0).contains(&item.longitude)
        })
        .map(|item| GeocodeResult {
            name: item.name,
            latitude: item.latitude,
            longitude: item.longitude,
            admin1: item.admin1,
            country: item.country,
            timezone: item.timezone,
        })
        .collect();
    if results.is_empty() {
        return Err("没有找到匹配的城市，请换个写法或手动填写经纬度".into());
    }
    Ok(results)
}

/// 通过 Open-Meteo 官方 Geocoding API 把城市名/邮编解析成经纬度。
pub async fn geocode_city(query: &str) -> Result<Vec<GeocodeResult>, String> {
    let query = query.trim();
    if query.chars().count() < 2 {
        return Err("请输入至少 2 个字的城市名".into());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .user_agent(format!("DeskTick/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;
    let response = client
        .get(GEOCODING_URL)
        .query(&[
            ("name", query),
            ("count", "5"),
            ("language", "zh"),
            ("format", "json"),
        ])
        .send()
        .await
        .map_err(|error| format!("城市搜索网络请求失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("城市搜索接口返回 HTTP {}", response.status().as_u16()));
    }
    let body = response
        .text()
        .await
        .map_err(|error| format!("读取城市搜索响应失败：{error}"))?;
    build_geocode_results(&body)
}

pub fn describe_weather_code(code: i64) -> &'static str {
    match code {
        0 => "晴",
        1 => "晴间多云",
        2 => "多云",
        3 => "阴",
        45 | 48 => "雾",
        51 | 53 | 55 => "毛毛雨",
        56 | 57 => "冻毛毛雨",
        61 => "小雨",
        63 => "中雨",
        65 => "大雨",
        66 | 67 => "冻雨",
        71 => "小雪",
        73 => "中雪",
        75 => "大雪",
        77 => "米雪",
        80 => "阵雨",
        81 => "强阵雨",
        82 => "暴雨",
        85 | 86 => "阵雪",
        95 => "雷阵雨",
        96 | 99 => "雷暴伴冰雹",
        _ => "未知天气",
    }
}

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    current: Option<OpenMeteoCurrent>,
    daily: Option<OpenMeteoDaily>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: Option<f64>,
    weather_code: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoDaily {
    temperature_2m_max: Option<Vec<f64>>,
    temperature_2m_min: Option<Vec<f64>>,
}

fn build_snapshot(body: &str) -> Result<WeatherSnapshot, String> {
    let response: OpenMeteoResponse =
        serde_json::from_str(body).map_err(|error| format!("天气响应解析失败：{error}"))?;
    let current = response.current.ok_or_else(|| "天气响应缺少 current 字段".to_string())?;
    let daily = response.daily.ok_or_else(|| "天气响应缺少 daily 字段".to_string())?;
    let temperature = current
        .temperature_2m
        .filter(|value| value.is_finite())
        .ok_or_else(|| "天气响应缺少当前气温".to_string())?;
    let code = current
        .weather_code
        .ok_or_else(|| "天气响应缺少天气代码".to_string())?;
    let max = daily
        .temperature_2m_max
        .and_then(|values| values.into_iter().next())
        .filter(|value| value.is_finite())
        .ok_or_else(|| "天气响应缺少最高气温".to_string())?;
    let min = daily
        .temperature_2m_min
        .and_then(|values| values.into_iter().next())
        .filter(|value| value.is_finite())
        .ok_or_else(|| "天气响应缺少最低气温".to_string())?;

    Ok(WeatherSnapshot {
        temperature_c: temperature,
        temp_min_c: min,
        temp_max_c: max,
        weather_code: code,
        description: describe_weather_code(code).to_string(),
        updated_at: now_iso(),
        from_cache: false,
    })
}

fn weather_endpoint(config: &WeatherConfig) -> String {
    if config.provider == WeatherProvider::Custom {
        if let Some(url) = config.custom_api_url.as_deref().map(str::trim) {
            if !url.is_empty() {
                return url.to_string();
            }
        }
    }
    OPEN_METEO_URL.to_string()
}

pub async fn fetch_weather(config: &WeatherConfig) -> Result<WeatherSnapshot, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .user_agent(format!("DeskTick/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;

    let latitude = config.latitude.to_string();
    let longitude = config.longitude.to_string();
    let response = client
        .get(weather_endpoint(config))
        .query(&[
            ("latitude", latitude.as_str()),
            ("longitude", longitude.as_str()),
            ("current", "temperature_2m,weather_code"),
            ("daily", "temperature_2m_max,temperature_2m_min"),
            ("timezone", "auto"),
            ("forecast_days", "1"),
        ])
        .send()
        .await
        .map_err(|error| format!("网络请求失败：{error}"))?;

    if !response.status().is_success() {
        return Err(format!("天气接口返回 HTTP {}", response.status().as_u16()));
    }
    let body = response
        .text()
        .await
        .map_err(|error| format!("读取天气响应失败：{error}"))?;
    build_snapshot(&body)
}

pub fn cache_file(dir: &Path) -> std::path::PathBuf {
    dir.join(CACHE_FILE)
}

pub fn load_cache(dir: &Path) -> Option<WeatherSnapshot> {
    let text = fs::read_to_string(cache_file(dir)).ok()?;
    let mut snapshot: WeatherSnapshot = serde_json::from_str(&text).ok()?;
    snapshot.from_cache = true;
    Some(snapshot)
}

pub fn save_cache(dir: &Path, snapshot: &WeatherSnapshot) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("创建缓存目录失败：{error}"))?;
    let mut stored = snapshot.clone();
    stored.from_cache = false;
    let json = serde_json::to_string_pretty(&stored)
        .map_err(|error| format!("序列化天气缓存失败：{error}"))?;
    fs::write(cache_file(dir), json).map_err(|error| format!("写入天气缓存失败：{error}"))
}

/// 拉取天气；force=false 时按 refreshMinutes 判断是否到期。
/// 请求失败时回退本地缓存（fromCache=true），无缓存才返回错误。
pub async fn refresh(
    app: &AppHandle,
    runtime: &Arc<Runtime>,
    force: bool,
) -> Result<Option<WeatherSnapshot>, String> {
    let config = runtime.config_snapshot().weather;

    if !force {
        let last_attempt = *runtime
            .last_weather_attempt
            .lock()
            .expect("weather attempt lock poisoned");
        let due = last_attempt
            .map(|instant| {
                instant.elapsed().as_secs()
                    >= (config.refresh_minutes.max(1) as u64) * 60
            })
            .unwrap_or(true);
        if !due {
            return Ok(runtime
                .weather_cache
                .lock()
                .expect("weather cache lock poisoned")
                .clone());
        }
    }

    *runtime
        .last_weather_attempt
        .lock()
        .expect("weather attempt lock poisoned") = Some(std::time::Instant::now());

    match fetch_weather(&config).await {
        Ok(snapshot) => {
            *runtime
                .weather_cache
                .lock()
                .expect("weather cache lock poisoned") = Some(snapshot.clone());
            if let Err(error) = save_cache(&runtime.config_dir, &snapshot) {
                log::warn!("{error}");
            }
            let _ = app.emit("weather://updated", &snapshot);
            Ok(Some(snapshot))
        }
        Err(error) => {
            log::warn!("天气同步失败：{error}");
            let cached = load_cache(&runtime.config_dir).or_else(|| {
                runtime
                    .weather_cache
                    .lock()
                    .expect("weather cache lock poisoned")
                    .clone()
                    .map(|mut snapshot| {
                        snapshot.from_cache = true;
                        snapshot
                    })
            });
            if let Some(snapshot) = cached {
                *runtime
                    .weather_cache
                    .lock()
                    .expect("weather cache lock poisoned") = Some(snapshot.clone());
                let _ = app.emit("weather://updated", &snapshot);
                Ok(Some(snapshot))
            } else {
                Err(format!("天气同步失败：{error}（无可用缓存）"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_meteo_payload() {
        let body = r#"{
            "current": { "temperature_2m": 12.4, "weather_code": 1 },
            "daily": { "temperature_2m_max": [15.0], "temperature_2m_min": [8.0] }
        }"#;
        let snapshot = build_snapshot(body).unwrap();
        assert_eq!(snapshot.temperature_c, 12.4);
        assert_eq!(snapshot.temp_min_c, 8.0);
        assert_eq!(snapshot.temp_max_c, 15.0);
        assert_eq!(snapshot.weather_code, 1);
        assert_eq!(snapshot.description, "晴间多云");
        assert!(!snapshot.from_cache);
    }

    #[test]
    fn rejects_incomplete_payload() {
        assert!(build_snapshot("{}").is_err());
        assert!(build_snapshot(r#"{"current":{"temperature_2m":1.0},"daily":{}}"#).is_err());
    }

    #[test]
    fn weather_code_descriptions() {
        assert_eq!(describe_weather_code(0), "晴");
        assert_eq!(describe_weather_code(95), "雷阵雨");
        assert_eq!(describe_weather_code(999), "未知天气");
    }

    #[test]
    fn parses_geocoding_results() {
        let body = r#"{
            "results": [
                {
                    "name": "威海",
                    "latitude": 37.50914,
                    "longitude": 122.11356,
                    "admin1": "山东",
                    "country": "中国",
                    "timezone": "Asia/Shanghai"
                },
                {
                    "name": "坏数据",
                    "latitude": 999.0,
                    "longitude": 122.0
                }
            ]
        }"#;
        let results = build_geocode_results(body).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "威海");
        assert_eq!(results[0].admin1.as_deref(), Some("山东"));
        assert!((results[0].latitude - 37.50914).abs() < 0.00001);
    }

    #[test]
    fn rejects_empty_geocoding_results() {
        assert!(build_geocode_results(r#"{"results":[]}"#).is_err());
        assert!(build_geocode_results("{}").is_err());
    }

    #[test]
    fn cache_roundtrip_marks_from_cache() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("weather-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let snapshot = WeatherSnapshot {
            temperature_c: 1.0,
            temp_min_c: 0.0,
            temp_max_c: 2.0,
            weather_code: 3,
            description: "阴".into(),
            updated_at: "2026-12-16T00:00:00Z".into(),
            from_cache: false,
        };
        save_cache(&dir, &snapshot).unwrap();
        let cached = load_cache(&dir).unwrap();
        assert!(cached.from_cache);
        assert_eq!(cached.description, "阴");
        let _ = fs::remove_dir_all(&dir);
    }
}
