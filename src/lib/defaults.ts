import type { AppConfig, CalendarSyncResult } from "@/types/protocol";

export function defaultConfig(): AppConfig {
  return {
    version: "0.1.1",
    mode: "work",
    skin: "eink",
    targetMonitorIndex: null,
    alwaysOnTop: false,
    weather: {
      cityName: "北京",
      latitude: 39.9042,
      longitude: 116.4074,
      refreshMinutes: 60,
    },
    calendars: [],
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
