import { describe, expect, it } from "vitest";
import type { ScheduleItem } from "@/types/protocol";
import {
  computeScheduleStatus,
  daysUntilDate,
  deadlineInfo,
  formatCountdown,
  formatTimer,
  isSleepWindow,
  nextScheduleItem,
  withLiveStatus,
} from "./time";

function localDate(hour: number, minute = 0, day = 16): Date {
  return new Date(2026, 11, day, hour, minute, 0, 0);
}

function schedule(overrides: Partial<ScheduleItem> = {}): ScheduleItem {
  return {
    id: "1",
    title: "站会",
    startTime: localDate(9, 30).toISOString(),
    endTime: localDate(10, 0).toISOString(),
    sourceName: "测试",
    isAllDay: false,
    status: "upcoming",
    ...overrides,
  };
}

describe("time helpers", () => {
  it("computes schedule status", () => {
    const start = localDate(9, 30);
    const end = localDate(10, 0);
    expect(computeScheduleStatus(start, end, localDate(9, 0))).toBe("upcoming");
    expect(computeScheduleStatus(start, end, localDate(9, 45))).toBe("ongoing");
    expect(computeScheduleStatus(start, end, localDate(10, 0))).toBe("done");
  });

  it("recomputes stale live status", () => {
    const now = localDate(9, 45);
    expect(withLiveStatus(schedule(), now).status).toBe("ongoing");
    expect(withLiveStatus(schedule({ status: "done" }), now).status).toBe("ongoing");
  });

  it("finds ongoing or next upcoming schedule", () => {
    const now = localDate(9, 45);
    const ongoing = schedule({ id: "a" });
    const next = schedule({
      id: "b",
      startTime: localDate(11, 0).toISOString(),
      endTime: localDate(12, 0).toISOString(),
    });
    const result = nextScheduleItem([next, ongoing], now);
    expect(result?.item.id).toBe("a");
    expect(result?.ongoing).toBe(true);

    const onlyUpcoming = nextScheduleItem([next], now);
    expect(onlyUpcoming?.item.id).toBe("b");
    expect(onlyUpcoming?.ongoing).toBe(false);
    expect(nextScheduleItem([], now)).toBeNull();
  });

  it("formats countdown labels", () => {
    const now = localDate(10, 0);
    expect(formatCountdown(new Date(now.getTime() + 30_000), now)).toBe("即将开始");
    expect(formatCountdown(new Date(now.getTime() + 30 * 60_000), now)).toBe("30 分钟后");
    expect(formatCountdown(new Date(now.getTime() + 125 * 60_000), now)).toBe("2 小时 5 分钟后");
    expect(formatCountdown(new Date(now.getTime() + 50 * 3_600_000), now)).toBe("2 天 2 小时后");
  });

  it("computes days until date", () => {
    expect(daysUntilDate("2026-12-18", localDate(22))).toBe(2);
    expect(daysUntilDate("2026-12-16", localDate(1))).toBe(0);
    expect(daysUntilDate("2026-12-15", localDate(1))).toBe(-1);
  });

  it("parses deadline formats", () => {
    expect(deadlineInfo("18:00", localDate(17, 59))?.overdue).toBe(false);
    expect(deadlineInfo("18:00", localDate(18, 1))?.overdue).toBe(true);
    expect(deadlineInfo("2026-12-18", localDate(23))?.overdue).toBe(false);
    expect(deadlineInfo("2026-12-15", localDate(1))?.overdue).toBe(true);
    expect(deadlineInfo("2026-12-18", localDate(1))?.label).toBe("12-18");
    expect(deadlineInfo(null)).toBeNull();
  });

  it("formats timer values", () => {
    expect(formatTimer(1500)).toBe("25:00");
    expect(formatTimer(0)).toBe("00:00");
    expect(formatTimer(3599)).toBe("59:59");
    expect(formatTimer(7200)).toBe("120:00");
  });

  it("detects overnight sleep windows", () => {
    expect(isSleepWindow(23, 23, 7)).toBe(true);
    expect(isSleepWindow(0, 23, 7)).toBe(true);
    expect(isSleepWindow(6, 23, 7)).toBe(true);
    expect(isSleepWindow(7, 23, 7)).toBe(false);
    expect(isSleepWindow(12, 23, 7)).toBe(false);
    expect(isSleepWindow(12, 12, 12)).toBe(false);
    expect(isSleepWindow(13, 12, 18)).toBe(true);
    expect(isSleepWindow(18, 12, 18)).toBe(false);
  });
});
