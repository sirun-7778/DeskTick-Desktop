import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { listen } from "@tauri-apps/api/event";
import type {
  AppConfig,
  CalendarSource,
  CalendarSourceType,
  CalendarSyncResult,
  GeocodeResult,
  Mode,
  MonitorInfo,
  SaveConfigResult,
  ScheduleItem,
  Snapshot,
  SourceKey,
  WeatherSnapshot,
} from "@/types/protocol";
import { defaultConfig } from "./defaults";
import { normalizeSourceKey, sourceKeyFromName } from "./schedule";
import { isSkinId } from "./skin";
import { validateConfig } from "./validation";

/**
 * Tauri v2 在 WebView 中注入 __TAURI_INTERNALS__。
 * 浏览器直接运行 vite（不经过 Tauri）时使用 localStorage mock，方便调 UI。
 */
export const isDesktop =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const MOCK_CONFIG_KEY = "desktick.mock.config.v1";

function normalizeSavedSource(raw: unknown, index: number): CalendarSource {
  const source = (typeof raw === "object" && raw !== null ? raw : {}) as Partial<CalendarSource>;
  const kind: CalendarSourceType =
    source.type === "caldav" || source.type === "exchange" ? source.type : "ics";
  const url = typeof source.url === "string" ? source.url : "";
  const name = typeof source.name === "string" && source.name ? source.name : `日历 ${index + 1}`;
  let sourceKey: SourceKey = normalizeSourceKey(source.sourceKey, `${name} ${url}`);
  // 旧版本把滴答订阅归到 personal；按名称迁移为独立的滴答筛选。
  if (sourceKey === "personal" && sourceKeyFromName(`${name} ${url}`) === "dida") {
    sourceKey = "dida";
  }
  return {
    id: typeof source.id === "string" && source.id ? source.id : `calendar-${index + 1}`,
    name,
    type: kind,
    url,
    username: typeof source.username === "string" ? source.username : null,
    password: typeof source.password === "string" ? source.password : null,
    sourceKey,
    enabled: source.enabled !== false,
    syncIntervalMinutes:
      typeof source.syncIntervalMinutes === "number" ? source.syncIntervalMinutes : 10,
  };
}

function mergeConfig(base: AppConfig, saved: Partial<AppConfig>): AppConfig {
  let mode: Mode = base.mode;
  if (saved.mode === "work" || saved.mode === "student") mode = saved.mode;
  else if ((saved.mode as unknown) === "study") mode = "student";

  const weather = saved.weather ?? base.weather;
  return {
    version: typeof saved.version === "string" && saved.version ? saved.version : base.version,
    mode,
    skin: isSkinId(saved.skin) ? saved.skin : base.skin,
    targetMonitorIndex:
      typeof saved.targetMonitorIndex === "number" ? saved.targetMonitorIndex : null,
    alwaysOnTop: Boolean(saved.alwaysOnTop),
    weather: {
      cityName: typeof weather.cityName === "string" && weather.cityName ? weather.cityName : base.weather.cityName,
      latitude: Number.isFinite(weather.latitude) ? weather.latitude : base.weather.latitude,
      longitude: Number.isFinite(weather.longitude) ? weather.longitude : base.weather.longitude,
      refreshMinutes: Number.isFinite(weather.refreshMinutes) ? weather.refreshMinutes : base.weather.refreshMinutes,
    },
    calendars: Array.isArray(saved.calendars)
      ? saved.calendars.map((source, index) => normalizeSavedSource(source, index))
      : base.calendars,
  };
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
  const offset = (minutes: number): Date => new Date(now.getTime() + minutes * 60_000);
  const atDay = (days: number, hours: number, minutes: number): Date => {
    const date = new Date(now);
    date.setDate(date.getDate() + days);
    date.setHours(hours, minutes, 0, 0);
    return date;
  };
  const add = (
    id: string,
    title: string,
    location: string,
    start: Date,
    end: Date,
    sourceKey: SourceKey,
    sourceName: string,
  ): ScheduleItem => ({
    id,
    title,
    locationOrLink: location,
    startTime: start.toISOString(),
    endTime: end.toISOString(),
    sourceName,
    sourceKey,
    isAllDay: false,
    status: "upcoming",
  });

  return [
    add("mock-active", "产研晨会与版本排期对齐", "会议室 402", offset(-15), offset(25), "wecom", "企业微信"),
    add("mock-review", "Q4 商业化看板需求评审", "飞书视频会议", offset(60), offset(120), "feishu", "飞书日历"),
    add("mock-design", "DeskTick 桌面副屏视觉定稿会", "设计部 · 玻璃房", offset(150), offset(210), "feishu", "飞书日历"),
    add("mock-vendor", "供应商接口联调与验收", "钉钉会议", offset(270), offset(315), "dingtalk", "钉钉日历"),
    add("mock-dida", "整理本周阅读笔记", "滴答清单", atDay(2, 9, 0), atDay(2, 9, 30), "dida", "滴答清单"),
    add("mock-gym", "健身房有氧训练", "世纪大道店", offset(420), offset(480), "personal", "个人日历"),
    add("mock-tomorrow-1", "客户年度复盘方案预演", "会议室 301", atDay(1, 10, 0), atDay(1, 11, 0), "wecom", "企业微信"),
    add("mock-tomorrow-2", "前端性能优化专项分享", "线上直播间", atDay(1, 14, 30), atDay(1, 15, 30), "feishu", "飞书日历"),
    add("mock-next", "全员周会与 OKR 进度同步", "报告厅 A", atDay(2, 15, 0), atDay(2, 16, 0), "dingtalk", "钉钉日历"),
    add("mock-class", "高等数学（上）· 积分应用", "教三 201", atDay(3, 8, 0), atDay(3, 9, 40), "personal", "个人课表"),
  ].sort((a, b) => new Date(a.startTime).getTime() - new Date(b.startTime).getTime());
}

function mockWeather(): WeatherSnapshot {
  return {
    temperatureC: 14.2,
    tempMinC: 9,
    tempMaxC: 18,
    weatherCode: 1,
    description: "晴间多云",
    updatedAt: new Date().toISOString(),
    fromCache: true,
    airQuality: 38,
    hourlyTemperature: [11, 12, 14, 15, 14],
  };
}

function mockSnapshot(): Snapshot {
  const now = new Date().toISOString();
  return {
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
    return {
      items: mockSchedule(),
      errors: [],
      fromCache: true,
      updatedAt: new Date().toISOString(),
    };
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

export const EVENTS = {
  configUpdated: "config://updated",
  scheduleUpdated: "schedule://updated",
  weatherUpdated: "weather://updated",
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
