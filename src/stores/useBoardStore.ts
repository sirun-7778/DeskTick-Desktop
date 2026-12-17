import { defineStore } from "pinia";
import { ref } from "vue";
import type {
  AppConfig,
  CalendarSyncResult,
  Mode,
  Snapshot,
  WeatherSnapshot,
} from "@/types/protocol";
import { defaultConfig, emptySyncResult } from "@/lib/defaults";
import * as api from "@/lib/api";

/**
 * 1280×480 副屏看板的数据层：配置、日历日程、天气。
 * 本地只有时钟；不再有 todo / Agent / Focus 状态。
 */
export const useBoardStore = defineStore("board", () => {
  const config = ref<AppConfig>(defaultConfig());
  const schedule = ref<CalendarSyncResult>(emptySyncResult());
  const weather = ref<WeatherSnapshot | null>(null);
  const configWarnings = ref<string[]>([]);
  const loadError = ref<string | null>(null);
  const initialized = ref(false);
  const syncingCalendars = ref(false);
  const syncingWeather = ref(false);

  async function init(): Promise<Snapshot | null> {
    try {
      const [cfg, snapshot] = await Promise.all([api.getConfig(), api.getSnapshot()]);
      config.value = cfg;
      schedule.value = snapshot.schedule;
      weather.value = snapshot.weather;
      loadError.value = null;
      initialized.value = true;
      return snapshot;
    } catch (error) {
      loadError.value = error instanceof Error ? error.message : String(error);
      initialized.value = true;
      return null;
    }
  }

  function setConfig(next: AppConfig): void {
    config.value = next;
  }

  async function saveConfig(next: AppConfig): Promise<string[]> {
    const result = await api.saveConfig(next);
    config.value = result.config;
    configWarnings.value = result.warnings;
    return result.warnings;
  }

  async function setMode(mode: Mode): Promise<void> {
    if (config.value.mode === mode) return;
    const previous = config.value;
    config.value = { ...config.value, mode };
    try {
      await saveConfig(config.value);
    } catch (error) {
      config.value = previous;
      throw error;
    }
  }

  function setScheduleResult(result: CalendarSyncResult): void {
    schedule.value = result;
  }

  function setWeather(snapshot: WeatherSnapshot | null): void {
    weather.value = snapshot;
  }

  async function syncCalendars(): Promise<CalendarSyncResult> {
    syncingCalendars.value = true;
    try {
      const result = await api.syncCalendars();
      schedule.value = result;
      return result;
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      const failed: CalendarSyncResult = {
        ...schedule.value,
        errors: [
          ...schedule.value.errors,
          { sourceId: "manual-sync", sourceName: "日历同步", message },
        ],
        fromCache: true,
      };
      schedule.value = failed;
      return failed;
    } finally {
      syncingCalendars.value = false;
    }
  }

  async function syncWeather(): Promise<WeatherSnapshot | null> {
    syncingWeather.value = true;
    try {
      const snapshot = await api.syncWeather();
      if (snapshot) weather.value = snapshot;
      return weather.value;
    } catch {
      return weather.value;
    } finally {
      syncingWeather.value = false;
    }
  }

  return {
    config,
    schedule,
    weather,
    configWarnings,
    loadError,
    initialized,
    syncingCalendars,
    syncingWeather,
    init,
    setConfig,
    saveConfig,
    setMode,
    setScheduleResult,
    setWeather,
    syncCalendars,
    syncWeather,
  };
});
