import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useFocusStore } from "./useFocusStore";

describe("useFocusStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it("starts idle with 25 minutes", () => {
    const focus = useFocusStore();
    expect(focus.status).toBe("IDLE");
    expect(focus.isOpen).toBe(false);
    expect(focus.durationMinutes).toBe(25);
    expect(focus.remainingSeconds).toBe(1500);
    expect(focus.canAdjust).toBe(true);
  });

  it("opens in IDLE and clamps adjustments to 1..120", () => {
    const focus = useFocusStore();
    focus.open();
    expect(focus.isOpen).toBe(true);
    expect(focus.status).toBe("IDLE");
    focus.adjustByStep(-1);
    expect(focus.durationMinutes).toBe(24);
    expect(focus.remainingSeconds).toBe(1440);
    focus.adjustByStep(1, true);
    expect(focus.durationMinutes).toBe(29);
    focus.adjust(500);
    expect(focus.durationMinutes).toBe(120);
    focus.adjust(-500);
    expect(focus.durationMinutes).toBe(1);
  });

  it("locks adjustment while running or finished", () => {
    const focus = useFocusStore();
    focus.open(10);
    focus.toggle();
    expect(focus.status).toBe("RUNNING");
    expect(focus.canAdjust).toBe(false);
    focus.adjust(20);
    expect(focus.durationMinutes).toBe(10);

    focus.toggle();
    expect(focus.status).toBe("PAUSED");
    focus.adjust(1);
    expect(focus.durationMinutes).toBe(11);
  });

  it("counts down and finishes", () => {
    const focus = useFocusStore();
    focus.open(1);
    focus.toggle();
    for (let index = 0; index < 59; index += 1) focus.tick();
    expect(focus.remainingSeconds).toBe(1);
    expect(focus.status).toBe("RUNNING");
    focus.tick();
    expect(focus.remainingSeconds).toBe(0);
    expect(focus.status).toBe("FINISHED");
    focus.adjust(5);
    expect(focus.durationMinutes).toBe(1);
  });

  it("supports auto start and resets on close", () => {
    const focus = useFocusStore();
    focus.open(40, true);
    expect(focus.status).toBe("RUNNING");
    expect(focus.durationMinutes).toBe(40);
    focus.close();
    expect(focus.isOpen).toBe(false);
    expect(focus.status).toBe("IDLE");
    expect(focus.durationMinutes).toBe(25);
    expect(focus.remainingSeconds).toBe(1500);
  });

  it("reset keeps duration and returns to IDLE", () => {
    const focus = useFocusStore();
    focus.open(15, true);
    focus.tick();
    focus.reset();
    expect(focus.status).toBe("IDLE");
    expect(focus.durationMinutes).toBe(15);
    expect(focus.remainingSeconds).toBe(900);
  });
});
