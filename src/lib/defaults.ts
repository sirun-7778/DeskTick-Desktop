import type {
  AgentState,
  AppConfig,
  CalendarSyncResult,
  FocusState,
} from "@/types/protocol";

export function defaultConfig(): AppConfig {
  return {
    version: "0.1.1",
    mode: "work",
    theme: "obsidian",
    layoutPreset: "standard_3col",
    accentColorOverride: null,
    targetMonitorIndex: null,
    alwaysOnTop: false,
    examOrMilestoneTitle: null,
    examOrMilestoneDate: null,
    hotkeys: {
      toggleFocus: "Alt+F",
      togglePin: "Alt+P",
      selectPrev: "Alt+Up",
      selectNext: "Alt+Down",
    },
    nightSleep: {
      enabled: true,
      startHour: 23,
      endHour: 7,
      dimOpacity: 0.15,
      wakeSeconds: 10,
    },
    pixelShift: {
      enabled: true,
      intervalMinutes: 30,
      maxOffsetPx: 2,
    },
    weather: {
      provider: "open-meteo",
      cityName: "北京",
      latitude: 39.9042,
      longitude: 116.4074,
      refreshMinutes: 60,
      customApiUrl: null,
    },
    calendars: [],
    todoFeeds: [],
    localHttpPort: 18480,
    agentTimeoutSeconds: 600,
  };
}

export function defaultAgentState(): AgentState {
  return {
    status: "idle",
    taskTitle: "",
    progress: 0,
    petMood: "sleep",
    detail: null,
    updatedAt: null,
  };
}

export function defaultFocusState(): FocusState {
  return {
    status: "IDLE",
    durationMinutes: 25,
    remainingSeconds: 25 * 60,
  };
}

export function emptySyncResult(): CalendarSyncResult {
  return {
    items: [],
    errors: [],
    fromCache: false,
    updatedAt: new Date(0).toISOString(),
  };
}
