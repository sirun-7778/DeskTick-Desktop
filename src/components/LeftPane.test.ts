import { beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import LeftPane from "./LeftPane.vue";
import { useBoardStore } from "@/stores/useBoardStore";
import { useAgentStore } from "@/stores/useAgentStore";
import { defaultAgentState } from "@/lib/defaults";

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

  it("shows the pet mood in agent mode", () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const agent = useAgentStore();
    board.setConfig({ ...board.config, mode: "agent" });
    agent.applyEvent({
      agent: { ...defaultAgentState(), status: "waiting_approval", petMood: "alert" },
      uiOverride: null,
      at: "2026-12-16T12:00:00Z",
    });

    const wrapper = mount(LeftPane, { global: { plugins: [pinia] } });
    expect(wrapper.find(".pet-img").exists()).toBe(true);
    expect(wrapper.text()).toContain("等你确认");
    expect(wrapper.text()).toContain("等待确认");
    wrapper.unmount();
  });
});
