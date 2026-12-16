import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { defaultAgentState } from "@/lib/defaults";
import { useAgentStore } from "./useAgentStore";
import { useBoardStore } from "./useBoardStore";

describe("useAgentStore", () => {
  beforeEach(() => {
    localStorage.clear();
    setActivePinia(createPinia());
  });

  it("uses agent override before user config", () => {
    const board = useBoardStore();
    const agent = useAgentStore();
    board.setConfig({
      ...board.config,
      theme: "braun",
      layoutPreset: "agent_wide",
      accentColorOverride: "#112233",
    });
    expect(agent.effectiveTheme).toBe("braun");
    expect(agent.effectiveLayout).toBe("agent_wide");
    expect(agent.effectiveAccentColor).toBe("#112233");

    agent.applyEvent({
      agent: { ...defaultAgentState(), status: "working" },
      uiOverride: { theme: "night-focus", accentColor: "#00e599" },
      at: "2026-12-16T12:00:00Z",
    });
    expect(agent.isActive).toBe(true);
    expect(agent.effectiveTheme).toBe("night-focus");
    expect(agent.effectiveAccentColor).toBe("#00e599");
    expect(agent.effectiveLayout).toBe("agent_wide");

    agent.applyEvent({
      agent: defaultAgentState(),
      uiOverride: null,
      at: "2026-12-16T12:01:00Z",
    });
    expect(agent.isActive).toBe(false);
    expect(agent.effectiveTheme).toBe("braun");
    expect(agent.effectiveAccentColor).toBe("#112233");
    expect(agent.lastEventAt).toBe("2026-12-16T12:01:00Z");
  });
});
