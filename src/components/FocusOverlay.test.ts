import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { createPinia, setActivePinia } from "pinia";
import FocusOverlay from "./FocusOverlay.vue";
import { useFocusStore } from "@/stores/useFocusStore";
import { formatTimer } from "@/lib/time";

describe("FocusOverlay", () => {
  it("handles keyboard controls and closes on Escape", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const focus = useFocusStore();
    focus.open(25);
    const wrapper = mount(FocusOverlay, {
      global: { plugins: [pinia] },
      props: { interactive: true },
    });
    await nextTick();
    expect(wrapper.text()).toContain(formatTimer(25 * 60));

    window.dispatchEvent(new KeyboardEvent("keydown", { key: " " }));
    await nextTick();
    expect(focus.status).toBe("RUNNING");

    // 运行中禁止调时
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true }));
    expect(focus.durationMinutes).toBe(25);

    window.dispatchEvent(new KeyboardEvent("keydown", { key: " " }));
    await nextTick();
    expect(focus.status).toBe("PAUSED");

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true }));
    await nextTick();
    expect(focus.durationMinutes).toBe(30);

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await nextTick();
    expect(focus.isOpen).toBe(false);
    wrapper.unmount();
  });

  it("ignores keyboard input when suspended behind settings", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const focus = useFocusStore();
    focus.open(25);
    const wrapper = mount(FocusOverlay, {
      global: { plugins: [pinia] },
      props: { interactive: false },
    });
    await nextTick();

    window.dispatchEvent(new KeyboardEvent("keydown", { key: " " }));
    await nextTick();
    expect(focus.status).toBe("IDLE");
    expect(focus.isOpen).toBe(true);
    wrapper.unmount();
  });
});
