import type { AppConfig } from "@/types/protocol";
import { isSourceKey } from "./schedule";
import { isSkinId } from "./skin";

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

  if (!["work", "student"].includes(cfg.mode)) {
    errors.push("场景模式无效");
  }
  if (!isSkinId(cfg.skin)) errors.push("界面皮肤无效");
  if (!cfg.weather.cityName.trim()) errors.push("城市名称不能为空");
  if (!Number.isFinite(cfg.weather.latitude) || cfg.weather.latitude < -90 || cfg.weather.latitude > 90) {
    errors.push("纬度需在 -90~90 之间");
  }
  if (!Number.isFinite(cfg.weather.longitude) || cfg.weather.longitude < -180 || cfg.weather.longitude > 180) {
    errors.push("经度需在 -180~180 之间");
  }
  if (!isIntInRange(cfg.weather.refreshMinutes, 1, 1440)) {
    errors.push("天气刷新周期需在 1~1440 分钟之间");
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
    if (!isHttpUrl(source.url)) errors.push(`${label} 的地址必须是 http(s) URL`);
    if (!isSourceKey(source.sourceKey)) errors.push(`${label} 的来源色标无效`);
    if (!isIntInRange(source.syncIntervalMinutes, 1, 1440)) {
      errors.push(`${label} 的同步周期需在 1~1440 分钟之间`);
    }
  });

  return errors;
}
