import { describe, expect, it } from "vitest";
import { defaultConfig } from "./defaults";
import {
  isHexColor,
  isValidDateOnly,
  isValidDeadline,
  validateConfig,
} from "./validation";

describe("validation", () => {
  it("default config is valid", () => {
    expect(validateConfig(defaultConfig())).toEqual([]);
  });

  it("checks hex colors", () => {
    expect(isHexColor("#ff6b00")).toBe(true);
    expect(isHexColor("#FF6B00")).toBe(true);
    expect(isHexColor("#fff")).toBe(false);
    expect(isHexColor("ff6b00")).toBe(false);
    expect(isHexColor("#zzzzzz")).toBe(false);
  });

  it("validates date and deadline formats", () => {
    expect(isValidDateOnly("2026-12-16")).toBe(true);
    expect(isValidDateOnly("2024-02-29")).toBe(true);
    expect(isValidDateOnly("2026-02-29")).toBe(false);
    expect(isValidDateOnly("2026-13-01")).toBe(false);
    expect(isValidDeadline("18:30")).toBe(true);
    expect(isValidDeadline("25:00")).toBe(false);
    expect(isValidDeadline("2026-12-20")).toBe(true);
    expect(isValidDeadline("2026-12-32")).toBe(false);
    expect(isValidDeadline("tomorrow")).toBe(false);
  });

  it("reports invalid config fields", () => {
    const config = defaultConfig();
    config.accentColorOverride = "orange";
    config.localHttpPort = 80;
    config.agentTimeoutSeconds = 1;
    config.weather.latitude = 100;
    config.nightSleep.dimOpacity = 2;
    config.calendars.push({
      id: "one",
      name: "测试",
      type: "ics",
      url: "ftp://example.com/a.ics",
      enabled: true,
      syncIntervalMinutes: 10,
    });
    config.calendars.push({
      id: "one",
      name: "",
      type: "caldav",
      url: "https://example.com/a",
      enabled: true,
      syncIntervalMinutes: 0,
    });
    const errors = validateConfig(config);
    expect(errors.some((error) => error.includes("强调色"))).toBe(true);
    expect(errors.some((error) => error.includes("端口"))).toBe(true);
    expect(errors.some((error) => error.includes("心跳超时"))).toBe(true);
    expect(errors.some((error) => error.includes("纬度"))).toBe(true);
    expect(errors.some((error) => error.includes("休眠可见度"))).toBe(true);
    expect(errors.some((error) => error.includes("重复"))).toBe(true);
    expect(errors.some((error) => error.includes("缺少名称"))).toBe(true);
    expect(errors.some((error) => error.includes("http(s) URL"))).toBe(true);
    expect(errors.some((error) => error.includes("同步周期"))).toBe(true);
  });

  it("rejects empty hotkeys and bad target dates", () => {
    const config = defaultConfig();
    config.hotkeys.toggleFocus = "  ";
    config.examOrMilestoneDate = "2026-02-30";
    const errors = validateConfig(config);
    expect(errors.some((error) => error.includes("聚焦快捷键"))).toBe(true);
    expect(errors.some((error) => error.includes("目标日期"))).toBe(true);
  });
});
