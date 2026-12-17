import { beforeEach, describe, expect, it } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import SettingsModal from "./SettingsModal.vue";
import { useBoardStore } from "@/stores/useBoardStore";

describe("SettingsModal", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("only offers work and student modes and removed obsolete sections", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useBoardStore();
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    const modeSelect = wrapper.find('[data-testid="settings-mode"]');
    const values = modeSelect.findAll("option").map((option) => option.attributes("value"));
    expect(values).toEqual(["work", "student"]);
    const skinSelect = wrapper.find('[data-testid="settings-skin"]');
    expect(skinSelect.findAll("option").map((option) => option.attributes("value"))).toEqual([
      "eink",
      "braun",
      "cyber",
      "qinghua",
      "peach",
      "bamboo",
    ]);
    const text = wrapper.text();
    expect(text).not.toContain("Agent");
    expect(text).not.toContain("待办自动同步");
    expect(text).not.toContain("快捷键");
    expect(text).not.toContain("夜间休眠");
    expect(text).not.toContain("目标倒计时");
    expect(text).not.toContain("本地 HTTP 端口");
    wrapper.unmount();
  });

  it("saves the selected UI skin", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    await wrapper.find('[data-testid="settings-skin"]').setValue("qinghua");
    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(wrapper.find(".notice.error").exists()).toBe(false);
    expect(board.config.skin).toBe("qinghua");
    wrapper.unmount();
  });

  it("opens the guided calendar connection wizard", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useBoardStore();
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    const connect = wrapper.findAll("button").find((button) => button.text().includes("连接日历"));
    expect(connect).toBeTruthy();
    await connect!.trigger("click");

    expect(wrapper.find('[aria-label="连接日历"]').exists()).toBe(true);
    expect(wrapper.findAll(".provider-card").length).toBe(6);
    expect(wrapper.text()).toContain("滴答清单");
    wrapper.unmount();
  });

  it("resolves city coordinates through Open-Meteo geocoding and saves", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    const city = wrapper.find('[data-testid="settings-city"]');
    await city.setValue("威海");
    await city.trigger("change");
    await flushPromises();

    expect(wrapper.text()).toContain("已填入：威海");
    expect(
      Number((wrapper.find('[data-testid="settings-latitude"]').element as HTMLInputElement).value),
    ).toBeCloseTo(37.5091, 4);
    expect(
      Number((wrapper.find('[data-testid="settings-longitude"]').element as HTMLInputElement).value),
    ).toBeCloseTo(122.1136, 4);

    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();
    expect(board.config.weather.cityName).toBe("威海");
    expect(board.config.weather.latitude).toBeCloseTo(37.5091, 4);
    wrapper.unmount();
  });

  it("normalizes migrated Exchange server URLs so settings can save", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    board.setConfig({
      ...board.config,
      calendars: [
        {
          id: "wecom",
          name: "企业微信日程",
          type: "exchange",
          url: "wecom.work",
          username: "user@example.wecom.work",
          password: "secret",
          sourceKey: "wecom",
          enabled: true,
          syncIntervalMinutes: 10,
        },
      ],
    });
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(wrapper.find(".notice.error").exists()).toBe(false);
    expect(wrapper.emitted("close")).toHaveLength(1);
    expect(board.config.calendars[0].url).toBe("https://wecom.work");
    wrapper.unmount();
  });

  it("shows the calendar source colour selector without opening edit, and saves it", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    board.setConfig({
      ...board.config,
      calendars: [
        {
          id: "wecom",
          name: "企业微信日程",
          type: "exchange",
          url: "https://wecom.work",
          username: "user@example.wecom.work",
          password: "secret",
          sourceKey: "wecom",
          enabled: true,
          syncIntervalMinutes: 10,
        },
      ],
    });
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    const colorSelect = wrapper.find('[data-testid="settings-source-key"]');
    expect(colorSelect.exists()).toBe(true);
    expect(colorSelect.findAll("option").map((option) => option.attributes("value"))).toEqual([
      "wecom",
      "feishu",
      "dingtalk",
      "dida",
      "personal",
    ]);

    await colorSelect.setValue("dida");
    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(wrapper.find(".notice.error").exists()).toBe(false);
    expect(wrapper.emitted("close")).toHaveLength(1);
    expect(board.config.calendars[0].sourceKey).toBe("dida");
    wrapper.unmount();
  });
});
