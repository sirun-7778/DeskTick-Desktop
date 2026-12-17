use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::{NaiveDateTime, Timelike};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::config::WeatherConfig;
use crate::state::{now_iso, Runtime};

pub const CACHE_FILE: &str = "cache_weather.json";
const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const AIR_QUALITY_URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";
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
    /// US AQI from Open-Meteo Air Quality. Optional because it is best-effort.
    #[serde(default)]
    pub air_quality: Option<i64>,
    /// Five hourly temperatures: -2h, -1h, now, +1h, +2h in the city's timezone.
    #[serde(default)]
    pub hourly_temperature: Vec<f64>,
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

fn weather_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .user_agent(format!("DeskTick/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))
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
    let client = weather_client()?;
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
    hourly: Option<OpenMeteoHourly>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    #[serde(default)]
    time: Option<String>,
    temperature_2m: Option<f64>,
    weather_code: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoDaily {
    temperature_2m_max: Option<Vec<f64>>,
    temperature_2m_min: Option<Vec<f64>>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoHourly {
    time: Option<Vec<String>>,
    temperature_2m: Option<Vec<Option<f64>>>,
}

fn parse_local_datetime(value: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S"))
        .ok()
}

fn hourly_temperature_window(response: &OpenMeteoResponse, fallback: f64) -> Vec<f64> {
    let Some(current_time) = response
        .current
        .as_ref()
        .and_then(|current| current.time.as_deref())
        .and_then(parse_local_datetime)
    else {
        return vec![fallback; 5];
    };
    let Some(hourly) = response.hourly.as_ref() else {
        return vec![fallback; 5];
    };
    let (Some(times), Some(temperatures)) = (hourly.time.as_ref(), hourly.temperature_2m.as_ref()) else {
        return vec![fallback; 5];
    };
    if times.is_empty() || times.len() != temperatures.len() {
        return vec![fallback; 5];
    }
    let target = current_time.with_minute(0).and_then(|value| value.with_second(0)).unwrap_or(current_time);
    let mut best_index: Option<usize> = None;
    let mut best_delta: i64 = i64::MAX;
    for (index, time) in times.iter().enumerate() {
        let Some(parsed) = parse_local_datetime(time) else {
            continue;
        };
        let delta = (parsed - target).num_minutes().abs();
        if delta < best_delta {
            best_delta = delta;
            best_index = Some(index);
        }
    }
    let Some(center) = best_index else {
        return vec![fallback; 5];
    };
    let mut values = Vec::with_capacity(5);
    for offset in -2i64..=2 {
        let index = center as i64 + offset;
        let Some(value) = (index >= 0)
            .then(|| temperatures.get(index as usize).copied().flatten())
            .flatten()
            .filter(|value| value.is_finite())
        else {
            return vec![fallback; 5];
        };
        values.push(value);
    }
    values
}

fn build_snapshot(body: &str) -> Result<WeatherSnapshot, String> {
    let response: OpenMeteoResponse =
        serde_json::from_str(body).map_err(|error| format!("天气响应解析失败：{error}"))?;
    let current = response.current.as_ref().ok_or_else(|| "天气响应缺少 current 字段".to_string())?;
    let daily = response.daily.as_ref().ok_or_else(|| "天气响应缺少 daily 字段".to_string())?;
    let temperature = current
        .temperature_2m
        .filter(|value| value.is_finite())
        .ok_or_else(|| "天气响应缺少当前气温".to_string())?;
    let code = current
        .weather_code
        .ok_or_else(|| "天气响应缺少天气代码".to_string())?;
    let max = daily
        .temperature_2m_max
        .as_ref()
        .and_then(|values| values.first())
        .copied()
        .filter(|value| value.is_finite())
        .ok_or_else(|| "天气响应缺少最高气温".to_string())?;
    let min = daily
        .temperature_2m_min
        .as_ref()
        .and_then(|values| values.first())
        .copied()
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
        air_quality: None,
        hourly_temperature: hourly_temperature_window(&response, temperature),
    })
}

#[derive(Debug, Deserialize)]
struct AirQualityResponse {
    current: Option<AirQualityCurrent>,
}

#[derive(Debug, Deserialize)]
struct AirQualityCurrent {
    us_aqi: Option<f64>,
}

fn parse_air_quality(body: &str) -> Option<i64> {
    let response: AirQualityResponse = serde_json::from_str(body).ok()?;
    let value = response.current?.us_aqi?;
    value.is_finite().then(|| value.round().clamp(0.0, 500.0) as i64)
}

async fn fetch_air_quality(client: &Client, config: &WeatherConfig) -> Option<i64> {
    let latitude = config.latitude.to_string();
    let longitude = config.longitude.to_string();
    let response = client
        .get(AIR_QUALITY_URL)
        .query(&[
            ("latitude", latitude.as_str()),
            ("longitude", longitude.as_str()),
            ("current", "us_aqi"),
            ("timezone", "auto"),
        ])
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body = response.text().await.ok()?;
    parse_air_quality(&body)
}

pub async fn fetch_weather(config: &WeatherConfig) -> Result<WeatherSnapshot, String> {
    let client = weather_client()?;
    let latitude = config.latitude.to_string();
    let longitude = config.longitude.to_string();
    let response = client
        .get(FORECAST_URL)
        .query(&[
            ("latitude", latitude.as_str()),
            ("longitude", longitude.as_str()),
            ("current", "temperature_2m,weather_code"),
            ("hourly", "temperature_2m"),
            ("daily", "temperature_2m_max,temperature_2m_min"),
            ("timezone", "auto"),
            ("past_days", "1"),
            ("forecast_days", "2"),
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
    let mut snapshot = build_snapshot(&body)?;
    snapshot.air_quality = fetch_air_quality(&client, config).await;
    Ok(snapshot)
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
    fn parses_open_meteo_payload_with_hourly_window() {
        let body = r#"{
            "current": { "time": "2026-12-16T12:15", "temperature_2m": 12.4, "weather_code": 1 },
            "daily": { "temperature_2m_max": [15.0], "temperature_2m_min": [8.0] },
            "hourly": {
                "time": ["2026-12-16T10:00","2026-12-16T11:00","2026-12-16T12:00","2026-12-16T13:00","2026-12-16T14:00"],
                "temperature_2m": [10.0, 11.0, 12.0, 13.0, 14.0]
            }
        }"#;
        let snapshot = build_snapshot(body).unwrap();
        assert_eq!(snapshot.temperature_c, 12.4);
        assert_eq!(snapshot.temp_min_c, 8.0);
        assert_eq!(snapshot.temp_max_c, 15.0);
        assert_eq!(snapshot.weather_code, 1);
        assert_eq!(snapshot.description, "晴间多云");
        assert_eq!(snapshot.hourly_temperature, vec![10.0, 11.0, 12.0, 13.0, 14.0]);
        assert!(!snapshot.from_cache);
    }

    #[test]
    fn hourly_window_falls_back_when_incomplete() {
        let response: OpenMeteoResponse = serde_json::from_str(
            r#"{"current":{"time":"2026-12-16T12:15","temperature_2m":12.0,"weather_code":1},"hourly":{"time":["2026-12-16T12:00"],"temperature_2m":[12.0]}}"#,
        )
        .unwrap();
        assert_eq!(hourly_temperature_window(&response, 12.0), vec![12.0; 5]);
    }

    #[test]
    fn rejects_incomplete_payload() {
        assert!(build_snapshot("{}").is_err());
        assert!(build_snapshot(r#"{"current":{"temperature_2m":1.0},"daily":{}}"#).is_err());
    }

    #[test]
    fn parses_air_quality() {
        assert_eq!(parse_air_quality(r#"{"current":{"us_aqi":38.4}}"#), Some(38));
        assert_eq!(parse_air_quality(r#"{"current":{}}"#), None);
        assert_eq!(parse_air_quality("not json"), None);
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
                { "name": "威海", "latitude": 37.50914, "longitude": 122.11356, "admin1": "山东", "country": "中国", "timezone": "Asia/Shanghai" },
                { "name": "坏数据", "latitude": 999.0, "longitude": 122.0 }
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
            air_quality: Some(42),
            hourly_temperature: vec![0.0, 1.0, 2.0, 1.0, 0.0],
        };
        save_cache(&dir, &snapshot).unwrap();
        let cached = load_cache(&dir).unwrap();
        assert!(cached.from_cache);
        assert_eq!(cached.description, "阴");
        assert_eq!(cached.hourly_temperature.len(), 5);
        let _ = fs::remove_dir_all(&dir);
    }
}
