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
