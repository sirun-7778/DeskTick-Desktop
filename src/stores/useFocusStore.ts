import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { FocusState, FocusStatus } from "@/types/protocol";
import * as api from "@/lib/api";

const DEFAULT_MINUTES = 25;
const MIN_MINUTES = 1;
const MAX_MINUTES = 120;

function clampMinutes(minutes: number): number {
  return Math.min(MAX_MINUTES, Math.max(MIN_MINUTES, Math.round(minutes)));
}

/**
 * 聚焦倒计时状态机：IDLE / RUNNING / PAUSED / FINISHED。
 * 计时器由 FocusOverlay 组件驱动（每秒调用 tick），store 保持纯状态，便于测试。
 */
export const useFocusStore = defineStore("focus", () => {
  const status = ref<FocusStatus>("IDLE");
  const durationMinutes = ref(DEFAULT_MINUTES);
  const remainingSeconds = ref(DEFAULT_MINUTES * 60);
  const isOpen = ref(false);

  const totalSeconds = computed(() => durationMinutes.value * 60);
  const state = computed<FocusState>(() => ({
    status: status.value,
    durationMinutes: durationMinutes.value,
    remainingSeconds: remainingSeconds.value,
  }));
  const canAdjust = computed(
    () => status.value === "IDLE" || status.value === "PAUSED",
  );

  function syncToBackend(): void {
    void api.setFocusState(state.value).catch(() => {
      /* 后端同步失败不影响本地计时 */
    });
  }

  /** 打开聚焦页。默认进入 IDLE 的 25 分钟；autoStart 用于 MCP 触发的会话。 */
  function open(minutes: number = DEFAULT_MINUTES, autoStart = false): void {
    const next = clampMinutes(minutes);
    durationMinutes.value = next;
    remainingSeconds.value = next * 60;
    status.value = "IDLE";
    isOpen.value = true;
    if (autoStart) status.value = "RUNNING";
    syncToBackend();
  }

  /** 退出并重置计时器。 */
  function close(): void {
    isOpen.value = false;
    status.value = "IDLE";
    durationMinutes.value = DEFAULT_MINUTES;
    remainingSeconds.value = DEFAULT_MINUTES * 60;
    syncToBackend();
  }

  function reset(): void {
    status.value = "IDLE";
    remainingSeconds.value = totalSeconds.value;
    syncToBackend();
  }

  /** 仅 IDLE/PAUSED 可调时；deltaMinutes 可为负数。 */
  function adjust(deltaMinutes: number): void {
    if (!canAdjust.value) return;
    durationMinutes.value = clampMinutes(durationMinutes.value + deltaMinutes);
    remainingSeconds.value = durationMinutes.value * 60;
    syncToBackend();
  }

  function adjustByStep(direction: -1 | 1, bigStep = false): void {
    adjust(direction * (bigStep ? 5 : 1));
  }

  function toggle(): void {
    if (!isOpen.value) return;
    if (status.value === "RUNNING") {
      status.value = "PAUSED";
      syncToBackend();
      return;
    }
    if (status.value === "IDLE" || status.value === "PAUSED") {
      status.value = "RUNNING";
      syncToBackend();
      return;
    }
    // FINISHED：按 Space/点击相当于重置当前时长
    reset();
  }

  /** 由界面每秒调用；只有 RUNNING 状态才递减。 */
  function tick(): void {
    if (status.value !== "RUNNING") return;
    if (remainingSeconds.value > 0) remainingSeconds.value -= 1;
    if (remainingSeconds.value <= 0) {
      remainingSeconds.value = 0;
      status.value = "FINISHED";
      syncToBackend();
      return;
    }
    if (remainingSeconds.value % 5 === 0) syncToBackend();
  }

  return {
    status,
    durationMinutes,
    remainingSeconds,
    isOpen,
    totalSeconds,
    state,
    canAdjust,
    open,
    close,
    reset,
    adjust,
    adjustByStep,
    toggle,
    tick,
  };
});
