use std::io::{self, BufRead, Write};
use std::time::Duration;

use reqwest::blocking::Client;
use serde_json::{json, Map, Value};

use crate::config;

pub const SERVER_NAME: &str = "desktick";
const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

const AGENT_STATUSES: [&str; 5] = ["idle", "working", "waiting_approval", "done", "error"];
const PET_MOODS: [&str; 4] = ["sleep", "typing", "alert", "happy"];
const THEMES: [&str; 3] = ["obsidian", "braun", "night-focus"];
const LAYOUTS: [&str; 3] = ["standard_3col", "agent_wide", "focus_minimal"];

type RpcError = (i64, String);

/// `desktick --mcp` 入口：stdio 换行分隔的 JSON-RPC 2.0（MCP 工具子集）。
pub fn run() -> Result<(), String> {
    let loaded = config::load_config(&config::default_config_dir());
    let base_url = format!("http://127.0.0.1:{}", loaded.local_http_port);
    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut output = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line.map_err(|error| format!("读取 stdin 失败：{error}"))?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(error) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {error}") }
                });
                let _ = writeln!(output, "{response}");
                let _ = output.flush();
                continue;
            }
        };

        let Some(id) = request.get("id").cloned() else {
            // 没有 id 的是通知（notifications/initialized 等），无需响应。
            continue;
        };
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request.get("params").cloned().unwrap_or(Value::Null);

        let response = match handle_method(method, &params, &base_url, &client) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            }),
        };
        if let Err(error) = writeln!(output, "{response}") {
            return Err(format!("写入 stdout 失败：{error}"));
        }
        if let Err(error) = output.flush() {
            return Err(format!("刷新 stdout 失败：{error}"));
        }
    }
    Ok(())
}

fn handle_method(
    method: &str,
    params: &Value,
    base_url: &str,
    client: &Client,
) -> Result<Value, RpcError> {
    match method {
        "initialize" => {
            let protocol_version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            Ok(json!({
                "protocolVersion": protocol_version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") }
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tool_definitions()),
        "tools/call" => Ok(call_tool(params, base_url, client)),
        other => Err((-32601, format!("Method not found: {other}"))),
    }
}

fn tool_definitions() -> Value {
    json!({
        "tools": [
            {
                "name": "set_agent_status",
                "description": "更新 DeskTick 上的 Agent 状态（闲置/执行中/等待确认/完成/出错）、任务标题、进度、宠物情绪与细节。字段可只传一部分；任何调用都会刷新心跳。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "status": { "type": "string", "enum": AGENT_STATUSES },
                        "task_title": { "type": "string", "maxLength": 200 },
                        "progress": { "type": "integer", "minimum": 0, "maximum": 100 },
                        "pet_mood": { "type": "string", "enum": PET_MOODS },
                        "detail": { "type": "string", "maxLength": 2000 }
                    },
                    "additionalProperties": false
                }
            },
            {
                "name": "set_display_theme",
                "description": "受控地覆盖 DeskTick 的主题、强调色或布局预设。未传入的覆盖项保持不变；传入 null 可清除对应项。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "theme": { "type": ["string", "null"], "enum": ["obsidian", "braun", "night-focus", null] },
                        "accent_color": { "type": ["string", "null"], "pattern": "^#[0-9A-Fa-f]{6}$" },
                        "layout_preset": { "type": ["string", "null"], "enum": ["standard_3col", "agent_wide", "focus_minimal", null] }
                    },
                    "additionalProperties": false
                }
            },
            {
                "name": "trigger_focus_session",
                "description": "在 DeskTick 上打开聚焦倒计时并设定分钟数（1~120）。默认自动开始，可用 auto_start=false 只打开不开始。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "minutes": { "type": "integer", "minimum": 1, "maximum": 120 },
                        "auto_start": { "type": "boolean", "default": true }
                    },
                    "required": ["minutes"],
                    "additionalProperties": false
                }
            }
        ]
    })
}

fn call_tool(params: &Value, base_url: &str, client: &Client) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    let outcome: Result<Value, String> = match name {
        "set_agent_status" => build_agent_payload(&arguments).and_then(|payload| {
            post_json(client, &format!("{base_url}/api/agent"), &payload)
        }),
        "set_display_theme" => build_theme_payload(&arguments).and_then(|changes| {
            let state = get_json(client, &format!("{base_url}/api/state"))?;
            let current = state.get("uiOverride").filter(|value| value.is_object());
            let ui_override = merge_ui_override(current, &changes);
            post_json(
                client,
                &format!("{base_url}/api/agent"),
                &json!({ "ui_override": ui_override }),
            )
        }),
        "trigger_focus_session" => {
            parse_focus_args(&arguments).and_then(|(minutes, auto_start)| {
                post_json(
                    client,
                    &format!("{base_url}/api/focus/start"),
                    &json!({ "minutes": minutes, "autoStart": auto_start }),
                )
            })
        }
        other => Err(format!("未知工具：{other}")),
    };

    match outcome {
        Ok(value) => tool_result(&serde_json::to_string_pretty(&value).unwrap_or_default(), false),
        Err(message) => tool_result(&message, true),
    }
}

fn tool_result(text: &str, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn ensure_arguments_object(arguments: &Value) -> Result<Map<String, Value>, String> {
    arguments
        .as_object()
        .cloned()
        .ok_or_else(|| "arguments 必须是对象".to_string())
}

fn validate_enum(value: &Value, name: &str, allowed: &[&str]) -> Result<String, String> {
    let text = value
        .as_str()
        .ok_or_else(|| format!("{name} 必须是字符串"))?;
    if !allowed.contains(&text) {
        return Err(format!(
            "{name} 取值无效，可选值：{}",
            allowed.join(" / ")
        ));
    }
    Ok(text.to_string())
}

fn build_agent_payload(arguments: &Value) -> Result<Value, String> {
    let args = ensure_arguments_object(arguments)?;
    let mut agent = Map::new();

    if let Some(value) = args.get("status") {
        agent.insert(
            "status".into(),
            Value::String(validate_enum(value, "status", &AGENT_STATUSES)?),
        );
    }
    if let Some(value) = args.get("task_title") {
        let title = value
            .as_str()
            .ok_or_else(|| "task_title 必须是字符串".to_string())?;
        if title.chars().count() > 200 {
            return Err("task_title 过长（最多 200 字符）".into());
        }
        agent.insert("task_title".into(), Value::String(title.to_string()));
    }
    if let Some(value) = args.get("progress") {
        let progress = value
            .as_i64()
            .ok_or_else(|| "progress 必须是 0~100 的整数".to_string())?;
        if !(0..=100).contains(&progress) {
            return Err("progress 必须在 0~100 之间".into());
        }
        agent.insert("progress".into(), json!(progress));
    }
    if let Some(value) = args.get("pet_mood") {
        agent.insert(
            "pet_mood".into(),
            Value::String(validate_enum(value, "pet_mood", &PET_MOODS)?),
        );
    }
    if let Some(value) = args.get("detail") {
        let detail = value
            .as_str()
            .ok_or_else(|| "detail 必须是字符串".to_string())?;
        if detail.chars().count() > 2000 {
            return Err("detail 过长（最多 2000 字符）".into());
        }
        agent.insert("detail".into(), Value::String(detail.to_string()));
    }

    if agent.is_empty() {
        return Err("set_agent_status 至少需要 status / task_title / progress / pet_mood / detail 之一".into());
    }
    Ok(json!({ "agent": agent }))
}

/// 解析 set_display_theme 的参数，允许 null 表示清除对应覆盖项。
fn build_theme_payload(arguments: &Value) -> Result<Map<String, Value>, String> {
    let args = ensure_arguments_object(arguments)?;
    let mut changes = Map::new();

    if let Some(value) = args.get("theme") {
        if value.is_null() {
            changes.insert("theme".into(), Value::Null);
        } else {
            changes.insert(
                "theme".into(),
                Value::String(validate_enum(value, "theme", &THEMES)?),
            );
        }
    }
    if let Some(value) = args.get("accent_color") {
        if value.is_null() {
            changes.insert("accent_color".into(), Value::Null);
        } else {
            let color = value
                .as_str()
                .ok_or_else(|| "accent_color 必须是 #RRGGBB".to_string())?;
            if !crate::protocol::is_valid_hex_color(color) {
                return Err("accent_color 必须是 #RRGGBB".into());
            }
            changes.insert("accent_color".into(), Value::String(color.to_string()));
        }
    }
    if let Some(value) = args.get("layout_preset") {
        if value.is_null() {
            changes.insert("layout_preset".into(), Value::Null);
        } else {
            changes.insert(
                "layout_preset".into(),
                Value::String(validate_enum(value, "layout_preset", &LAYOUTS)?),
            );
        }
    }

    if changes.is_empty() {
        return Err("set_display_theme 至少需要 theme / accent_color / layout_preset 之一".into());
    }
    Ok(changes)
}

/// 将当前 camelCase 的 uiOverride 与 snake_case 的修改合并，得到要提交的覆盖对象。
fn merge_ui_override(current: Option<&Value>, changes: &Map<String, Value>) -> Value {
    let mut merged = Map::new();

    if let Some(current) = current.and_then(Value::as_object) {
        if let Some(theme) = current.get("theme") {
            merged.insert("theme".into(), theme.clone());
        }
        if let Some(accent) = current.get("accentColor") {
            merged.insert("accent_color".into(), accent.clone());
        }
        if let Some(layout) = current.get("layoutPreset") {
            merged.insert("layout_preset".into(), layout.clone());
        }
    }
    for (key, value) in changes {
        merged.insert(key.clone(), value.clone());
    }
    Value::Object(merged)
}

fn parse_focus_args(arguments: &Value) -> Result<(i64, bool), String> {
    let args = ensure_arguments_object(arguments)?;
    let minutes = args
        .get("minutes")
        .and_then(Value::as_i64)
        .ok_or_else(|| "minutes 必须是 1~120 的整数".to_string())?;
    if !(1..=120).contains(&minutes) {
        return Err("minutes 必须在 1~120 之间".into());
    }
    let auto_start = match args.get("auto_start") {
        None | Some(Value::Null) => true,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| "auto_start 必须是布尔值".to_string())?,
    };
    Ok((minutes, auto_start))
}

fn connection_hint(url: &str, error: reqwest::Error) -> String {
    if error.is_connect() {
        format!("无法连接 DeskTick 本地服务（{url}）。请先启动 DeskTick 桌面端。")
    } else {
        format!("请求 DeskTick 本地服务失败：{error}")
    }
}

fn post_json(client: &Client, url: &str, body: &Value) -> Result<Value, String> {
    let response = client
        .post(url)
        .json(body)
        .send()
        .map_err(|error| connection_hint(url, error))?;
    let status = response.status();
    let text = response.text().unwrap_or_default();
    if !status.is_success() {
        let message = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|value| {
                value
                    .get("error")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| text.clone());
        return Err(format!("DeskTick 返回 HTTP {}：{message}", status.as_u16()));
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(value) => Ok(value),
        Err(_) => Ok(Value::String(text)),
    }
}

fn get_json(client: &Client, url: &str) -> Result<Value, String> {
    let response = client
        .get(url)
        .send()
        .map_err(|error| connection_hint(url, error))?;
    if !response.status().is_success() {
        return Err(format!("DeskTick 返回 HTTP {}", response.status().as_u16()));
    }
    response
        .json::<Value>()
        .map_err(|error| format!("解析 DeskTick 响应失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_three_tools() {
        let tools = tool_definitions();
        let list = tools["tools"].as_array().unwrap();
        assert_eq!(list.len(), 3);
        let names: Vec<&str> = list.iter().filter_map(|tool| tool["name"].as_str()).collect();
        assert_eq!(
            names,
            vec![
                "set_agent_status",
                "set_display_theme",
                "trigger_focus_session"
            ]
        );
    }

    #[test]
    fn builds_agent_payload_and_validates() {
        let payload = build_agent_payload(&json!({
            "status": "working",
            "task_title": "写代码",
            "progress": 30,
            "pet_mood": "typing"
        }))
        .unwrap();
        assert_eq!(payload["agent"]["status"], "working");
        assert_eq!(payload["agent"]["progress"], 30);
        assert!(build_agent_payload(&json!({})).is_err());
        assert!(build_agent_payload(&json!({ "status": "flying" })).is_err());
        assert!(build_agent_payload(&json!({ "progress": 101 })).is_err());
        assert!(build_agent_payload(&json!({ "pet_mood": 3 })).is_err());
    }

    #[test]
    fn merges_theme_override_with_current_state() {
        let current = json!({ "theme": "braun", "accentColor": "#EA4315", "layoutPreset": null });
        let changes = build_theme_payload(&json!({ "theme": "night-focus" })).unwrap();
        let merged = merge_ui_override(Some(&current), &changes);
        assert_eq!(merged["theme"], "night-focus");
        assert_eq!(merged["accent_color"], "#EA4315");
        assert_eq!(merged["layout_preset"], Value::Null);

        let cleared = build_theme_payload(&json!({ "accent_color": null })).unwrap();
        let merged = merge_ui_override(Some(&current), &cleared);
        assert_eq!(merged["accent_color"], Value::Null);
        assert!(build_theme_payload(&json!({ "accent_color": "red" })).is_err());
        assert!(build_theme_payload(&json!({})).is_err());
    }

    #[test]
    fn parses_focus_arguments() {
        assert_eq!(
            parse_focus_args(&json!({ "minutes": 25 })).unwrap(),
            (25, true)
        );
        assert_eq!(
            parse_focus_args(&json!({ "minutes": 45, "auto_start": false })).unwrap(),
            (45, false)
        );
        assert!(parse_focus_args(&json!({})).is_err());
        assert!(parse_focus_args(&json!({ "minutes": 0 })).is_err());
        assert!(parse_focus_args(&json!({ "minutes": 121 })).is_err());
        assert!(parse_focus_args(&json!({ "minutes": 25, "auto_start": "yes" })).is_err());
    }
}
