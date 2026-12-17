import { describe, expect, it } from "vitest";
import type { ScheduleItem } from "@/types/protocol";
import {
  buildScheduleEntries,
  buildToday,
  dateGroupLabel,
  filterScheduleEntries,
  filterOptionsForMode,
  sourceKeyFromName,
} from "./schedule";

function item(
  id: string,
  title: string,
  start: Date,
  end: Date,
  sourceKey: ScheduleItem["sourceKey"] = "personal",
): ScheduleItem {
  return {
    id,
    title,
    locationOrLink: "会议室",
    startTime: start.toISOString(),
    endTime: end.toISOString(),
    sourceName: "测试来源",
    sourceKey,
    isAllDay: false,
    status: "upcoming",
  };
}

describe("schedule helpers", () => {
  it("groups dates as 今天 / 明天 / 本周 / 下周 / 月日", () => {
    const now = new Date(2026, 11, 17, 12, 0, 0);
    expect(dateGroupLabel(new Date(2026, 11, 17, 9, 0), now)).toBe("今天");
    expect(dateGroupLabel(new Date(2026, 11, 18, 9, 0), now)).toBe("明天");
    expect(dateGroupLabel(new Date(2026, 11, 19, 9, 0), now)).toBe("周六");
    expect(dateGroupLabel(new Date(2026, 11, 21, 9, 0), now)).toBe("下周一");
    expect(dateGroupLabel(new Date(2026, 11, 28, 9, 0), now)).toBe("12月28日 周一");
  });

  it("maps source keys and filters all schedules", () => {
    const now = new Date(2026, 11, 17, 12, 0, 0);
    const entries = buildScheduleEntries(
      [
        item("a", "会议", new Date(2026, 11, 17, 14, 0), new Date(2026, 11, 17, 15, 0), "wecom"),
        item("b", "课表", new Date(2026, 11, 18, 8, 0), new Date(2026, 11, 18, 9, 0), "personal"),
      ],
      now,
    );
    expect(entries[0].card.start).toBe("14:00");
    expect(entries[0].card.group).toBe("今天");
    expect(entries[1].card.group).toBe("明天");
    expect(filterScheduleEntries(entries, "wecom").map((entry) => entry.item.id)).toEqual(["a"]);
    expect(sourceKeyFromName("企业微信日程")).toBe("wecom");
    expect(sourceKeyFromName("飞书日历")).toBe("feishu");
    expect(sourceKeyFromName("钉钉日历")).toBe("dingtalk");
    expect(sourceKeyFromName("滴答清单")).toBe("dida");
    expect(sourceKeyFromName("个人课表")).toBe("personal");
  });

  it("only shows the personal / timetable filter in student mode", () => {
    expect(filterOptionsForMode("work").map((option) => option.key)).toEqual([
      "all",
      "wecom",
      "feishu",
      "dingtalk",
      "dida",
    ]);
    expect(filterOptionsForMode("student").map((option) => option.key)).toEqual([
      "all",
      "wecom",
      "feishu",
      "dingtalk",
      "dida",
      "personal",
    ]);
  });

  it("computes today's done / active / upcoming progress and badges", () => {
    const now = new Date(2026, 11, 17, 12, 0, 0);
    const entries = buildScheduleEntries(
      [
        item("done", "已结束", new Date(2026, 11, 17, 9, 0), new Date(2026, 11, 17, 10, 0)),
        item("active", "进行中", new Date(2026, 11, 17, 11, 45), new Date(2026, 11, 17, 12, 25)),
        item("next", "即将开始", new Date(2026, 11, 17, 12, 30), new Date(2026, 11, 17, 13, 0)),
        item("future", "明天", new Date(2026, 11, 18, 9, 0), new Date(2026, 11, 18, 10, 0)),
      ],
      now,
    );
    const today = buildToday(entries, now);
    expect(today.list.map((entry) => entry.status)).toEqual(["done", "active", "upcoming"]);
    expect(today.remainingCount).toBe(2);
    expect(today.nextBadgeText).toBe("距下场 30m");
    const active = today.list[1];
    expect(active.progress).toBe(38);
    expect(active.remainMin).toBe(25);
    expect(today.list[2].diffText).toBe("30m 后");
    expect(today.isAllDone).toBe(false);
  });

  it("reports a completed day and uses in-progress badge only when no upcoming remains", () => {
    const now = new Date(2026, 11, 17, 15, 0, 0);
    const doneDay = buildToday(
      buildScheduleEntries(
        [item("done", "早会", new Date(2026, 11, 17, 9, 0), new Date(2026, 11, 17, 10, 0))],
        now,
      ),
      now,
    );
    expect(doneDay.isAllDone).toBe(true);
    expect(doneDay.nextBadgeText).toBe("今日已收尾");
    const activeOnly = buildToday(
      buildScheduleEntries(
        [item("active", "项目", new Date(2026, 11, 17, 14, 30), new Date(2026, 11, 17, 16, 0))],
        now,
      ),
      now,
    );
    expect(activeOnly.nextBadgeText).toBe("正在进行");
  });
});
