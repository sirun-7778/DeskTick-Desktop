/**
 * 前后端共享的数据协议。
 * 外部 HTTP/MCP 仍使用文档中的 snake_case AgentPayload；
 * Tauri IPC / 事件 / HTTP 响应统一使用 camelCase 状态对象。
 */

export type SceneMode = "work" | "study" | "agent";
export type ThemeId = "obsidian" | "braun" | "night-focus";
export type LayoutPresetId = "standard_3col" | "agent_wide" | "focus_minimal";
export type CalendarSourceType = "ics" | "caldav" | "exchange";
export type WeatherProvider = "open-meteo" | "custom";

export interface CalendarSource {
  id: string;
  name: string;
  type: CalendarSourceType;
  url: string;
  username?: string | null;
  password?: string | null;
  enabled: boolean;
  syncIntervalMinutes: number;
}

export interface TodoFeedConfig {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
  syncIntervalMinutes: number;
}

export interface SyncedTodo {
  id: string;
  title: string;
  deadline?: string | null;
  priority: "normal" | "urgent";
  completed: boolean;
}

export interface TodoFeedSyncResult {
  sourceId: string;
  sourceName: string;
  items: SyncedTodo[];
  error?: string | null;
  updatedAt?: string | null;
}

export interface TodoSyncResult {
  feeds: TodoFeedSyncResult[];
  updatedAt: string;
}

export interface WeatherConfig {
  provider: WeatherProvider;
  cityName: string;
  latitude: number;
  longitude: number;
  refreshMinutes: number;
  /** 扩展字段：provider = "custom" 时的 Open-Meteo 兼容接口地址。 */
  customApiUrl?: string | null;
}

export interface GeocodeResult {
  name: string;
  latitude: number;
  longitude: number;
  admin1?: string | null;
  country?: string | null;
  timezone?: string | null;
}

export interface NightSleepConfig {
  enabled: boolean;
  startHour: number;
  endHour: number;
  dimOpacity: number;
  wakeSeconds: number;
}

export interface PixelShiftConfig {
  enabled: boolean;
  intervalMinutes: number;
  maxOffsetPx: number;
}

export interface HotkeyConfig {
  toggleFocus: string;
  togglePin: string;
  selectPrev: string;
  selectNext: string;
}

export interface AppConfig {
  version: string;
  mode: SceneMode;
  theme: ThemeId;
  layoutPreset: LayoutPresetId;
  accentColorOverride?: string | null;
  targetMonitorIndex: number | null;
  alwaysOnTop: boolean;
  examOrMilestoneTitle?: string | null;
  examOrMilestoneDate?: string | null;
  hotkeys: HotkeyConfig;
  nightSleep: NightSleepConfig;
  pixelShift: PixelShiftConfig;
  weather: WeatherConfig;
  calendars: CalendarSource[];
  todoFeeds: TodoFeedConfig[];
  localHttpPort: number;
  agentTimeoutSeconds: number;
}

export interface ScheduleItem {
  id: string;
  title: string;
  locationOrLink?: string | null;
  startTime: string;
  endTime: string;
  sourceName: string;
  isAllDay: boolean;
  status: "upcoming" | "ongoing" | "done";
}

export interface TodoItem {
  id: string;
  title: string;
  deadline?: string | null;
  priority: "normal" | "urgent";
  pinned: boolean;
  completed: boolean;
}

export interface WeatherSnapshot {
  temperatureC: number;
  tempMinC: number;
  tempMaxC: number;
  weatherCode: number;
  description: string;
  updatedAt: string;
  fromCache: boolean;
}

export type AgentRunStatus = "idle" | "working" | "waiting_approval" | "done" | "error";
export type PetMood = "sleep" | "typing" | "alert" | "happy";

export type FocusStatus = "IDLE" | "RUNNING" | "PAUSED" | "FINISHED";

export interface FocusState {
  status: FocusStatus;
  durationMinutes: number;
  remainingSeconds: number;
}

/** 外部传入的 Agent 载荷（文档 2.2 约定，snake_case）。 */
export interface AgentPayload {
  agent?: {
    status?: AgentRunStatus;
    task_title?: string;
    progress?: number;
    pet_mood?: PetMood;
    detail?: string;
  };
  ui_override?: {
    theme?: ThemeId | null;
    accent_color?: string | null;
    layout_preset?: LayoutPresetId | null;
  };
}

/** 后端归一化后的 Agent 状态（camelCase）。 */
export interface AgentState {
  status: AgentRunStatus;
  taskTitle: string;
  progress: number;
  petMood: PetMood;
  detail: string | null;
  updatedAt: string | null;
}

export interface UiOverride {
  theme?: ThemeId | null;
  accentColor?: string | null;
  layoutPreset?: LayoutPresetId | null;
}

export interface SyncError {
  sourceId: string;
  sourceName: string;
  message: string;
}

export interface CalendarSyncResult {
  items: ScheduleItem[];
  errors: SyncError[];
  fromCache: boolean;
  updatedAt: string;
}

export interface MonitorInfo {
  index: number;
  name: string | null;
  width: number;
  height: number;
  x: number;
  y: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface Snapshot {
  agent: AgentState;
  focus: FocusState;
  uiOverride: UiOverride | null;
  schedule: CalendarSyncResult;
  weather: WeatherSnapshot | null;
}

export interface SaveConfigResult {
  config: AppConfig;
  warnings: string[];
}

export interface AgentUpdateEvent {
  agent: AgentState;
  uiOverride: UiOverride | null;
  at: string;
}

export interface FocusStartEvent {
  minutes: number;
  autoStart: boolean;
}
