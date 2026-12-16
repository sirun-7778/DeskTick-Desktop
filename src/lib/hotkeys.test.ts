import { describe, expect, it } from "vitest";
import { matchesHotkeyEvent, parseHotkey } from "./hotkeys";

describe("hotkeys", () => {
  it("parses accelerators", () => {
    expect(parseHotkey("Alt+F")).toEqual({
      alt: true,
      ctrl: false,
      shift: false,
      meta: false,
      key: "f",
    });
    expect(parseHotkey("Ctrl+Shift+K")).toEqual({
      alt: false,
      ctrl: true,
      shift: true,
      meta: false,
      key: "k",
    });
    expect(parseHotkey("Alt+Up")?.key).toBe("arrowup");
    expect(parseHotkey("Command+Down")?.meta).toBe(true);
    expect(parseHotkey("Foo+A")).toBeNull();
    expect(parseHotkey("")).toBeNull();
  });

  it("matches keyboard events", () => {
    const event = new KeyboardEvent("keydown", { key: "F", altKey: true });
    expect(matchesHotkeyEvent(event, "Alt+F")).toBe(true);
    expect(matchesHotkeyEvent(event, "Ctrl+F")).toBe(false);
    const up = new KeyboardEvent("keydown", { key: "ArrowUp", altKey: true });
    expect(matchesHotkeyEvent(up, "Alt+Up")).toBe(true);
    expect(matchesHotkeyEvent(up, "Alt+Down")).toBe(false);
  });
});
