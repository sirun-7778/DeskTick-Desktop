import type { AppConfig } from "@/types/protocol";
import { parseHotkey } from "./hotkeys";

export const HEX_COLOR_RE = /^#[0-9a-fA-F]{6}$/;
export const DATE_ONLY_RE = /^\d{4}-\d{2}-\d{2}$/;
export const DEADLINE_RE = /^(\d{2}:\d{2}|\d{4}-\d{2}-\d{2})$/;

export function isHexColor(value: string): boolean {
  return HEX_COLOR_RE.test(value);
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, Math.round(value)));
}

export function isValidDateOnly(value: string): boolean {
  if (!DATE_ONLY_RE.test(value)) return false;
  const [y, m, d] = value.split("-").map(Number);
  const date = new Date(y, m - 1, d);
  return (
    date.getFullYear() === y && date.getMonth() === m - 1 && date.getDate() === d
  );
}

export function isValidDeadline(value: string): boolean {
  if (!DEADLINE_RE.test(value)) return false;
  if (value.length === 5) {
    const [h, m] = value.split(":").map(Number);
    return h >= 0 && h <= 23 && m >= 0 && m <= 59;
  }
  return isValidDateOnly(value);
}

function isHttpUrl(value: string): boolean {
  try {
    const url = new URL(value);
    return url.protocol === "http:" || url.protocol === "https:";
  } catch {
    return false;
  }
}

function isIntInRange(value: number, min: number, max: number): boolean {
  return Number.isInteger(value) && value >= min && value <= max;
}

/** 校验设置面板提交的配置，返回中文错误列表；空数组表示通过。 */
export function validateConfig(cfg: AppConfig): string[] {
  const errors: string[] = [];

  if (!["work", "study", "agent"].includes(cfg.mode)) {
    errors.push("场景模式无效");
  }
  if (!["obsidian", "braun", "night-focus"].includes(cfg.theme)) {
    errors.push("主题无效");
  }
  if (!["standard_3col", "agent_wide", "focus_minimal"].includes(cfg.layoutPreset)) {
    errors.push("布局预设无效");
  }
  if (
    cfg.accentColorOverride != null &&
    cfg.accentColorOverride !== "" &&
    !isHexColor(cfg.accentColorOverride)
  ) {
    errors.push("强调色必须是 #RRGGBB 格式");
  }
  if (
    cfg.targetMonitorIndex != null &&
    (!Number.isInteger(cfg.targetMonitorIndex) || cfg.targetMonitorIndex < 0)
  ) {
    errors.push("目标显示器索引无效");
  }
  if (cfg.examOrMilestoneDate) {
    if (!isValidDateOnly(cfg.examOrMilestoneDate)) {
      errors.push("目标日期需为合法的 YYYY-MM-DD");
    }
  }

  if (!isIntInRange(cfg.nightSleep.startHour, 0, 23)) {
    errors.push("休眠开始小时需在 0~23 之间");
  }
  if (!isIntInRange(cfg.nightSleep.endHour, 0, 23)) {
    errors.push("休眠结束小时需在 0~23 之间");
  }
  if (!(cfg.nightSleep.dimOpacity >= 0.05 && cfg.nightSleep.dimOpacity <= 0.95)) {
    errors.push("休眠可见度需在 0.05~0.95 之间");
  }
  if (!isIntInRange(cfg.nightSleep.wakeSeconds, 1, 3600)) {
    errors.push("临时唤醒秒数需在 1~3600 之间");
  }

  if (!isIntInRange(cfg.pixelShift.intervalMinutes, 1, 1440)) {
    errors.push("像素偏移周期需在 1~1440 分钟之间");
  }
  if (!isIntInRange(cfg.pixelShift.maxOffsetPx, 0, 8)) {
    errors.push("像素偏移幅度需在 0~8 之间");
  }

  if (!["open-meteo", "custom"].includes(cfg.weather.provider)) {
    errors.push("天气服务类型无效");
  }
  if (!cfg.weather.cityName.trim()) {
    errors.push("城市名称不能为空");
  }
  if (
    !Number.isFinite(cfg.weather.latitude) ||
    cfg.weather.latitude < -90 ||
    cfg.weather.latitude > 90
  ) {
    errors.push("纬度需在 -90~90 之间");
  }
  if (
    !Number.isFinite(cfg.weather.longitude) ||
    cfg.weather.longitude < -180 ||
    cfg.weather.longitude > 180
  ) {
    errors.push("经度需在 -180~180 之间");
  }
  if (!isIntInRange(cfg.weather.refreshMinutes, 1, 1440)) {
    errors.push("天气刷新周期需在 1~1440 分钟之间");
  }
  if (cfg.weather.customApiUrl && !isHttpUrl(cfg.weather.customApiUrl)) {
    errors.push("自定义天气接口必须是 http(s) 地址");
  }

  const sourceIds = new Set<string>();
  cfg.calendars.forEach((source, index) => {
    const label = `日历源 #${index + 1}`;
    if (!source.id.trim()) {
      errors.push(`${label} 缺少 id`);
    } else if (sourceIds.has(source.id)) {
      errors.push(`${label} 的 id 重复`);
    } else {
      sourceIds.add(source.id);
    }
    if (!source.name.trim()) errors.push(`${label} 缺少名称`);
    if (!["ics", "caldav", "exchange"].includes(source.type)) {
      errors.push(`${label} 类型无效`);
    }
    if (!isHttpUrl(source.url)) {
      errors.push(`${label} 的地址必须是 http(s) URL`);
    }
    if (!isIntInRange(source.syncIntervalMinutes, 1, 1440)) {
      errors.push(`${label} 的同步周期需在 1~1440 分钟之间`);
    }
  });

  const todoFeedIds = new Set<string>();
  (cfg.todoFeeds ?? []).forEach((feed, index) => {
    const label = `待办同步源 #${index + 1}`;
    if (!feed.id.trim()) {
      errors.push(`${label} 缺少 id`);
    } else if (todoFeedIds.has(feed.id)) {
      errors.push(`${label} 的 id 重复`);
    } else {
      todoFeedIds.add(feed.id);
    }
    if (!feed.name.trim()) errors.push(`${label} 缺少名称`);
    if (!isHttpUrl(feed.url)) {
      errors.push(`${label} 的订阅链接必须是 http(s) URL`);
    }
    if (!isIntInRange(feed.syncIntervalMinutes, 1, 1440)) {
      errors.push(`${label} 的同步周期需在 1~1440 分钟之间`);
    }
  });

  const hotkeyFields: Array<[string, string]> = [
    ["聚焦快捷键", cfg.hotkeys.toggleFocus],
    ["置顶快捷键", cfg.hotkeys.togglePin],
    ["上一项快捷键", cfg.hotkeys.selectPrev],
    ["下一项快捷键", cfg.hotkeys.selectNext],
  ];
  for (const [label, value] of hotkeyFields) {
    if (!value.trim()) {
      errors.push(`${label}不能为空`);
    } else if (!parseHotkey(value)) {
      errors.push(`${label}格式无效（如 Alt+F、Ctrl+Shift+K）`);
    }
  }

  if (!isIntInRange(cfg.localHttpPort, 1024, 65535)) {
    errors.push("本地 HTTP 端口需在 1024~65535 之间");
  }
  if (!isIntInRange(cfg.agentTimeoutSeconds, 10, 86400)) {
    errors.push("Agent 心跳超时需在 10~86400 秒之间");
  }

  return errors;
}
