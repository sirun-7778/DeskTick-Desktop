import { describe, expect, it } from "vitest";
import { defaultConfig } from "./defaults";
import { validateConfig } from "./validation";

describe("validation", () => {
  it("default config is valid", () => {
    expect(validateConfig(defaultConfig())).toEqual([]);
    expect(validateConfig({ ...defaultConfig(), mode: "student" })).toEqual([]);
    expect(validateConfig({ ...defaultConfig(), skin: "braun" })).toEqual([]);
  });

  it("rejects removed agent mode and bad weather values", () => {
    const config = defaultConfig();
    (config as { mode: string }).mode = "agent";
    (config as { skin: string }).skin = "obsidian";
    config.weather.cityName = " ";
    config.weather.latitude = 100;
    config.weather.longitude = -200;
    config.weather.refreshMinutes = 0;
    const errors = validateConfig(config);
    expect(errors.some((error) => error.includes("场景模式"))).toBe(true);
    expect(errors.some((error) => error.includes("皮肤"))).toBe(true);
    expect(errors.some((error) => error.includes("城市"))).toBe(true);
    expect(errors.some((error) => error.includes("纬度"))).toBe(true);
    expect(errors.some((error) => error.includes("经度"))).toBe(true);
    expect(errors.some((error) => error.includes("天气刷新周期"))).toBe(true);
  });

  it("reports invalid calendar source fields", () => {
    const config = defaultConfig();
    config.calendars.push({
      id: "one",
      name: "测试",
      type: "ics",
      url: "ftp://example.com/a.ics",
      sourceKey: "wecom",
      enabled: true,
      syncIntervalMinutes: 10,
    });
    config.calendars.push({
      id: "one",
      name: "",
      type: "caldav",
      url: "https://example.com/a",
      sourceKey: "personal",
      enabled: true,
      syncIntervalMinutes: 0,
    });
    const errors = validateConfig(config);
    expect(errors.some((error) => error.includes("重复"))).toBe(true);
    expect(errors.some((error) => error.includes("缺少名称"))).toBe(true);
    expect(errors.some((error) => error.includes("http(s) URL"))).toBe(true);
    expect(errors.some((error) => error.includes("同步周期"))).toBe(true);
  });
});
