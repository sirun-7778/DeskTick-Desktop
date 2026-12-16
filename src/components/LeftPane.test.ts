import { beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import LeftPane from "./LeftPane.vue";
import { useBoardStore } from "@/stores/useBoardStore";

describe("LeftPane", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("renders weather and the next meeting in work mode", () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    board.setConfig({ ...board.config, mode: "work" });
    const start = new Date(Date.now() + 2 * 3_600_000);
    const end = new Date(start.getTime() + 3_600_000);
    board.setScheduleResult({
      items: [
        {
          id: "next",
          title: "设计评审",
          startTime: start.toISOString(),
          endTime: end.toISOString(),
          sourceName: "测试日历",
          isAllDay: false,
          status: "upcoming",
        },
      ],
      errors: [],
      fromCache: false,
      updatedAt: new Date().toISOString(),
    });
    board.setWeather({
      temperatureC: 21.2,
      tempMinC: 18,
      tempMaxC: 25,
      weatherCode: 0,
      description: "晴",
      updatedAt: new Date().toISOString(),
      fromCache: false,
    });

    const wrapper = mount(LeftPane, { global: { plugins: [pinia] } });
    const text = wrapper.text();
    expect(text).toContain("21°");
    expect(text).toContain("晴");
    expect(text).toContain("下一场会议");
    expect(text).toContain("设计评审");
    expect(wrapper.find(".slot-big").text()).toContain("后");
    wrapper.unmount();
  });

  it("shows the exam countdown in study mode without any agent pet slot", () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const targetDate = new Date(Date.now() + 5 * 86_400_000).toISOString().slice(0, 10);
    board.setConfig({
      ...board.config,
      mode: "study",
      examOrMilestoneTitle: "期末考试",
      examOrMilestoneDate: targetDate,
    });

    const wrapper = mount(LeftPane, { global: { plugins: [pinia] } });
    expect(wrapper.text()).toContain("目标倒计时");
    expect(wrapper.text()).toContain("期末考试");
    expect(wrapper.find(".pet-card").exists()).toBe(false);
    wrapper.unmount();
  });
});
