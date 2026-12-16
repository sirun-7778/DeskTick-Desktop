import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { listen } from "@tauri-apps/api/event";
import type {
  AppConfig,
  CalendarSyncResult,
  FocusState,
  GeocodeResult,
  MonitorInfo,
  SaveConfigResult,
  Snapshot,
  ScheduleItem,
  TodoSyncResult,
  WeatherSnapshot,
} from "@/types/protocol";
import {
  defaultAgentState,
  defaultConfig,
  defaultFocusState,
} from "./defaults";
import { withLiveStatuses } from "./time";
import { validateConfig } from "./validation";

/**
 * Tauri v2 在 WebView 中注入 __TAURI_INTERNALS__。
 * 浏览器直接运行 vite（不经过 Tauri）时使用 localStorage mock，方便调 UI。
 */
export const isDesktop =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const MOCK_CONFIG_KEY = "desktick.mock.config.v1";

function mergeConfig(base: AppConfig, saved: Partial<AppConfig>): AppConfig {
  const merged = {
    ...base,
    ...saved,
    hotkeys: { ...base.hotkeys, ...(saved.hotkeys ?? {}) },
    nightSleep: { ...base.nightSleep, ...(saved.nightSleep ?? {}) },
    pixelShift: { ...base.pixelShift, ...(saved.pixelShift ?? {}) },
    weather: { ...base.weather, ...(saved.weather ?? {}) },
    calendars: saved.calendars ?? base.calendars,
    todoFeeds: saved.todoFeeds ?? base.todoFeeds,
  };
  // Legacy browser-preview configs may still carry the removed Agent mode.
  if (merged.mode !== "work" && merged.mode !== "study") {
    merged.mode = base.mode;
  }
  return merged;
}

function mockConfig(): AppConfig {
  try {
    const raw = localStorage.getItem(MOCK_CONFIG_KEY);
    if (raw) {
      return mergeConfig(defaultConfig(), JSON.parse(raw) as Partial<AppConfig>);
    }
  } catch {
    /* 忽略损坏的本地数据 */
  }
  return defaultConfig();
}

function saveMockConfig(config: AppConfig): void {
  try {
    localStorage.setItem(MOCK_CONFIG_KEY, JSON.stringify(config));
  } catch {
    /* ignore */
  }
}

function mockSchedule(): ScheduleItem[] {
  const now = new Date();
  const offset = (minutes: number): string =>
    new Date(now.getTime() + minutes * 60_000).toISOString();
  const items: ScheduleItem[] = [
    {
      id: "mock-sync",
      title: "团队同步",
      locationOrLink: "会议室 A",
      startTime: offset(-15),
      endTime: offset(25),
      sourceName: "企业微信",
      isAllDay: false,
      status: "ongoing",
    },
    {
      id: "mock-review",
      title: "产品设计评审",
      locationOrLink: "meet.example.com/design",
      startTime: offset(60),
      endTime: offset(120),
      sourceName: "飞书",
      isAllDay: false,
      status: "upcoming",
    },
    {
      id: "mock-focus",
      title: "专注写代码",
      startTime: offset(150),
      endTime: offset(240),
      sourceName: "本地日程",
      isAllDay: false,
      status: "upcoming",
    },
  ];
  return withLiveStatuses(items, now);
}

function mockWeather(): WeatherSnapshot {
  return {
    temperatureC: 12.4,
    tempMinC: 8,
    tempMaxC: 15,
    weatherCode: 1,
    description: "多云间晴",
    updatedAt: new Date().toISOString(),
    fromCache: true,
  };
}

function mockSnapshot(): Snapshot {
  const now = new Date().toISOString();
  return {
    agent: defaultAgentState(),
    focus: defaultFocusState(),
    uiOverride: null,
    schedule: {
      items: mockSchedule(),
      errors: [],
      fromCache: true,
      updatedAt: now,
    },
    weather: mockWeather(),
  };
}

export async function getConfig(): Promise<AppConfig> {
  if (!isDesktop) return mockConfig();
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(config: AppConfig): Promise<SaveConfigResult> {
  const errors = validateConfig(config);
  if (errors.length > 0) throw new Error(errors.join("\n"));
  if (!isDesktop) {
    saveMockConfig(config);
    return { config, warnings: [] };
  }
  return invoke<SaveConfigResult>("save_config", { config });
}

export async function getSnapshot(): Promise<Snapshot> {
  if (!isDesktop) return mockSnapshot();
  return invoke<Snapshot>("get_snapshot");
}

export async function listMonitors(): Promise<MonitorInfo[]> {
  if (!isDesktop) {
    return [
      {
        index: 0,
        name: "浏览器预览显示器",
        width: 1920,
        height: 1080,
        x: 0,
        y: 0,
        scaleFactor: 1,
        isPrimary: true,
      },
    ];
  }
  return invoke<MonitorInfo[]>("list_monitors");
}

export async function applyDisplaySettings(
  targetMonitorIndex: number | null,
  alwaysOnTop: boolean,
): Promise<void> {
  if (!isDesktop) return;
  await invoke("apply_display_settings", { targetMonitorIndex, alwaysOnTop });
}

export async function syncCalendars(): Promise<CalendarSyncResult> {
  if (!isDesktop) {
    const result: CalendarSyncResult = {
      items: mockSchedule(),
      errors: [],
      fromCache: true,
      updatedAt: new Date().toISOString(),
    };
    return result;
  }
  return invoke<CalendarSyncResult>("sync_calendars");
}

export async function syncWeather(): Promise<WeatherSnapshot | null> {
  if (!isDesktop) return mockWeather();
  return invoke<WeatherSnapshot | null>("sync_weather");
}

const MOCK_CITIES: GeocodeResult[] = [
  { name: "北京", admin1: "北京", country: "中国", latitude: 39.9042, longitude: 116.4074, timezone: "Asia/Shanghai" },
  { name: "威海", admin1: "山东", country: "中国", latitude: 37.50914, longitude: 122.11356, timezone: "Asia/Shanghai" },
  { name: "上海", admin1: "上海", country: "中国", latitude: 31.22222, longitude: 121.45806, timezone: "Asia/Shanghai" },
];

export async function geocodeCity(query: string): Promise<GeocodeResult[]> {
  const text = query.trim();
  if (text.length < 2) throw new Error("请输入至少 2 个字的城市名");
  if (!isDesktop) {
    const matches = MOCK_CITIES.filter(
      (city) => city.name.includes(text) || text.includes(city.name),
    );
    if (matches.length === 0) {
      throw new Error("没有找到匹配的城市，请换个写法或手动填写经纬度");
    }
    return matches;
  }
  return invoke<GeocodeResult[]>("geocode_city", { query: text });
}

export async function syncTodoFeeds(): Promise<TodoSyncResult> {
  if (!isDesktop) {
    return { feeds: [], updatedAt: new Date().toISOString() };
  }
  return invoke<TodoSyncResult>("sync_todo_feeds");
}

export async function setFocusState(state: FocusState): Promise<void> {
  if (!isDesktop) return;
  await invoke("set_focus_state", { state });
}

export const EVENTS = {
  agentUpdated: "agent://updated",
  configUpdated: "config://updated",
  scheduleUpdated: "schedule://updated",
  weatherUpdated: "weather://updated",
  todoUpdated: "todos://updated",
  focusStart: "focus://start",
  hotkeyToggleFocus: "hotkey://toggle-focus",
  hotkeyTogglePin: "hotkey://toggle-pin",
  hotkeySelectPrev: "hotkey://select-prev",
  hotkeySelectNext: "hotkey://select-next",
  trayOpenSettings: "tray://open-settings",
} as const;

export async function onEvent<T>(
  name: string,
  handler: (payload: T) => void,
): Promise<UnlistenFn> {
  if (!isDesktop) return () => {};
  try {
    return await listen<T>(name, (event) => handler(event.payload));
  } catch {
    return () => {};
  }
}
