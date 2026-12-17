import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useBoardStore } from "./useBoardStore";

describe("useBoardStore", () => {
  beforeEach(() => {
    localStorage.clear();
    setActivePinia(createPinia());
  });

  it("loads mock config and snapshot outside Tauri", async () => {
    const board = useBoardStore();
    const snapshot = await board.init();
    expect(snapshot).not.toBeNull();
    expect(board.config.mode).toBe("work");
    expect(board.config.skin).toBe("eink");
    expect(board.schedule.items.length).toBeGreaterThan(0);
    expect(board.schedule.items[0].sourceKey).toBeTruthy();
    expect(board.weather?.hourlyTemperature?.length).toBe(5);
    expect(board.weather?.airQuality).toBe(38);
  });

  it("switches between work and student and persists the mode", async () => {
    const board = useBoardStore();
    await board.setMode("student");
    expect(board.config.mode).toBe("student");
    await board.setMode("work");
    expect(board.config.mode).toBe("work");
  });

  it("migrates a legacy browser preview study mode to student", async () => {
    localStorage.setItem("desktick.mock.config.v1", JSON.stringify({ mode: "study" }));
    const board = useBoardStore();
    await board.init();
    expect(board.config.mode).toBe("student");
  });

  it("syncs calendars and weather", async () => {
    const board = useBoardStore();
    const schedule = await board.syncCalendars();
    expect(schedule.items.length).toBeGreaterThan(0);
    const weather = await board.syncWeather();
    expect(weather?.description).toBeTruthy();
    expect(board.weather?.temperatureC).toBe(weather?.temperatureC);
  });
});
