import { beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import CenterPane from "./CenterPane.vue";
import { useBoardStore } from "@/stores/useBoardStore";
import { useAgentStore } from "@/stores/useAgentStore";
import { defaultAgentState } from "@/lib/defaults";

describe("CenterPane", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("shows the agent task card and progress", () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const agent = useAgentStore();
    board.setConfig({ ...board.config, mode: "agent" });
    agent.applyEvent({
      agent: {
        ...defaultAgentState(),
        status: "working",
        taskTitle: "解析 CalDAV 日历",
        progress: 42,
        petMood: "typing",
      },
      uiOverride: null,
      at: "2026-12-16T12:00:00Z",
    });

    const wrapper = mount(CenterPane, { global: { plugins: [pinia] } });
    expect(wrapper.text()).toContain("解析 CalDAV 日历");
    expect(wrapper.text()).toContain("42%");
    expect(wrapper.find(".agent-card.working").exists()).toBe(true);
    wrapper.unmount();
  });

  it("emits open-settings from the settings button", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useBoardStore();
    const wrapper = mount(CenterPane, { global: { plugins: [pinia] } });
    const buttons = wrapper.findAll("button");
    await buttons[buttons.length - 1].trigger("click");
    expect(wrapper.emitted("open-settings")).toHaveLength(1);
    wrapper.unmount();
  });
});
