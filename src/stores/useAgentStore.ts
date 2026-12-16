import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type {
  AgentState,
  AgentUpdateEvent,
  LayoutPresetId,
  Snapshot,
  ThemeId,
  UiOverride,
} from "@/types/protocol";
import { defaultAgentState } from "@/lib/defaults";
import { useBoardStore } from "./useBoardStore";

/**
 * Agent 状态与受控 UI 覆盖。
 * 生效值 = ui_override ?? 用户配置；覆盖不写入 config.json。
 */
export const useAgentStore = defineStore("agent", () => {
  const agent = ref<AgentState>(defaultAgentState());
  const uiOverride = ref<UiOverride | null>(null);
  const lastEventAt = ref<string | null>(null);
  const board = useBoardStore();

  const isActive = computed(() => agent.value.status !== "idle");
  const effectiveTheme = computed<ThemeId>(
    () => uiOverride.value?.theme ?? board.config.theme,
  );
  const effectiveLayout = computed<LayoutPresetId>(
    () => uiOverride.value?.layoutPreset ?? board.config.layoutPreset,
  );
  const effectiveAccentColor = computed<string | null>(
    () => uiOverride.value?.accentColor ?? board.config.accentColorOverride ?? null,
  );

  function applySnapshot(snapshot: Pick<Snapshot, "agent" | "uiOverride">): void {
    agent.value = snapshot.agent;
    uiOverride.value = snapshot.uiOverride;
  }

  function applyEvent(event: AgentUpdateEvent): void {
    agent.value = event.agent;
    uiOverride.value = event.uiOverride;
    lastEventAt.value = event.at;
  }

  return {
    agent,
    uiOverride,
    lastEventAt,
    isActive,
    effectiveTheme,
    effectiveLayout,
    effectiveAccentColor,
    applySnapshot,
    applyEvent,
  };
});
