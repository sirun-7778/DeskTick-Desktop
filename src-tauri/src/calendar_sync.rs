use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use chrono::{
    DateTime, Datelike, Duration as ChronoDuration, FixedOffset, Local, NaiveDate, NaiveDateTime,
    SecondsFormat, TimeZone, Utc, Weekday,
};
use chrono_tz::Tz;
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::config::{AppConfig, CalendarSource, CalendarSourceType, SourceKey};
use crate::state::{now_iso, Runtime};

pub const CACHE_FILE: &str = "cache_schedule.json";
const FETCH_TIMEOUT_SECS: u64 = 15;
const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
const MAX_LOOKAHEAD_ITERATIONS: i64 = 200_000;
const LOOKAHEAD_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleStatus {
    Upcoming,
    Ongoing,
    Done,
}

impl Default for ScheduleStatus {
    fn default() -> Self {
        Self::Upcoming
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleItem {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_or_link: Option<String>,
    pub start_time: String,
    pub end_time: String,
    pub source_name: String,
    /// 企微 / 飞书 / 钉钉 / 个人课表——用于前端来源色标和筛选。
    #[serde(default)]
    pub source_key: SourceKey,
    pub is_all_day: bool,
    #[serde(default)]
    pub status: ScheduleStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncError {
    pub source_id: String,
    pub source_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSyncResult {
    pub items: Vec<ScheduleItem>,
    pub errors: Vec<SyncError>,
    pub from_cache: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CachedSource {
    #[serde(default)]
    pub items: Vec<ScheduleItem>,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScheduleCache {
    #[serde(default)]
    pub sources: HashMap<String, CachedSource>,
}

pub fn cache_file(dir: &Path) -> PathBuf {
    dir.join(CACHE_FILE)
}

pub fn load_cache(dir: &Path) -> ScheduleCache {
    let path = cache_file(dir);
    match fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<ScheduleCache>(&text).ok())
    {
        Some(cache) => cache,
        None => ScheduleCache::default(),
    }
}

pub fn save_cache(dir: &Path, cache: &ScheduleCache) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("创建缓存目录失败：{error}"))?;
    let json = serde_json::to_string_pretty(cache)
        .map_err(|error| format!("序列化日程缓存失败：{error}"))?;
    fs::write(cache_file(dir), json).map_err(|error| format!("写入日程缓存失败：{error}"))
}

fn start_timestamp(item: &ScheduleItem) -> i64 {
    DateTime::parse_from_rfc3339(&item.start_time)
        .map(|instant| instant.timestamp())
        .unwrap_or(0)
}

fn apply_live_status(item: &mut ScheduleItem, now: DateTime<Local>) {
    let (Ok(start), Ok(end)) = (
        DateTime::parse_from_rfc3339(&item.start_time),
        DateTime::parse_from_rfc3339(&item.end_time),
    ) else {
        return;
    };
    let now_ts = now.timestamp();
    item.status = if now_ts < start.timestamp() {
        ScheduleStatus::Upcoming
    } else if now_ts < end.timestamp() {
        ScheduleStatus::Ongoing
    } else {
        ScheduleStatus::Done
    };
}

pub fn cached_result(
    config: &AppConfig,
    cache: &ScheduleCache,
    now: DateTime<Local>,
) -> CalendarSyncResult {
    let mut items = Vec::new();
    let mut errors = Vec::new();
    let mut updated_at = String::new();

    for source in config.calendars.iter().filter(|source| source.enabled) {
        if let Some(cached) = cache.sources.get(&source.id) {
            items.extend(cached.items.iter().cloned().map(|mut item| {
                item.source_key = source.source_key;
                item
            }));
            if let Some(message) = &cached.error {
                errors.push(SyncError {
                    source_id: source.id.clone(),
                    source_name: source.name.clone(),
                    message: message.clone(),
                });
            }
            if cached.updated_at > updated_at {
                updated_at = cached.updated_at.clone();
            }
        }
    }

    items.sort_by(|a, b| {
        start_timestamp(a)
            .cmp(&start_timestamp(b))
            .then_with(|| a.title.cmp(&b.title))
    });
    for item in &mut items {
        apply_live_status(item, now);
    }
    if updated_at.is_empty() {
        updated_at = now_iso();
    }
    let from_cache = !errors.is_empty();
    CalendarSyncResult {
        items,
        errors,
        from_cache,
        updated_at,
    }
}

/// The all-schedules panorama shows today plus the next 30 days.
fn schedule_range(now: DateTime<Local>) -> (DateTime<Local>, DateTime<Local>) {
    let date = now.date_naive();
    let start_naive = date.and_hms_opt(0, 0, 0).expect("midnight is valid");
    let start = Local.from_local_datetime(&start_naive).earliest().unwrap_or(now);
    let next_date = date + ChronoDuration::days(LOOKAHEAD_DAYS);
    let end_naive = next_date.and_hms_opt(0, 0, 0).expect("midnight is valid");
    let end = Local
        .from_local_datetime(&end_naive)
        .earliest()
        .unwrap_or(start + ChronoDuration::days(1));
    (start, end)
}

async fn fetch_bytes(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let url = normalize_http_url(url);
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("网络请求失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("读取响应失败：{error}"))?;
    if bytes.len() > MAX_BODY_BYTES {
        return Err("响应内容过大（超过 5MB）".into());
    }
    Ok(bytes.to_vec())
}

fn normalize_http_url(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

fn caldav_status_error(status: u16) -> String {
    match status {
        401 | 403 => format!("账号、专用密码或权限不正确（HTTP {status}）"),
        404 => format!("CalDAV 地址不正确或服务不支持（HTTP 404）"),
        502 | 503 | 504 => format!("日历服务暂时不可用（HTTP {status}）"),
        _ => format!("CalDAV 返回 HTTP {status}"),
    }
}

fn element_inner(xml: &str, local_name: &str) -> Option<String> {
    let pattern = format!(
        r"(?is)<(?:[A-Za-z_][\w.-]*:)?{}\b[^>]*>(.*?)</(?:[A-Za-z_][\w.-]*:)?{}>",
        regex::escape(local_name),
        regex::escape(local_name)
    );
    Regex::new(&pattern)
        .ok()?
        .captures(xml)
        .and_then(|captures| captures.get(1))
        .map(|matched| matched.as_str().to_string())
}

fn first_href(xml: &str) -> Option<String> {
    let pattern = r"(?is)<(?:[A-Za-z_][\w.-]*:)?href\b[^>]*>(.*?)</(?:[A-Za-z_][\w.-]*:)?href>";
    Regex::new(pattern).ok()?
        .captures(xml)
        .and_then(|captures| captures.get(1))
        .map(|matched| xml_unescape(matched.as_str().trim()))
}

fn resolve_url(base: &str, href: &str) -> Result<String, String> {
    let base_url = reqwest::Url::parse(base)
        .map_err(|error| format!("日历地址无效：{error}"))?;
    base_url
        .join(href)
        .map(|url| url.to_string())
        .map_err(|error| format!("日历地址无效：{error}"))
}

async fn caldav_propfind(
    client: &Client,
    url: &str,
    username: Option<&str>,
    password: Option<&str>,
    depth: &str,
    body: &str,
) -> Result<String, String> {
    let method = reqwest::Method::from_bytes(b"PROPFIND")
        .map_err(|error| format!("创建 CalDAV 请求失败：{error}"))?;
    let mut request = client
        .request(method, url)
        .header("Depth", depth)
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(body.to_string());
    if let Some(username) = username.filter(|value| !value.trim().is_empty()) {
        request = request.basic_auth(username, Some(password.unwrap_or_default()));
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("连接日历服务失败：{error}"))?;
    if !response.status().is_success() {
        return Err(caldav_status_error(response.status().as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("读取 CalDAV 响应失败：{error}"))?;
    if bytes.len() > MAX_BODY_BYTES {
        return Err("CalDAV 响应过大（超过 5MB）".into());
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

fn parse_calendar_hrefs(xml: &str, home_url: &str) -> Vec<String> {
    let response_re = Regex::new(
        r"(?is)<(?:[A-Za-z_][\w.-]*:)?response\b[^>]*>(.*?)</(?:[A-Za-z_][\w.-]*:)?response>",
    )
    .expect("response regex is valid");
    let href_re = Regex::new(
        r"(?is)<(?:[A-Za-z_][\w.-]*:)?href\b[^>]*>(.*?)</(?:[A-Za-z_][\w.-]*:)?href>",
    )
    .expect("href regex is valid");
    let resource_type_re = Regex::new(
        r"(?is)<(?:[A-Za-z_][\w.-]*:)?resourcetype\b[^>]*>(.*?)</(?:[A-Za-z_][\w.-]*:)?resourcetype>",
    )
    .expect("resourcetype regex is valid");
    let calendar_re = Regex::new(
        r"(?i)<(?:[A-Za-z_][\w.-]*:)?calendar\b",
    )
    .expect("calendar regex is valid");
    let component_set_re = Regex::new(
        r"(?is)<(?:[A-Za-z_][\w.-]*:)?supported-calendar-component-set\b[^>]*>(.*?)</(?:[A-Za-z_][\w.-]*:)?supported-calendar-component-set>",
    )
    .expect("component set regex is valid");
    let vevent_re = Regex::new(r#"(?i)\bname\s*=\s*["']VEVENT["']"#)
        .expect("VEVENT regex is valid");
    let base = reqwest::Url::parse(home_url).ok();
    let mut calendars = Vec::new();
    let mut seen = HashSet::new();

    for response in response_re.captures_iter(xml) {
        let block = response.get(1).map(|matched| matched.as_str()).unwrap_or("");
        let Some(href) = href_re
            .captures(block)
            .and_then(|captures| captures.get(1))
            .map(|matched| xml_unescape(matched.as_str().trim()))
        else {
            continue;
        };
        let Some(resource_type) = resource_type_re
            .captures(block)
            .and_then(|captures| captures.get(1))
        else {
            continue;
        };
        if !calendar_re.is_match(resource_type.as_str()) {
            continue;
        }
        if let Some(components) = component_set_re
            .captures(block)
            .and_then(|captures| captures.get(1))
        {
            if !vevent_re.is_match(components.as_str()) {
                continue;
            }
        }
        let Some(base) = base.as_ref() else {
            continue;
        };
        if let Ok(url) = base.join(&href) {
            let value = url.to_string();
            if seen.insert(value.clone()) {
                calendars.push(value);
            }
        }
    }
    calendars
}

/// 用户只需要填写服务商页面上的“服务器地址 + 用户名 + 专用密码”。
/// 这里用 CalDAV 标准的 PROPFIND 链路自动找到账号下支持 VEVENT 的日历集合。
async fn discover_caldav_calendars(
    client: &Client,
    source: &CalendarSource,
) -> Result<Vec<String>, String> {
    let base_url = normalize_http_url(&source.url);
    let username = source.username.as_deref();
    let password = source.password.as_deref();

    let principal_response = caldav_propfind(
        client,
        &base_url,
        username,
        password,
        "0",
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#
        ),
    )
    .await?;
    let principal_block = element_inner(&principal_response, "current-user-principal")
        .ok_or_else(|| "该地址没有返回 CalDAV 账户入口".to_string())?;
    let principal_href = first_href(&principal_block)
        .ok_or_else(|| "该地址没有返回 CalDAV 账户入口".to_string())?;
    let principal_url = resolve_url(&base_url, &principal_href)?;

    let home_response = caldav_propfind(
        client,
        &principal_url,
        username,
        password,
        "0",
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
            r#"<d:prop><c:calendar-home-set/></d:prop></d:propfind>"#
        ),
    )
    .await?;
    let home_block = element_inner(&home_response, "calendar-home-set")
        .ok_or_else(|| "账号里没有找到日历目录".to_string())?;
    let home_href = first_href(&home_block)
        .ok_or_else(|| "账号里没有找到日历目录".to_string())?;
    let home_url = resolve_url(&principal_url, &home_href)?;

    let list_response = caldav_propfind(
        client,
        &home_url,
        username,
        password,
        "1",
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
            r#"<d:prop><d:resourcetype/><d:displayname/>"#,
            r#"<c:supported-calendar-component-set/></d:prop></d:propfind>"#
        ),
    )
    .await?;
    let calendars = parse_calendar_hrefs(&list_response, &home_url);
    if calendars.is_empty() {
        return Err("账号下没有找到可读取的日历（请确认已开启日历/CalDAV 同步）".into());
    }
    Ok(calendars)
}

async fn fetch_caldav_source(
    client: &Client,
    source: &CalendarSource,
    day_start: DateTime<Local>,
    day_end: DateTime<Local>,
) -> Result<String, String> {
    let source_url = normalize_http_url(&source.url);
    let username = source.username.as_deref();

    let discovery_error = match discover_caldav_calendars(client, source).await {
        Ok(calendars) => {
            let mut chunks = Vec::new();
            let mut errors = Vec::new();
            for calendar_url in calendars {
                let mut single = source.clone();
                single.url = calendar_url;
                match fetch_caldav(client, &single, day_start, day_end).await {
                    Ok(text) => {
                        if !text.trim().is_empty() {
                            chunks.push(text);
                        }
                    }
                    Err(error) => errors.push(error),
                }
            }
            if chunks.is_empty() && !errors.is_empty() {
                return Err(format!("已找到日历，但读取失败：{}", errors.join("；")));
            }
            return Ok(chunks.join("\n"));
        }
        Err(error) => error,
    };

    // 兼容用户直接粘贴完整 CalDAV 日历地址的旧方式。
    let mut direct_source = source.clone();
    direct_source.url = source_url.clone();
    if let Ok(text) = fetch_caldav(client, &direct_source, day_start, day_end).await {
        return Ok(text);
    }

    // 钉钉的 CalDAV 根地址不接受直接 REPORT，备用其公开的主日历路径格式。
    if let Some(username) = username.filter(|value| !value.trim().is_empty()) {
        let is_dingtalk = reqwest::Url::parse(&source_url)
            .ok()
            .and_then(|url| url.host_str().map(|host| host.ends_with("dingtalk.com")))
            .unwrap_or(false);
        if is_dingtalk {
            let mut primary = source.clone();
            primary.url = format!(
                "https://calendar.dingtalk.com/dav/{}/primary/",
                username.trim()
            );
            if let Ok(text) = fetch_caldav(client, &primary, day_start, day_end).await {
                return Ok(text);
            }
        }
    }

    Err(format!("无法连接日历：{discovery_error}"))
}

async fn fetch_caldav(
    client: &Client,
    source: &CalendarSource,
    day_start: DateTime<Local>,
    day_end: DateTime<Local>,
) -> Result<String, String> {
    let start = day_start
        .with_timezone(&Utc)
        .format("%Y%m%dT%H%M%SZ")
        .to_string();
    let end = day_end
        .with_timezone(&Utc)
        .format("%Y%m%dT%H%M%SZ")
        .to_string();
    let body = format!(
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
            r#"<d:prop><d:getetag/><c:calendar-data/></d:prop>"#,
            r#"<c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT">"#,
            r#"<c:time-range start="{}" end="{}"/>"#,
            r#"</c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#
        ),
        start, end
    );

    let calendar_url = normalize_http_url(&source.url);
    let mut request = client
        .post(&calendar_url)
        .header("Depth", "1")
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(body);
    if let Some(username) = source
        .username
        .as_deref()
        .filter(|username| !username.trim().is_empty())
    {
        let password = source.password.clone().unwrap_or_default();
        request = request.basic_auth(username, Some(password));
    }

    let response = request
        .send()
        .await
        .map_err(|error| format!("CalDAV 请求失败：{error}"))?;
    if !response.status().is_success() {
        return Err(caldav_status_error(response.status().as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("读取 CalDAV 响应失败：{error}"))?;
    if bytes.len() > MAX_BODY_BYTES {
        return Err("CalDAV 响应过大（超过 5MB）".into());
    }
    let text = String::from_utf8_lossy(&bytes).to_string();
    let chunks = extract_calendar_data(&text);
    if chunks.is_empty() {
        if text.to_ascii_uppercase().contains("BEGIN:VCALENDAR") {
            Ok(text)
        } else {
            Ok(String::new())
        }
    } else {
        Ok(chunks.join("\n"))
    }
}

async fn fetch_source(
    client: &Client,
    source: &CalendarSource,
    day_start: DateTime<Local>,
    day_end: DateTime<Local>,
    now: DateTime<Local>,
) -> Result<Vec<ScheduleItem>, String> {
    let mut items = match source.kind {
        CalendarSourceType::Ics => {
            let bytes = fetch_bytes(client, &source.url).await?;
            let text = String::from_utf8_lossy(&bytes);
            parse_ics_between(&text, &source.id, &source.name, day_start, day_end, now)
        }
        CalendarSourceType::Caldav => {
            let text = fetch_caldav_source(client, source, day_start, day_end).await?;
            parse_ics_between(&text, &source.id, &source.name, day_start, day_end, now)
        }
        CalendarSourceType::Exchange => {
            crate::eas_sync::fetch_events(client, source, day_start, day_end, now).await
        }
    }?;
    for item in &mut items {
        item.source_key = source.source_key;
    }
    Ok(items)
}

async fn sync_sources(
    app: &AppHandle,
    runtime: &Arc<Runtime>,
    force: bool,
) -> Result<CalendarSyncResult, String> {
    let _guard = runtime.sync_lock.lock().await;
    let config = runtime.config_snapshot();
    let now = Local::now();
    let (day_start, day_end) = schedule_range(now);
    let client = Client::builder()
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .user_agent(format!("DeskTick/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;

    let mut cache = runtime
        .schedule_cache
        .lock()
        .expect("schedule cache lock poisoned")
        .clone();
    // 移除已经从配置删除或改名的源缓存
    cache
        .sources
        .retain(|id, _| config.calendars.iter().any(|source| &source.id == id));

    let mut attempts = runtime
        .last_calendar_attempts
        .lock()
        .expect("calendar attempts lock poisoned")
        .clone();
    let mut attempted = false;

    for source in config.calendars.iter().filter(|source| source.enabled) {
        let due = force
            || attempts
                .get(&source.id)
                .map(|instant| {
                    instant.elapsed().as_secs()
                        >= (source.sync_interval_minutes.max(1) as u64) * 60
                })
                .unwrap_or(true);
        if !due {
            continue;
        }
        attempted = true;
        attempts.insert(source.id.clone(), Instant::now());

        match fetch_source(&client, source, day_start, day_end, now).await {
            Ok(items) => {
                cache.sources.insert(
                    source.id.clone(),
                    CachedSource {
                        items,
                        updated_at: now_iso(),
                        error: None,
                    },
                );
            }
            Err(message) => {
                log::warn!("日历源「{}」同步失败：{message}", source.name);
                let entry = cache
                    .sources
                    .entry(source.id.clone())
                    .or_insert_with(|| CachedSource {
                        items: Vec::new(),
                        updated_at: now_iso(),
                        error: None,
                    });
                entry.error = Some(message);
            }
        }
    }

    *runtime
        .last_calendar_attempts
        .lock()
        .expect("calendar attempts lock poisoned") = attempts;

    if attempted {
        *runtime
            .schedule_cache
            .lock()
            .expect("schedule cache lock poisoned") = cache.clone();
        if let Err(error) = save_cache(&runtime.config_dir, &cache) {
            log::warn!("{error}");
        }
    }

    let result = cached_result(&config, &cache, now);
    if attempted {
        let _ = app.emit("schedule://updated", &result);
    }
    Ok(result)
}

/// 手动同步：强制刷新所有启用的日历源。
pub async fn sync_all(
    app: &AppHandle,
    runtime: &Arc<Runtime>,
) -> Result<CalendarSyncResult, String> {
    sync_sources(app, runtime, true).await
}

/// 后台周期同步：只刷新到期的日历源。
pub async fn sync_due(
    app: &AppHandle,
    runtime: &Arc<Runtime>,
) -> Result<CalendarSyncResult, String> {
    sync_sources(app, runtime, false).await
}

// ---------------------------------------------------------------------------
// ICS / iCalendar 解析
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct RawProp {
    pub(crate) name: String,
    pub(crate) params: HashMap<String, String>,
    pub(crate) value: String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ParsedDate {
    pub(crate) dt: DateTime<FixedOffset>,
    pub(crate) is_date: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone)]
struct RRuleSpec {
    freq: Freq,
    interval: u32,
    count: Option<u32>,
    until: Option<DateTime<FixedOffset>>,
    by_day: Vec<(Option<i32>, Weekday)>,
    by_month_day: Vec<u32>,
    by_month: Vec<u32>,
}

pub(crate) fn unfold_lines(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in input.lines() {
        let line = raw.trim_end_matches('\r');
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn split_head(head: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in head.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ';' if !in_quotes => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    parts.push(current);
    parts
}

pub(crate) fn parse_property(line: &str) -> Option<RawProp> {
    let mut in_quotes = false;
    let mut split_at = None;
    for (index, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                split_at = Some(index);
                break;
            }
            _ => {}
        }
    }
    let split_at = split_at?;
    let head = &line[..split_at];
    let value = line[split_at + 1..].to_string();
    let parts = split_head(head);
    let name = parts.first()?.trim().to_ascii_uppercase();
    let mut params = HashMap::new();
    for part in parts.iter().skip(1) {
        if let Some((key, raw)) = part.split_once('=') {
            params.insert(
                key.trim().to_ascii_uppercase(),
                raw.trim().trim_matches('"').to_string(),
            );
        }
    }
    Some(RawProp { name, params, value })
}

pub(crate) fn unescape_text(value: &str) -> String {
    let mut output = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') | Some('N') => output.push('\n'),
            Some(',') => output.push(','),
            Some(';') => output.push(';'),
            Some('\\') => output.push('\\'),
            Some(other) => output.push(other),
            None => output.push('\\'),
        }
    }
    output
}

pub(crate) fn parse_prop_date(prop: &RawProp) -> Option<ParsedDate> {
    let value = prop.value.trim();
    let is_date_value = prop
        .params
        .get("VALUE")
        .is_some_and(|value_type| value_type.eq_ignore_ascii_case("DATE"))
        || (value.len() == 8 && value.chars().all(|character| character.is_ascii_digit()));

    if is_date_value {
        let date = NaiveDate::parse_from_str(value, "%Y%m%d").ok()?;
        let naive = date.and_hms_opt(0, 0, 0)?;
        let local = Local.from_local_datetime(&naive).earliest()?;
        return Some(ParsedDate {
            dt: local.fixed_offset(),
            is_date: true,
        });
    }

    if let Some(stripped) = value.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(stripped, "%Y%m%dT%H%M%S").ok()?;
        let utc = Utc.from_utc_datetime(&naive);
        return Some(ParsedDate {
            dt: utc.fixed_offset(),
            is_date: false,
        });
    }

    let naive = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M"))
        .ok()?;

    if let Some(tzid) = prop.params.get("TZID") {
        if let Ok(zone) = tzid.trim_matches('"').parse::<Tz>() {
            if let Some(dt) = zone.from_local_datetime(&naive).earliest() {
                return Some(ParsedDate {
                    dt: dt.fixed_offset(),
                    is_date: false,
                });
            }
        }
    }

    let local = Local.from_local_datetime(&naive).earliest()?;
    Some(ParsedDate {
        dt: local.fixed_offset(),
        is_date: false,
    })
}

fn parse_duration(value: &str) -> Option<ChronoDuration> {
    let mut chars = value.trim().chars().peekable();
    let mut sign = 1i64;
    match chars.peek() {
        Some('+') => {
            chars.next();
        }
        Some('-') => {
            sign = -1;
            chars.next();
        }
        _ => {}
    }
    if chars.next()? != 'P' {
        return None;
    }
    let mut number = String::new();
    let mut in_time = false;
    let mut seconds = 0i64;
    for ch in chars {
        match ch {
            'T' => in_time = true,
            'W' => {
                seconds += number.parse::<i64>().ok()? * 7 * 86_400;
                number.clear();
            }
            'D' => {
                seconds += number.parse::<i64>().ok()? * 86_400;
                number.clear();
            }
            'H' if in_time => {
                seconds += number.parse::<i64>().ok()? * 3_600;
                number.clear();
            }
            'M' if in_time => {
                seconds += number.parse::<i64>().ok()? * 60;
                number.clear();
            }
            'S' if in_time => {
                seconds += number.parse::<i64>().ok()?;
                number.clear();
            }
            _ if ch.is_ascii_digit() => number.push(ch),
            _ => return None,
        }
    }
    if !number.is_empty() {
        return None;
    }
    Some(ChronoDuration::seconds(sign * seconds))
}

fn parse_by_day(value: &str) -> Vec<(Option<i32>, Weekday)> {
    let mut result = Vec::new();
    for part in value.split(',') {
        let normalized = part.trim().to_ascii_uppercase();
        if normalized.len() < 2 {
            continue;
        }
        let (ordinal_text, day_text) = normalized.split_at(normalized.len() - 2);
        let weekday = match day_text {
            "MO" => Weekday::Mon,
            "TU" => Weekday::Tue,
            "WE" => Weekday::Wed,
            "TH" => Weekday::Thu,
            "FR" => Weekday::Fri,
            "SA" => Weekday::Sat,
            "SU" => Weekday::Sun,
            _ => continue,
        };
        let ordinal = if ordinal_text.is_empty() {
            None
        } else {
            match ordinal_text.parse::<i32>() {
                Ok(value) => Some(value),
                Err(_) => continue,
            }
        };
        result.push((ordinal, weekday));
    }
    result
}

fn parse_u32_list(value: &str, min: u32, max: u32) -> Vec<u32> {
    value
        .split(',')
        .filter_map(|part| part.trim().parse::<u32>().ok())
        .filter(|value| *value >= min && *value <= max)
        .collect()
}

fn parse_rrule(value: &str) -> Option<RRuleSpec> {
    let mut freq = None;
    let mut interval = 1u32;
    let mut count = None;
    let mut until = None;
    let mut by_day = Vec::new();
    let mut by_month_day = Vec::new();
    let mut by_month = Vec::new();

    for part in value.split(';') {
        let Some((key, raw)) = part.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_uppercase();
        let raw = raw.trim();
        match key.as_str() {
            "FREQ" => {
                freq = match raw.to_ascii_uppercase().as_str() {
                    "DAILY" => Some(Freq::Daily),
                    "WEEKLY" => Some(Freq::Weekly),
                    "MONTHLY" => Some(Freq::Monthly),
                    "YEARLY" => Some(Freq::Yearly),
                    _ => None,
                };
            }
            "INTERVAL" => {
                interval = raw.parse::<u32>().unwrap_or(1).max(1);
            }
            "COUNT" => {
                count = raw.parse::<u32>().ok().filter(|value| *value > 0);
            }
            "UNTIL" => {
                let prop = RawProp {
                    name: "UNTIL".into(),
                    params: HashMap::new(),
                    value: raw.to_string(),
                };
                if let Some(parsed) = parse_prop_date(&prop) {
                    until = Some(if parsed.is_date {
                        parsed.dt + ChronoDuration::days(1) - ChronoDuration::seconds(1)
                    } else {
                        parsed.dt
                    });
                }
            }
            "BYDAY" => by_day = parse_by_day(raw),
            "BYMONTHDAY" => by_month_day = parse_u32_list(raw, 1, 31),
            "BYMONTH" => by_month = parse_u32_list(raw, 1, 12),
            _ => {}
        }
    }

    Some(RRuleSpec {
        freq: freq?,
        interval,
        count,
        until,
        by_day,
        by_month_day,
        by_month,
    })
}

fn at_time(start: DateTime<FixedOffset>, date: NaiveDate) -> Option<DateTime<FixedOffset>> {
    let naive = date.and_time(start.time());
    start.offset().from_local_datetime(&naive).single()
}

struct OccBuilder<'a> {
    out: Vec<DateTime<FixedOffset>>,
    spec: &'a RRuleSpec,
    window_end_ts: i64,
    generated: u32,
    done: bool,
}

impl<'a> OccBuilder<'a> {
    fn new(spec: &'a RRuleSpec, window_end_ts: i64) -> Self {
        Self {
            out: Vec::new(),
            spec,
            window_end_ts,
            generated: 0,
            done: false,
        }
    }

    fn add(&mut self, candidate: DateTime<FixedOffset>) {
        if self.done {
            return;
        }
        let timestamp = candidate.timestamp();
        if timestamp >= self.window_end_ts {
            self.done = true;
            return;
        }
        if let Some(until) = self.spec.until {
            if timestamp > until.timestamp() {
                self.done = true;
                return;
            }
        }
        self.out.push(candidate);
        self.generated += 1;
        if self.generated >= self.spec.count.unwrap_or(u32::MAX) {
            self.done = true;
        }
    }
}

fn expand_daily(
    start: DateTime<FixedOffset>,
    spec: &RRuleSpec,
    builder: &mut OccBuilder<'_>,
) {
    let interval = spec.interval.max(1) as i64;
    let mut index = 0i64;
    while !builder.done && index < MAX_LOOKAHEAD_ITERATIONS {
        let Some(candidate) =
            start.checked_add_signed(ChronoDuration::days(index * interval))
        else {
            break;
        };
        let date = candidate.date_naive();
        let by_day_ok = spec.by_day.is_empty()
            || spec
                .by_day
                .iter()
                .any(|(_, weekday)| *weekday == date.weekday());
        let by_month_ok =
            spec.by_month.is_empty() || spec.by_month.contains(&date.month());
        let by_month_day_ok = spec.by_month_day.is_empty()
            || spec.by_month_day.contains(&date.day());
        if by_day_ok && by_month_ok && by_month_day_ok {
            builder.add(candidate);
        }
        index += 1;
    }
}

fn expand_weekly(
    start: DateTime<FixedOffset>,
    spec: &RRuleSpec,
    builder: &mut OccBuilder<'_>,
) {
    let interval = spec.interval.max(1) as i64;
    let start_date = start.date_naive();
    let week_start = start_date
        - ChronoDuration::days(start_date.weekday().num_days_from_monday() as i64);
    let mut weekdays: Vec<Weekday> = if spec.by_day.is_empty() {
        vec![start_date.weekday()]
    } else {
        spec.by_day.iter().map(|(_, weekday)| *weekday).collect()
    };
    weekdays.sort_by_key(|weekday| weekday.num_days_from_monday());
    weekdays.dedup();

    let mut week = 0i64;
    while !builder.done && week < MAX_LOOKAHEAD_ITERATIONS / 7 {
        let base = week_start + ChronoDuration::days(week * 7 * interval);
        for weekday in &weekdays {
            let date = base + ChronoDuration::days(weekday.num_days_from_monday() as i64);
            if !spec.by_month.is_empty() && !spec.by_month.contains(&date.month()) {
                continue;
            }
            if let Some(candidate) = at_time(start, date) {
                builder.add(candidate);
            }
            if builder.done {
                break;
            }
        }
        week += 1;
    }
}

fn next_month_first(year: i32, month: u32) -> Option<NaiveDate> {
    if month == 12 {
        NaiveDate::from_ymd_opt(year.checked_add(1)?, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
}

fn by_day_in_month(
    first: NaiveDate,
    last: NaiveDate,
    by_day: &[(Option<i32>, Weekday)],
) -> Vec<NaiveDate> {
    let mut result = Vec::new();
    for (ordinal, weekday) in by_day {
        let mut all = Vec::new();
        let mut date = first;
        while date <= last {
            if date.weekday() == *weekday {
                all.push(date);
            }
            date += ChronoDuration::days(1);
        }
        match ordinal {
            None => result.extend(all),
            Some(number) if *number > 0 => {
                if let Some(date) = all.get((*number - 1) as usize) {
                    result.push(*date);
                }
            }
            Some(number) if *number < 0 => {
                let index = all.len() as i32 + *number;
                if index >= 0 {
                    if let Some(date) = all.get(index as usize) {
                        result.push(*date);
                    }
                }
            }
            _ => {}
        }
    }
    result
}

fn month_days(
    year: i32,
    month: u32,
    default_day: u32,
    spec: &RRuleSpec,
) -> Vec<NaiveDate> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let Some(next) = next_month_first(year, month) else {
        return Vec::new();
    };
    let last = next - ChronoDuration::days(1);
    let mut result = Vec::new();

    if !spec.by_month_day.is_empty() {
        for day in &spec.by_month_day {
            if let Some(date) = NaiveDate::from_ymd_opt(year, month, *day) {
                if date <= last {
                    result.push(date);
                }
            }
        }
        if !spec.by_day.is_empty() {
            result.retain(|date| {
                spec.by_day
                    .iter()
                    .any(|(_, weekday)| *weekday == date.weekday())
            });
        }
    } else if !spec.by_day.is_empty() {
        result = by_day_in_month(first, last, &spec.by_day);
    } else if let Some(date) = NaiveDate::from_ymd_opt(year, month, default_day) {
        result.push(date);
    }

    result.sort();
    result.dedup();
    result
}

fn expand_monthly(
    start: DateTime<FixedOffset>,
    spec: &RRuleSpec,
    builder: &mut OccBuilder<'_>,
) {
    let interval = spec.interval.max(1) as i64;
    let start_date = start.date_naive();
    let mut months = 0i64;
    while !builder.done && months < 50_000 {
        let total = start_date.year() as i64 * 12
            + (start_date.month() as i64 - 1)
            + months * interval;
        let year = total.div_euclid(12);
        let month = total.rem_euclid(12) as u32 + 1;
        if year < i32::MIN as i64 || year > i32::MAX as i64 {
            break;
        }
        let year = year as i32;
        if spec.by_month.is_empty() || spec.by_month.contains(&month) {
            for date in month_days(year, month, start_date.day(), spec) {
                if let Some(candidate) = at_time(start, date) {
                    builder.add(candidate);
                }
                if builder.done {
                    break;
                }
            }
        }
        months += 1;
    }
}

fn expand_yearly(
    start: DateTime<FixedOffset>,
    spec: &RRuleSpec,
    builder: &mut OccBuilder<'_>,
) {
    let interval = spec.interval.max(1) as i64;
    let start_date = start.date_naive();
    let mut year = start_date.year() as i64;
    let mut iterations = 0i64;
    let mut months: Vec<u32> = if spec.by_month.is_empty() {
        vec![start_date.month()]
    } else {
        spec.by_month.clone()
    };
    months.sort();
    months.dedup();

    while !builder.done && iterations < 5000 {
        if year < i32::MIN as i64 || year > i32::MAX as i64 {
            break;
        }
        for month in &months {
            for date in month_days(year as i32, *month, start_date.day(), spec) {
                if let Some(candidate) = at_time(start, date) {
                    builder.add(candidate);
                }
                if builder.done {
                    break;
                }
            }
            if builder.done {
                break;
            }
        }
        year += interval;
        iterations += 1;
    }
}

fn expand_occurrences(
    start: DateTime<FixedOffset>,
    spec: &RRuleSpec,
    window_end_ts: i64,
) -> Vec<DateTime<FixedOffset>> {
    let mut builder = OccBuilder::new(spec, window_end_ts);
    match spec.freq {
        Freq::Daily => expand_daily(start, spec, &mut builder),
        Freq::Weekly => expand_weekly(start, spec, &mut builder),
        Freq::Monthly => expand_monthly(start, spec, &mut builder),
        Freq::Yearly => expand_yearly(start, spec, &mut builder),
    }
    builder.out
}

fn event_items(
    props: &[RawProp],
    source_id: &str,
    source_name: &str,
    day_start: DateTime<Local>,
    day_end: DateTime<Local>,
    now: DateTime<Local>,
) -> Vec<ScheduleItem> {
    let find = |name: &str| {
        props
            .iter()
            .find(|prop| prop.name.eq_ignore_ascii_case(name))
    };

    let Some(start_prop) = find("DTSTART") else {
        return Vec::new();
    };
    let Some(start) = parse_prop_date(start_prop) else {
        return Vec::new();
    };

    let mut end = find("DTEND").and_then(parse_prop_date).map(|parsed| parsed.dt);
    if end.is_none() {
        let duration = find("DURATION")
            .and_then(|prop| parse_duration(&prop.value))
            .unwrap_or_else(|| {
                if start.is_date {
                    ChronoDuration::days(1)
                } else {
                    ChronoDuration::hours(1)
                }
            });
        end = Some(start.dt + duration);
    }
    let Some(end_dt) = end else {
        return Vec::new();
    };
    if end_dt <= start.dt {
        return Vec::new();
    }
    let duration = end_dt - start.dt;
    let is_all_day = start.is_date;

    let uid = find("UID")
        .map(|prop| prop.value.trim().to_string())
        .filter(|uid| !uid.is_empty())
        .unwrap_or_else(|| format!("event-{}", start.dt.timestamp()));
    let title = find("SUMMARY")
        .map(|prop| unescape_text(&prop.value))
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| "(无标题)".into());
    let location_or_link = find("LOCATION")
        .map(|prop| unescape_text(&prop.value))
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            find("URL")
                .map(|prop| prop.value.trim().to_string())
                .filter(|value| !value.is_empty())
        });

    let mut exdates = HashSet::new();
    for prop in props
        .iter()
        .filter(|prop| prop.name.eq_ignore_ascii_case("EXDATE"))
    {
        for part in prop.value.split(',') {
            let pseudo = RawProp {
                name: "EXDATE".into(),
                params: prop.params.clone(),
                value: part.trim().to_string(),
            };
            if let Some(parsed) = parse_prop_date(&pseudo) {
                exdates.insert(parsed.dt.timestamp());
            }
        }
    }

    let occurrence_starts = match find("RRULE").and_then(|prop| parse_rrule(&prop.value)) {
        Some(rule) => expand_occurrences(start.dt, &rule, day_end.timestamp()),
        None => vec![start.dt],
    };

    let day_start_ts = day_start.timestamp();
    let day_end_ts = day_end.timestamp();
    let now_ts = now.timestamp();
    let mut items = Vec::new();

    for occurrence in occurrence_starts {
        if exdates.contains(&occurrence.timestamp()) {
            continue;
        }
        let occurrence_end = occurrence + duration;
        let start_ts = occurrence.timestamp();
        let end_ts = occurrence_end.timestamp();
        if start_ts >= day_end_ts || end_ts <= day_start_ts {
            continue;
        }
        let status = if now_ts < start_ts {
            ScheduleStatus::Upcoming
        } else if now_ts < end_ts {
            ScheduleStatus::Ongoing
        } else {
            ScheduleStatus::Done
        };
        let start_local = occurrence.with_timezone(&Local);
        let end_local = occurrence_end.with_timezone(&Local);
        items.push(ScheduleItem {
            id: format!("{source_id}:{uid}:{start_ts}"),
            title: title.clone(),
            location_or_link: location_or_link.clone(),
            start_time: start_local.to_rfc3339_opts(SecondsFormat::Secs, false),
            end_time: end_local.to_rfc3339_opts(SecondsFormat::Secs, false),
            source_name: source_name.to_string(),
            source_key: SourceKey::Personal,
            is_all_day,
            status,
        });
    }

    items.sort_by_key(|item| start_timestamp(item));
    items
}

/// 解析 iCalendar 文本，返回与本地今日窗口有交集的日程。
pub fn parse_ics_between(
    ics: &str,
    source_id: &str,
    source_name: &str,
    day_start: DateTime<Local>,
    day_end: DateTime<Local>,
    now: DateTime<Local>,
) -> Result<Vec<ScheduleItem>, String> {
    if ics.trim().is_empty() {
        return Ok(Vec::new());
    }
    let lines = unfold_lines(ics);
    let mut items = Vec::new();
    let mut current: Option<Vec<RawProp>> = None;
    let mut nested = 0usize;

    for line in &lines {
        let trimmed = line.trim();
        let upper = trimmed.to_ascii_uppercase();
        if current.is_none() {
            if upper == "BEGIN:VEVENT" {
                current = Some(Vec::new());
                nested = 0;
            }
            continue;
        }
        if upper == "END:VEVENT" && nested == 0 {
            if let Some(props) = current.take() {
                items.extend(event_items(
                    &props,
                    source_id,
                    source_name,
                    day_start,
                    day_end,
                    now,
                ));
            }
            continue;
        }
        if upper.starts_with("BEGIN:") {
            nested += 1;
            continue;
        }
        if upper.starts_with("END:") {
            if nested > 0 {
                nested -= 1;
            }
            continue;
        }
        if nested == 0 {
            if let Some(prop) = parse_property(trimmed) {
                if let Some(props) = current.as_mut() {
                    props.push(prop);
                }
            }
        }
    }

    items.sort_by_key(|item| start_timestamp(item));
    Ok(items)
}

// ---------------------------------------------------------------------------
// CalDAV XML 提取
// ---------------------------------------------------------------------------

fn calendar_data_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(
            r"(?is)<(?:[A-Za-z0-9_.-]+:)?calendar-data(?:\s[^>]*)?>(.*?)</(?:[A-Za-z0-9_.-]+:)?calendar-data\s*>",
        )
        .expect("valid calendar-data regex")
    })
}

fn xml_unescape(input: &str) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// 从 CalDAV REPORT 的 XML 中提取 `<calendar-data>` 里的 iCalendar 文本。
pub fn extract_calendar_data(xml: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    for capture in calendar_data_regex().captures_iter(xml) {
        let Some(content) = capture.get(1) else {
            continue;
        };
        let raw = content.as_str().trim();
        let without_cdata = if let Some(inner) = raw.strip_prefix("<![CDATA[") {
            inner.strip_suffix("]]>").unwrap_or(inner)
        } else {
            raw
        };
        let unescaped = xml_unescape(without_cdata);
        if unescaped.to_ascii_uppercase().contains("BEGIN:VCALENDAR") {
            chunks.push(unescaped);
        }
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::extract::State as AxumState;
    use axum::http::{HeaderMap, Method, StatusCode, Uri};
    use axum::response::{IntoResponse, Response};
    use axum::routing::any;
    use axum::Router;

    fn local_dt(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .earliest()
            .expect("valid local datetime")
    }

    fn local_time(iso: &str) -> String {
        DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .with_timezone(&Local)
            .format("%H:%M")
            .to_string()
    }

    #[test]
    fn parses_simple_events_and_filters_today() {
        let now = local_dt(2026, 12, 16, 8, 0);
        let day_start = local_dt(2026, 12, 16, 0, 0);
        let day_end = local_dt(2026, 12, 17, 0, 0);
        let ics = "BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:meeting-1\r\n\
SUMMARY:晨会，同步进度\r\n\
DTSTART:20261216T093000\r\n\
DTEND:20261216T100000\r\n\
LOCATION:会议室 A\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:tomorrow\r\n\
SUMMARY:明天的会\r\n\
DTSTART:20261217T090000\r\n\
DTEND:20261217T100000\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";
        let items = parse_ics_between(ics, "src", "测试日历", day_start, day_end, now).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "晨会，同步进度");
        assert_eq!(items[0].location_or_link.as_deref(), Some("会议室 A"));
        assert_eq!(items[0].source_name, "测试日历");
        assert_eq!(items[0].status, ScheduleStatus::Upcoming);
        assert_eq!(local_time(&items[0].start_time), "09:30");
        assert_eq!(local_time(&items[0].end_time), "10:00");
    }

    #[test]
    fn parses_all_day_event_as_ongoing_today() {
        let now = local_dt(2026, 12, 16, 8, 0);
        let day_start = local_dt(2026, 12, 16, 0, 0);
        let day_end = local_dt(2026, 12, 17, 0, 0);
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:exam\r\nSUMMARY:期末考试\r\n\
DTSTART;VALUE=DATE:20261216\r\nDTEND;VALUE=DATE:20261217\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let items = parse_ics_between(ics, "src", "课表", day_start, day_end, now).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].is_all_day);
        assert_eq!(items[0].status, ScheduleStatus::Ongoing);
        assert_eq!(local_time(&items[0].start_time), "00:00");
    }

    #[test]
    fn expands_weekly_rrule_and_exdates() {
        // 2026-12-07 是周一；窗口取 2026-12-16（周三）
        let now = local_dt(2026, 12, 16, 8, 0);
        let day_start = local_dt(2026, 12, 16, 0, 0);
        let day_end = local_dt(2026, 12, 17, 0, 0);
        let header = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:weekly\r\nSUMMARY:组会\r\n\
DTSTART:20261207T090000\r\nDTEND:20261207T100000\r\nRRULE:FREQ=WEEKLY;INTERVAL=1;BYDAY=MO,WE\r\n";
        let ics = format!("{header}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let items = parse_ics_between(&ics, "src", "例会", day_start, day_end, now).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(local_time(&items[0].start_time), "09:00");

        let with_exdate = format!(
            "{header}EXDATE:20261216T090000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        let items = parse_ics_between(&with_exdate, "src", "例会", day_start, day_end, now).unwrap();
        assert!(items.is_empty());

        let with_count = format!(
            "{header}END:VEVENT\r\nEND:VCALENDAR\r\n"
        )
        .replace("RRULE:FREQ=WEEKLY", "RRULE:FREQ=WEEKLY;COUNT=3");
        let items = parse_ics_between(&with_count, "src", "例会", day_start, day_end, now).unwrap();
        assert!(items.is_empty(), "COUNT=3 only covers Dec 7/9/11");
    }

    #[test]
    fn parses_utc_and_tzid_dates() {
        let utc_prop = RawProp {
            name: "DTSTART".into(),
            params: HashMap::new(),
            value: "20261216T010000Z".into(),
        };
        let utc = parse_prop_date(&utc_prop).unwrap();
        assert_eq!(
            utc.dt.timestamp(),
            Utc.with_ymd_and_hms(2026, 12, 16, 1, 0, 0)
                .single()
                .unwrap()
                .timestamp()
        );

        let mut params = HashMap::new();
        params.insert("TZID".into(), "Asia/Shanghai".into());
        let shanghai_prop = RawProp {
            name: "DTSTART".into(),
            params,
            value: "20261216T090000".into(),
        };
        let shanghai = parse_prop_date(&shanghai_prop).unwrap();
        assert_eq!(shanghai.dt.timestamp(), utc.dt.timestamp());
    }

    #[test]
    fn parses_duration_and_rrule_parts() {
        assert_eq!(
            parse_duration("PT1H30M").unwrap(),
            ChronoDuration::minutes(90)
        );
        assert_eq!(parse_duration("P1D").unwrap(), ChronoDuration::days(1));
        assert!(parse_duration("1H").is_none());

        let rule = parse_rrule("FREQ=WEEKLY;INTERVAL=2;COUNT=5;BYDAY=MO,WE;BYMONTH=3").unwrap();
        assert_eq!(rule.interval, 2);
        assert_eq!(rule.count, Some(5));
        assert_eq!(rule.by_month, vec![3]);
        assert_eq!(rule.by_day.len(), 2);
        assert_eq!(rule.by_day[0].1, Weekday::Mon);
    }

    #[test]
    fn extracts_calendar_data_from_caldav_xml() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:response><d:propstat><d:prop>
    <c:calendar-data>&lt;BEGIN:VCALENDAR&gt;
BEGIN:VEVENT
UID:x
SUMMARY:CalDAV 事件
DTSTART:20261216T090000
DTEND:20261216T100000
END:VEVENT
&lt;/VCALENDAR&gt;</c:calendar-data>
  </d:prop></d:propstat></d:response>
  <d:response><d:propstat><d:prop>
    <c:calendar-data><![CDATA[BEGIN:VCALENDAR
BEGIN:VEVENT
UID:y
SUMMARY:CDATA 事件
DTSTART:20261216T110000
DTEND:20261216T120000
END:VEVENT
END:VCALENDAR]]></c:calendar-data>
  </d:prop></d:propstat></d:response>
</d:multistatus>"#;
        let chunks = extract_calendar_data(xml);
        assert_eq!(chunks.len(), 2);
        assert!(chunks[0].contains("SUMMARY:CalDAV 事件"));
        assert!(chunks[0].contains("BEGIN:VEVENT"));
        assert!(chunks[1].contains("SUMMARY:CDATA 事件"));
        assert!(!chunks[0].contains("&lt;"));
    }

    #[test]
    fn cached_result_recomputes_status_and_errors() {
        let mut config = AppConfig::default();
        config.calendars.push(CalendarSource {
            id: "src".into(),
            name: "来源".into(),
            kind: CalendarSourceType::Ics,
            url: "https://example.com/a.ics".into(),
            enabled: true,
            ..Default::default()
        });
        let mut cache = ScheduleCache::default();
        cache.sources.insert(
            "src".into(),
            CachedSource {
                items: vec![ScheduleItem {
                    id: "1".into(),
                    title: "已过".into(),
                    location_or_link: None,
                    start_time: "2026-12-16T01:00:00+00:00".into(),
                    end_time: "2026-12-16T02:00:00+00:00".into(),
            source_name: "来源".into(),
            source_key: SourceKey::Personal,
            is_all_day: false,
                    status: ScheduleStatus::Upcoming,
                }],
                updated_at: "2026-12-16T02:00:00Z".into(),
                error: Some("网络错误".into()),
            },
        );
        let now = local_dt(2026, 12, 16, 12, 0);
        let result = cached_result(&config, &cache, now);
        assert_eq!(result.errors.len(), 1);
        assert!(result.from_cache);
        assert_eq!(result.items[0].status, ScheduleStatus::Done);
    }

    #[test]
    fn caldav_discovery_extracts_principal_and_home_links() {
        let principal_xml = r#"<d:multistatus xmlns:d="DAV:">
  <d:response><d:propstat><d:prop>
    <d:current-user-principal><d:href>/principals/users/u/</d:href></d:current-user-principal>
  </d:prop></d:propstat></d:response>
</d:multistatus>"#;
        let block = element_inner(principal_xml, "current-user-principal").unwrap();
        assert_eq!(first_href(&block).as_deref(), Some("/principals/users/u/"));
        assert_eq!(
            resolve_url("https://caldav.feishu.cn", "/principals/users/u/").unwrap(),
            "https://caldav.feishu.cn/principals/users/u/"
        );

        let home_xml = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:response><d:propstat><d:prop>
    <c:calendar-home-set><d:href>/dav/u/</d:href></c:calendar-home-set>
  </d:prop></d:propstat></d:response>
</d:multistatus>"#;
        let block = element_inner(home_xml, "calendar-home-set").unwrap();
        assert_eq!(first_href(&block).as_deref(), Some("/dav/u/"));
    }

    #[test]
    fn caldav_discovery_lists_only_vevent_calendars() {
        let xml = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:response><d:href>/dav/u/</d:href><d:propstat><d:prop>
    <d:resourcetype><d:collection/></d:resourcetype>
  </d:prop></d:propstat></d:response>
  <d:response><d:href>/dav/u/primary/</d:href><d:propstat><d:prop>
    <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
    <c:supported-calendar-component-set><c:comp name="VEVENT"/></c:supported-calendar-component-set>
  </d:prop></d:propstat></d:response>
  <d:response><d:href>/dav/u/tasks/</d:href><d:propstat><d:prop>
    <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
    <c:supported-calendar-component-set><c:comp name="VTODO"/></c:supported-calendar-component-set>
  </d:prop></d:propstat></d:response>
</d:multistatus>"#;
        assert_eq!(
            parse_calendar_hrefs(xml, "https://caldav.feishu.cn/dav/u/"),
            vec!["https://caldav.feishu.cn/dav/u/primary/".to_string()]
        );
    }

    #[test]
    fn normalizes_caldav_server_addresses() {
        assert_eq!(normalize_http_url(" caldav.wecom.work "), "https://caldav.wecom.work");
        assert_eq!(normalize_http_url("https://caldav.feishu.cn"), "https://caldav.feishu.cn");
        assert_eq!(normalize_http_url("http://localhost:8080/dav"), "http://localhost:8080/dav");
    }

    async fn mock_caldav(
        AxumState(requests): AxumState<Arc<AtomicUsize>>,
        method: Method,
        uri: Uri,
        headers: HeaderMap,
    ) -> Response {
        requests.fetch_add(1, Ordering::SeqCst);
        let has_auth = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .map(|value| value.starts_with("Basic "))
            .unwrap_or(false);
        if !has_auth {
            return (StatusCode::UNAUTHORIZED, "auth required").into_response();
        }

        let body = match (method.as_str(), uri.path()) {
            ("PROPFIND", "/") => concat!(
                r#"<?xml version="1.0"?>"#,
                r#"<d:multistatus xmlns:d="DAV:"><d:response><d:propstat><d:prop>"#,
                r#"<d:current-user-principal><d:href>/principals/users/u/</d:href></d:current-user-principal>"#,
                r#"</d:prop></d:propstat></d:response></d:multistatus>"#
            ),
            ("PROPFIND", "/principals/users/u/") => concat!(
                r#"<?xml version="1.0"?>"#,
                r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
                r#"<d:response><d:propstat><d:prop><c:calendar-home-set>"#,
                r#"<d:href>/dav/u/</d:href></c:calendar-home-set>"#,
                r#"</d:prop></d:propstat></d:response></d:multistatus>"#
            ),
            ("PROPFIND", "/dav/u/") => concat!(
                r#"<?xml version="1.0"?>"#,
                r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
                r#"<d:response><d:href>/dav/u/primary/</d:href><d:propstat><d:prop>"#,
                r#"<d:resourcetype><d:collection/><c:calendar/></d:resourcetype>"#,
                r#"<c:supported-calendar-component-set><c:comp name="VEVENT"/></c:supported-calendar-component-set>"#,
                r#"</d:prop></d:propstat></d:response></d:multistatus>"#
            ),
            ("POST", "/dav/u/primary/") => concat!(
                r#"<?xml version="1.0"?>"#,
                r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
                r#"<d:response><d:propstat><d:prop><c:calendar-data><![CDATA["#,
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:mock-1\r\n",
                "SUMMARY:自动发现的会议\r\nDTSTART:20261216T010000Z\r\nDTEND:20261216T020000Z\r\n",
                "END:VEVENT\r\nEND:VCALENDAR",
                r#"]]></c:calendar-data></d:prop></d:propstat></d:response></d:multistatus>"#
            ),
            _ => return (StatusCode::NOT_FOUND, "not found").into_response(),
        };
        (
            StatusCode::MULTI_STATUS,
            [("content-type", "application/xml; charset=utf-8")],
            body,
        )
            .into_response()
    }

    #[tokio::test]
    async fn discovers_caldav_account_and_reports_events() {
        let requests = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .fallback(any(mock_caldav))
            .with_state(requests.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock CalDAV server");
        let address = listener.local_addr().expect("mock server address");
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let source = CalendarSource {
            id: "mock".into(),
            name: "Mock CalDAV".into(),
            kind: CalendarSourceType::Caldav,
            url: format!("http://{address}"),
            username: Some("user".into()),
            password: Some("secret".into()),
            source_key: SourceKey::Personal,
            enabled: true,
            sync_interval_minutes: 10,
        };
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .expect("mock client");
        let now = local_dt(2026, 12, 16, 12, 0);
        let (day_start, day_end) = schedule_range(now);
        let text = fetch_caldav_source(&client, &source, day_start, day_end)
            .await
            .expect("CalDAV discovery and REPORT");
        let items = parse_ics_between(&text, &source.id, &source.name, day_start, day_end, now)
            .expect("parse reported events");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "自动发现的会议");
        assert_eq!(requests.load(Ordering::SeqCst), 4);
        server.abort();
    }
}
