use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::config::{LayoutPresetId, ThemeId};

pub fn is_valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentRunStatus {
    #[default]
    Idle,
    Working,
    WaitingApproval,
    Done,
    Error,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum PetMood {
    #[default]
    Sleep,
    Typing,
    Alert,
    Happy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum FocusStatus {
    #[default]
    Idle,
    Running,
    Paused,
    Finished,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentState {
    pub status: AgentRunStatus,
    pub task_title: String,
    pub progress: u8,
    pub pet_mood: PetMood,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

impl Default for AgentState {
    fn default() -> Self {
        Self {
            status: AgentRunStatus::Idle,
            task_title: String::new(),
            progress: 0,
            pet_mood: PetMood::Sleep,
            detail: None,
            updated_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UiOverride {
    #[serde(default)]
    pub theme: Option<ThemeId>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub layout_preset: Option<LayoutPresetId>,
}

impl UiOverride {
    pub fn is_empty(&self) -> bool {
        self.theme.is_none() && self.accent_color.is_none() && self.layout_preset.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FocusState {
    pub status: FocusStatus,
    pub duration_minutes: u32,
    pub remaining_seconds: u32,
}

impl Default for FocusState {
    fn default() -> Self {
        Self {
            status: FocusStatus::Idle,
            duration_minutes: 25,
            remaining_seconds: 25 * 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUpdateEvent {
    pub agent: AgentState,
    pub ui_override: Option<UiOverride>,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusStartEvent {
    pub minutes: u32,
    pub auto_start: bool,
}

/// 运行期的 Agent 状态聚合：状态 + UI 覆盖 + 最后心跳时间。
#[derive(Debug, Default)]
pub struct AgentRuntimeState {
    pub state: AgentState,
    pub ui_override: Option<UiOverride>,
    pub last_heartbeat: Option<Instant>,
}

/// 对外 HTTP/MCP 的文档约定载荷（snake_case，全部字段可选）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentPayload {
    #[serde(default)]
    pub agent: Option<AgentPatch>,
    #[serde(default)]
    pub ui_override: Option<UiOverridePayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentPatch {
    #[serde(default)]
    pub status: Option<AgentRunStatus>,
    #[serde(default)]
    pub task_title: Option<String>,
    #[serde(default)]
    pub progress: Option<i64>,
    #[serde(default)]
    pub pet_mood: Option<PetMood>,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UiOverridePayload {
    #[serde(default)]
    pub theme: Option<ThemeId>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub layout_preset: Option<LayoutPresetId>,
}

pub fn validate_agent_payload(payload: &AgentPayload) -> Result<(), String> {
    if let Some(agent) = &payload.agent {
        if let Some(progress) = agent.progress {
            if !(0..=100).contains(&progress) {
                return Err("progress 必须在 0~100 之间".into());
            }
        }
        if let Some(title) = &agent.task_title {
            if title.chars().count() > 200 {
                return Err("task_title 过长（最多 200 字符）".into());
            }
        }
        if let Some(detail) = &agent.detail {
            if detail.chars().count() > 2000 {
                return Err("detail 过长（最多 2000 字符）".into());
            }
        }
    }
    if let Some(ui) = &payload.ui_override {
        if let Some(color) = &ui.accent_color {
            if !is_valid_hex_color(color) {
                return Err("accent_color 必须是 #RRGGBB".into());
            }
        }
    }
    Ok(())
}

/// 合并一次 Agent 上报：agent 字段按出现合并；ui_override 整体替换（`{}` 表示清空）。
pub fn apply_agent_payload(
    payload: &AgentPayload,
    target: &mut AgentRuntimeState,
    now: String,
) -> Result<(), String> {
    validate_agent_payload(payload)?;

    if let Some(agent) = &payload.agent {
        if let Some(status) = agent.status {
            target.state.status = status;
        }
        if let Some(title) = &agent.task_title {
            target.state.task_title = title.clone();
        }
        if let Some(progress) = agent.progress {
            target.state.progress = progress as u8;
        }
        if let Some(mood) = agent.pet_mood {
            target.state.pet_mood = mood;
        }
        if let Some(detail) = &agent.detail {
            target.state.detail = Some(detail.clone());
        }
        target.state.updated_at = Some(now);
    }

    if let Some(ui) = &payload.ui_override {
        let next = UiOverride {
            theme: ui.theme,
            accent_color: ui.accent_color.clone(),
            layout_preset: ui.layout_preset,
        };
        target.ui_override = if next.is_empty() { None } else { Some(next) };
    }

    target.last_heartbeat = Some(Instant::now());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_color_validation() {
        assert!(is_valid_hex_color("#FF6B00"));
        assert!(is_valid_hex_color("#00e599"));
        assert!(!is_valid_hex_color("#FFF"));
        assert!(!is_valid_hex_color("FF6B00"));
        assert!(!is_valid_hex_color("#GGGGGG"));
    }

    #[test]
    fn merges_agent_fields_and_replaces_override() {
        let mut runtime = AgentRuntimeState::default();
        let payload: AgentPayload = serde_json::from_str(
            r##"{
                "agent": {
                    "status": "working",
                    "task_title": "解析 CalDAV",
                    "progress": 30,
                    "pet_mood": "typing"
                },
                "ui_override": { "theme": "braun", "accent_color": "#EA4315" }
            }"##,
        )
        .unwrap();
        apply_agent_payload(&payload, &mut runtime, "2026-12-16T12:00:00Z".into()).unwrap();
        assert_eq!(runtime.state.status, AgentRunStatus::Working);
        assert_eq!(runtime.state.task_title, "解析 CalDAV");
        assert_eq!(runtime.state.progress, 30);
        assert_eq!(runtime.state.pet_mood, PetMood::Typing);
        let ui = runtime.ui_override.clone().unwrap();
        assert_eq!(ui.theme, Some(ThemeId::Braun));
        assert_eq!(ui.accent_color.as_deref(), Some("#EA4315"));

        // 缺省字段保留旧值
        let next: AgentPayload =
            serde_json::from_str(r#"{ "agent": { "status": "done", "progress": 100 } }"#).unwrap();
        apply_agent_payload(&next, &mut runtime, "2026-12-16T12:01:00Z".into()).unwrap();
        assert_eq!(runtime.state.status, AgentRunStatus::Done);
        assert_eq!(runtime.state.task_title, "解析 CalDAV");
        assert_eq!(runtime.state.progress, 100);
        assert_eq!(runtime.state.pet_mood, PetMood::Typing);

        // {} 清空覆盖
        let clear: AgentPayload = serde_json::from_str(r#"{ "ui_override": {} }"#).unwrap();
        apply_agent_payload(&clear, &mut runtime, "2026-12-16T12:02:00Z".into()).unwrap();
        assert!(runtime.ui_override.is_none());
    }

    #[test]
    fn rejects_invalid_payload_values() {
        let mut runtime = AgentRuntimeState::default();
        let bad_progress: AgentPayload =
            serde_json::from_str(r#"{ "agent": { "progress": 101 } }"#).unwrap();
        assert!(apply_agent_payload(&bad_progress, &mut runtime, "t".into()).is_err());

        let bad_color: AgentPayload =
            serde_json::from_str(r#"{ "ui_override": { "accent_color": "red" } }"#).unwrap();
        assert!(apply_agent_payload(&bad_color, &mut runtime, "t".into()).is_err());

        let bad_status: Result<AgentPayload, _> =
            serde_json::from_str(r#"{ "agent": { "status": "flying" } }"#);
        assert!(bad_status.is_err());
    }
}
