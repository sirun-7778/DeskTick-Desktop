/** DeskTick 前端数据契约（对齐 1280×480 副屏方案）。 */

export type Mode = "work" | "student";
export type SceneMode = Mode;
export type SkinId = "eink" | "braun" | "cyber" | "qinghua" | "peach" | "bamboo";
export type SourceKey = "wecom" | "feishu" | "dingtalk" | "dida" | "personal";
export type WeatherKey = "sunny" | "rainy" | "snowy" | "cloudy" | "storm";
export type CalendarSourceType = "ics" | "caldav" | "exchange";

export interface CalendarSource {
  id: string;
  name: string;
  type: CalendarSourceType;
  url: string;
  username?: string | null;
  password?: string | null;
  /** 企微蓝 / 飞书绿 / 钉钉橙 / 个人课表紫。 */
  sourceKey: SourceKey;
  enabled: boolean;
  syncIntervalMinutes: number;
}

export interface WeatherConfig {
  cityName: string;
  latitude: number;
  longitude: number;
  refreshMinutes: number;
}

export interface GeocodeResult {
  name: string;
  latitude: number;
  longitude: number;
  admin1?: string | null;
  country?: string | null;
  timezone?: string | null;
}

export interface AppConfig {
  version: string;
  mode: Mode;
  /** 三套 UI 皮肤：纸感墨水 / 博朗工业 / 赛博霓虹。 */
  skin: SkinId;
  targetMonitorIndex: number | null;
  alwaysOnTop: boolean;
  weather: WeatherConfig;
  calendars: CalendarSource[];
}

/** Rust 后端返回的日程（时间带本地时区 ISO 格式，由前端转为 HH:mm / 分组）。 */
export interface ScheduleItem {
  id: string;
  title: string;
  locationOrLink?: string | null;
  startTime: string;
  endTime: string;
  sourceName: string;
  sourceKey: SourceKey;
  isAllDay: boolean;
  status: "upcoming" | "ongoing" | "done";
}

/**
 * 展示层日程卡片 —— 与方案文档的数据结构约定一致。
 * 覆盖后端 ScheduleItem 的 startTime/endTime，供列表与今日执行视图直接使用。
 */
export interface ScheduleCard {
  id: string;
  group: string;
  start: string;
  end: string;
  title: string;
  location: string;
  source: SourceKey;
  tag?: string;
  isAllDay: boolean;
}

export interface TodayCard extends ScheduleCard {
  status: "upcoming" | "active" | "done";
  progress: number;
  remainMin: number;
  diffText: string;
}

export interface WeatherSnapshot {
  temperatureC: number;
  tempMinC: number;
  tempMaxC: number;
  weatherCode: number;
  description: string;
  updatedAt: string;
  fromCache: boolean;
  airQuality?: number | null;
  hourlyTemperature?: number[];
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
  schedule: CalendarSyncResult;
  weather: WeatherSnapshot | null;
}

export interface SaveConfigResult {
  config: AppConfig;
  warnings: string[];
}
