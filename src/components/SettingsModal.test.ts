import { beforeEach, describe, expect, it } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import SettingsModal from "./SettingsModal.vue";
import { useBoardStore } from "@/stores/useBoardStore";

describe("SettingsModal", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("validates and saves the local HTTP port", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    const port = wrapper.find('[data-testid="settings-port"]');
    await port.setValue("80");
    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(wrapper.find(".notice.error").text()).toContain("端口");
    expect(wrapper.emitted("close")).toBeUndefined();
    expect(board.config.localHttpPort).toBe(18480);

    await port.setValue("19001");
    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(board.config.localHttpPort).toBe(19001);
    expect(wrapper.emitted("close")).toHaveLength(1);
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

  it("resolves city coordinates through Open-Meteo geocoding", async () => {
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

  it("normalizes migrated Exchange server URLs so the settings can save", async () => {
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
          enabled: true,
          syncIntervalMinutes: 10,
        },
      ],
    });
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    await wrapper.find('[data-testid="settings-port"]').setValue("19002");
    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(wrapper.find(".notice.error").exists()).toBe(false);
    expect(wrapper.emitted("close")).toHaveLength(1);
    expect(board.config.calendars[0].url).toBe("https://wecom.work");
    wrapper.unmount();
  });

  it("rejects malformed hotkeys", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useBoardStore();
    const wrapper = mount(SettingsModal, { global: { plugins: [pinia] } });
    await flushPromises();

    const hotkeyInputs = wrapper.findAll('input[placeholder="Alt+F"]');
    expect(hotkeyInputs.length).toBe(1);
    await hotkeyInputs[0].setValue("Foo+F");
    await wrapper.find('[data-testid="settings-save"]').trigger("click");
    await flushPromises();

    expect(wrapper.find(".notice.error").text()).toContain("快捷键");
    expect(wrapper.emitted("close")).toBeUndefined();
    wrapper.unmount();
  });
});
