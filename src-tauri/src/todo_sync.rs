//! Automatic read-only todo feed sync (e.g. Dida's "订阅滴答清单" URL).
//!
//! The feed is an ICS calendar. Dida exposes dated tasks as VEVENT items; other
//! tools export tasks as VTODO. We accept both and emit a `todos://updated`
//! snapshot that the frontend merges into its local todo list. No credentials,
//! OAuth or write-back is involved.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::calendar_sync::{
    parse_prop_date, parse_property, unescape_text, unfold_lines, ParsedDate, RawProp,
};
use crate::config::TodoFeedConfig;
use crate::state::{now_iso, Runtime};

const FETCH_TIMEOUT_SECS: u64 = 15;
const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedTodo {
    pub id: String,
    pub title: String,
    pub deadline: Option<String>,
    pub priority: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoFeedSyncResult {
    pub source_id: String,
    pub source_name: String,
    pub items: Vec<SyncedTodo>,
    pub error: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoSyncResult {
    pub feeds: Vec<TodoFeedSyncResult>,
    pub updated_at: String,
}

fn normalize_feed_url(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed
        .get(..9)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("webcal://"))
    {
        format!("https://{}", &trimmed[9..])
    } else if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

fn stable_hash(input: &str) -> String {
    let mut value: u64 = 0xcbf29ce484222325;
    for byte in input.as_bytes() {
        value ^= u64::from(*byte);
        value = value.wrapping_mul(0x100000001b3);
    }
    format!("{value:016x}")
}

fn property<'a>(properties: &'a [RawProp], name: &str) -> Option<&'a RawProp> {
    properties.iter().rev().find(|property| property.name == name)
}

fn property_value(properties: &[RawProp], name: &str) -> Option<String> {
    property(properties, name)
        .map(|property| unescape_text(property.value.trim()))
        .filter(|value| !value.is_empty())
}

fn deadline_text(parsed: &ParsedDate, now: &DateTime<Local>) -> String {
    if parsed.is_date {
        return parsed.dt.format("%Y-%m-%d").to_string();
    }
    let local = parsed.dt.with_timezone(&Local);
    if local.date_naive() == now.date_naive() {
        local.format("%H:%M").to_string()
    } else {
        local.format("%Y-%m-%d").to_string()
    }
}

fn todo_from_properties(
    properties: &[RawProp],
    feed_id: &str,
    now: &DateTime<Local>,
) -> Option<SyncedTodo> {
    let title = property_value(properties, "SUMMARY")?;
    let status = property(properties, "STATUS")
        .map(|property| property.value.trim().to_ascii_uppercase())
        .unwrap_or_default();
    if status == "CANCELLED" {
        return None;
    }
    let completed = status == "COMPLETED"
        || property(properties, "COMPLETED").is_some()
        || property(properties, "PERCENT-COMPLETE")
            .and_then(|property| property.value.trim().parse::<u32>().ok())
            .is_some_and(|percent| percent >= 100);
    let priority = property(properties, "PRIORITY")
        .and_then(|property| property.value.trim().parse::<u32>().ok())
        .filter(|priority| (1..=4).contains(priority))
        .map(|_| "urgent".to_string())
        .unwrap_or_else(|| "normal".to_string());
    // VTODO uses DUE, with DTSTART as a fallback. Dida's task subscription
    // emits tasks as VEVENT items, where DTSTART carries the task date.
    let deadline_property = property(properties, "DUE").or_else(|| property(properties, "DTSTART"));
    let deadline = deadline_property
        .and_then(parse_prop_date)
        .map(|parsed| deadline_text(&parsed, now));
    let uid = property_value(properties, "UID")
        .unwrap_or_else(|| {
            format!(
                "{}|{}|{}",
                title,
                property_value(properties, "DUE").unwrap_or_default(),
                property_value(properties, "DTSTART").unwrap_or_default()
            )
        });
    Some(SyncedTodo {
        id: format!("import:{feed_id}:{}", stable_hash(&uid)),
        title,
        deadline,
        priority,
        completed,
    })
}

/// Parse ICS text into SyncedTodo entries. Only top-level VEVENT/VTODO
/// components are considered; nested VALARM/other sub-components are skipped.
pub(crate) fn parse_feed_tasks(
    ics: &str,
    feed_id: &str,
    now: DateTime<Local>,
) -> Result<Vec<SyncedTodo>, String> {
    let lines = unfold_lines(ics);
    let has_calendar = lines
        .iter()
        .any(|line| line.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR"));
    if !has_calendar {
        return Err("订阅链接返回的内容不是日历文件（缺少 BEGIN:VCALENDAR）".into());
    }

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index].trim();
        let upper = line.to_ascii_uppercase();
        if upper != "BEGIN:VTODO" && upper != "BEGIN:VEVENT" {
            index += 1;
            continue;
        }

        let mut depth = 1usize;
        let mut properties = Vec::new();
        index += 1;
        while index < lines.len() {
            let interior = lines[index].trim();
            let interior_upper = interior.to_ascii_uppercase();
            if interior_upper.starts_with("BEGIN:") {
                depth += 1;
            } else if interior_upper.starts_with("END:") {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    index += 1;
                    break;
                }
            } else if depth == 1 {
                if let Some(property) = parse_property(interior) {
                    properties.push(property);
                }
            }
            index += 1;
        }

        if let Some(todo) = todo_from_properties(&properties, feed_id, &now) {
            if seen.insert(todo.id.clone()) {
                items.push(todo);
            }
        }
    }
    Ok(items)
}

async fn fetch_feed(client: &Client, feed: &TodoFeedConfig) -> Result<Vec<SyncedTodo>, String> {
    let url = normalize_feed_url(&feed.url);
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("网络请求失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("待办订阅返回 HTTP {}", response.status().as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("读取待办订阅失败：{error}"))?;
    if bytes.len() > MAX_BODY_BYTES {
        return Err("待办订阅内容过大（超过 5MB）".into());
    }
    let text = String::from_utf8_lossy(&bytes).to_string();
    parse_feed_tasks(&text, &feed.id, Local::now())
}

async fn sync_internal(
    app: &AppHandle,
    runtime: &Arc<Runtime>,
    force: bool,
) -> Result<TodoSyncResult, String> {
    let _guard = runtime.todo_sync_lock.lock().await;
    let config = runtime.config_snapshot();
    let mut attempts = runtime
        .last_todo_attempts
        .lock()
        .expect("todo attempts lock poisoned")
        .clone();
    attempts.retain(|id, _| config.todo_feeds.iter().any(|feed| &feed.id == id));

    let client = Client::builder()
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .user_agent(format!("DeskTick/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;

    let mut results = Vec::new();
    let mut attempted = false;
    for feed in config.todo_feeds.iter().filter(|feed| feed.enabled) {
        let due = force
            || attempts
                .get(&feed.id)
                .map(|instant| {
                    instant.elapsed().as_secs()
                        >= (feed.sync_interval_minutes.max(1) as u64) * 60
                })
                .unwrap_or(true);
        if !due {
            continue;
        }
        attempted = true;
        attempts.insert(feed.id.clone(), Instant::now());
        match fetch_feed(&client, feed).await {
            Ok(items) => results.push(TodoFeedSyncResult {
                source_id: feed.id.clone(),
                source_name: feed.name.clone(),
                items,
                error: None,
                updated_at: Some(now_iso()),
            }),
            Err(error) => {
                log::warn!("待办同步源「{}」拉取失败：{error}", feed.name);
                results.push(TodoFeedSyncResult {
                    source_id: feed.id.clone(),
                    source_name: feed.name.clone(),
                    items: Vec::new(),
                    error: Some(error),
                    updated_at: None,
                });
            }
        }
    }
    *runtime
        .last_todo_attempts
        .lock()
        .expect("todo attempts lock poisoned") = attempts;

    let result = TodoSyncResult {
        feeds: results,
        updated_at: now_iso(),
    };
    if attempted {
        let _ = app.emit("todos://updated", &result);
    }
    Ok(result)
}

/// Periodic sync: only feeds whose interval has elapsed.
pub async fn sync_due(app: &AppHandle, runtime: &Arc<Runtime>) -> Result<TodoSyncResult, String> {
    sync_internal(app, runtime, false).await
}

/// Manual / startup sync: attempt every enabled todo feed immediately.
pub async fn sync_all(app: &AppHandle, runtime: &Arc<Runtime>) -> Result<TodoSyncResult, String> {
    sync_internal(app, runtime, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn now() -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 12, 16, 12, 0, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn parses_vtodo_fields_and_deadline() {
        let local_due = Local
            .with_ymd_and_hms(2026, 12, 16, 18, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&Utc)
            .format("%Y%m%dT%H%M%SZ");
        let ics = format!(
            concat!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n",
                "BEGIN:VTODO\r\nUID:task-1\r\nSUMMARY:交材料\r\n",
                "DUE:{}\r\n",
                "PRIORITY:1\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\n",
                "BEGIN:VTODO\r\nUID:task-2\r\nSUMMARY:已完成\r\n",
                "DUE;VALUE=DATE:20261218\r\nSTATUS:COMPLETED\r\nEND:VTODO\r\n",
                "BEGIN:VTODO\r\nUID:task-3\r\nSUMMARY:已取消\r\nSTATUS:CANCELLED\r\nEND:VTODO\r\n",
                "END:VCALENDAR\r\n"
            ),
            local_due
        );
        let items = parse_feed_tasks(&ics, "feed-1", now()).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "交材料");
        assert_eq!(items[0].deadline.as_deref(), Some("18:00"));
        assert_eq!(items[0].priority, "urgent");
        assert!(!items[0].completed);
        assert!(items[0].id.starts_with("import:feed-1:"));
        assert_eq!(items[1].deadline.as_deref(), Some("2026-12-18"));
        assert!(items[1].completed);
    }

    #[test]
    fn parses_dida_style_vevent_tasks() {
        let start = Local
            .with_ymd_and_hms(2026, 12, 18, 10, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&Utc);
        let end = start + chrono::Duration::hours(1);
        let ics = format!(
            concat!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n",
                "BEGIN:VEVENT\r\nUID:20261218T100000-abc\r\nSUMMARY:预约采购, 带逗号\\n第二行\r\n",
                "DTSTART:{}\r\nDTEND:{}\r\nEND:VEVENT\r\n",
                "END:VCALENDAR\r\n"
            ),
            start.format("%Y%m%dT%H%M%SZ"),
            end.format("%Y%m%dT%H%M%SZ")
        );
        let items = parse_feed_tasks(&ics, "feed-dida", now()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "预约采购, 带逗号\n第二行");
        assert_eq!(items[0].deadline.as_deref(), Some("2026-12-18"));
        assert_eq!(items[0].priority, "normal");
    }

    #[test]
    fn ignores_alarms_and_is_stable_after_reimport() {
        let ics = concat!(
            "BEGIN:VCALENDAR\r\n",
            "BEGIN:VTODO\r\nUID:same-uid\r\nSUMMARY:写周报\r\n",
            "BEGIN:VALARM\r\nACTION:DISPLAY\r\nSUMMARY:提醒\r\nEND:VALARM\r\n",
            "END:VTODO\r\nEND:VCALENDAR\r\n"
        );
        let first = parse_feed_tasks(ics, "feed", now()).unwrap();
        let second = parse_feed_tasks(ics, "feed", now()).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].title, "写周报");
        assert_eq!(first[0].deadline, None);
        assert_eq!(first[0].id, second[0].id);
    }

    #[test]
    fn rejects_non_ics_content() {
        assert!(parse_feed_tasks("<html>not a calendar</html>", "feed", now()).is_err());
    }
}
