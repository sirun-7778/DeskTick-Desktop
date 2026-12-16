<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import LeftPane from "@/components/LeftPane.vue";
import CenterPane from "@/components/CenterPane.vue";
import RightPane from "@/components/RightPane.vue";
import FocusOverlay from "@/components/FocusOverlay.vue";
import SettingsModal from "@/components/SettingsModal.vue";
import AntiBurnOverlay from "@/components/AntiBurnOverlay.vue";
import { useBoardStore } from "@/stores/useBoardStore";
import { useAgentStore } from "@/stores/useAgentStore";
import { useFocusStore } from "@/stores/useFocusStore";
import type {
  AgentUpdateEvent,
  AppConfig,
  CalendarSyncResult,
  FocusStartEvent,
  TodoSyncResult,
  WeatherSnapshot,
} from "@/types/protocol";
import { EVENTS, isDesktop, onEvent } from "@/lib/api";
import { matchesHotkeyEvent } from "@/lib/hotkeys";

const board = useBoardStore();
const agent = useAgentStore();
const focus = useFocusStore();

const settingsOpen = ref(false);
const viewport = ref<HTMLElement | null>(null);
const scale = ref(1);
const pixelOffset = ref({ x: 0, y: 0 });

const unlisteners: UnlistenFn[] = [];
let resizeObserver: ResizeObserver | null = null;
let shiftTimer: number | undefined;
let shiftIndex = 0;

const stageTheme = computed(() => agent.effectiveTheme);
const layout = computed(() => agent.effectiveLayout);

const accentStyle = computed<Record<string, string>>(() => {
  const style: Record<string, string> = {};
  const color = agent.effectiveAccentColor;
  if (color && /^#[0-9a-fA-F]{6}$/.test(color)) {
    style["--accent-primary"] = color;
  }
  return style;
});

const scalerStyle = computed(() => ({
  transform: `translate(-50%, -50%) scale(${scale.value}) translate(${pixelOffset.value.x}px, ${pixelOffset.value.y}px)`,
}));

function computeScale(): void {
  const element = viewport.value;
  let width = element?.clientWidth ?? 0;
  let height = element?.clientHeight ?? 0;
  if (!width || !height) {
    width = window.innerWidth;
    height = window.innerHeight;
  }
  if (!width || !height) {
    scale.value = 1;
    return;
  }
  scale.value = Math.min(width / 1280, height / 480);
}

function buildOffsets(maxOffset: number): Array<{ x: number; y: number }> {
  const value = Math.max(0, Math.round(maxOffset));
  if (value === 0) return [{ x: 0, y: 0 }];
  return [
    { x: 0, y: 0 },
    { x: value, y: 0 },
    { x: value, y: value },
    { x: 0, y: value },
    { x: -value, y: value },
    { x: -value, y: 0 },
    { x: -value, y: -value },
    { x: 0, y: -value },
  ];
}

function restartPixelShift(): void {
  if (shiftTimer !== undefined) {
    window.clearInterval(shiftTimer);
    shiftTimer = undefined;
  }
  const config = board.config.pixelShift;
  const offsets = buildOffsets(config.maxOffsetPx);
  shiftIndex = 0;
  pixelOffset.value = offsets[0];
  if (!config.enabled || offsets.length <= 1) return;
  const period = Math.max(1, config.intervalMinutes) * 60_000;
  shiftTimer = window.setInterval(() => {
    shiftIndex = (shiftIndex + 1) % offsets.length;
    pixelOffset.value = offsets[shiftIndex];
  }, period);
}

watch(
  () =>
    [
      board.config.pixelShift.enabled,
      board.config.pixelShift.intervalMinutes,
      board.config.pixelShift.maxOffsetPx,
    ] as const,
  restartPixelShift,
  { immediate: true },
);

function toggleFocus(): void {
  if (settingsOpen.value) return;
  if (focus.isOpen) {
    focus.close();
  } else {
    focus.open();
  }
}

function togglePin(): void {
  if (settingsOpen.value || focus.isOpen) return;
  board.toggleSelectedPin();
}

function selectPrev(): void {
  if (settingsOpen.value || focus.isOpen) return;
  board.selectPrev();
}

function selectNext(): void {
  if (settingsOpen.value || focus.isOpen) return;
  board.selectNext();
}

function openSettings(): void {
  settingsOpen.value = true;
}

function isTypingTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target.closest("input, textarea, select, [contenteditable='true']") !== null
  );
}

function onKeydown(event: KeyboardEvent): void {
  if (settingsOpen.value) return;
  if (isTypingTarget(event.target)) return;
  const hotkeys = board.config.hotkeys;

  if (focus.isOpen) {
    // 聚焦页自己处理 Space / 方向键；浏览器预览时仍需本地 Alt+F 退出。
    if (!isDesktop && matchesHotkeyEvent(event, hotkeys.toggleFocus)) {
      event.preventDefault();
      toggleFocus();
    }
    return;
  }

  if (matchesHotkeyEvent(event, hotkeys.selectPrev)) {
    event.preventDefault();
    selectPrev();
    return;
  }
  if (matchesHotkeyEvent(event, hotkeys.selectNext)) {
    event.preventDefault();
    selectNext();
    return;
  }
  if (!isDesktop) {
    if (matchesHotkeyEvent(event, hotkeys.toggleFocus)) {
      event.preventDefault();
      toggleFocus();
      return;
    }
    if (matchesHotkeyEvent(event, hotkeys.togglePin)) {
      event.preventDefault();
      togglePin();
    }
  }
}

async function registerListeners(): Promise<void> {
  unlisteners.push(
    await onEvent<AgentUpdateEvent>(EVENTS.agentUpdated, (payload) =>
      agent.applyEvent(payload),
    ),
  );
  unlisteners.push(
    await onEvent<AppConfig>(EVENTS.configUpdated, (payload) =>
      board.setConfig(payload),
    ),
  );
  unlisteners.push(
    await onEvent<CalendarSyncResult>(EVENTS.scheduleUpdated, (payload) =>
      board.setScheduleResult(payload),
    ),
  );
  unlisteners.push(
    await onEvent<WeatherSnapshot | null>(EVENTS.weatherUpdated, (payload) =>
      board.setWeather(payload),
    ),
  );
  unlisteners.push(
    await onEvent<TodoSyncResult>(EVENTS.todoUpdated, (payload) =>
      board.applyTodoSyncResult(payload),
    ),
  );
  unlisteners.push(
    await onEvent<FocusStartEvent>(EVENTS.focusStart, (payload) => {
      settingsOpen.value = false;
      focus.open(payload.minutes, payload.autoStart);
    }),
  );
  unlisteners.push(
    await onEvent<null>(EVENTS.hotkeyToggleFocus, () => toggleFocus()),
  );
  unlisteners.push(
    await onEvent<null>(EVENTS.hotkeyTogglePin, () => togglePin()),
  );
  unlisteners.push(
    await onEvent<null>(EVENTS.hotkeySelectPrev, () => selectPrev()),
  );
  unlisteners.push(
    await onEvent<null>(EVENTS.hotkeySelectNext, () => selectNext()),
  );
  unlisteners.push(
    await onEvent<null>(EVENTS.trayOpenSettings, () => {
      settingsOpen.value = true;
    }),
  );
}

onMounted(async () => {
  computeScale();
  window.addEventListener("resize", computeScale);
  if (typeof ResizeObserver !== "undefined" && viewport.value) {
    resizeObserver = new ResizeObserver(computeScale);
    resizeObserver.observe(viewport.value);
  }
  window.addEventListener("keydown", onKeydown);

  await registerListeners();
  const snapshot = await board.init();
  if (snapshot) agent.applySnapshot(snapshot);
  // Catch up immediately on startup; the backend scheduler keeps it in sync afterwards.
  void board.syncTodoFeeds();
});

onUnmounted(() => {
  window.removeEventListener("resize", computeScale);
  window.removeEventListener("keydown", onKeydown);
  resizeObserver?.disconnect();
  if (shiftTimer !== undefined) window.clearInterval(shiftTimer);
  for (const unlisten of unlisteners) unlisten();
});
</script>

<template>
  <div class="desktick-stage" :data-theme="stageTheme" :style="accentStyle">
    <div ref="viewport" class="desktick-viewport">
      <div class="desktick-scaler" :style="scalerStyle">
        <div class="desktick-board" :data-layout="layout">
          <LeftPane />
          <CenterPane @open-settings="openSettings" />
          <RightPane v-if="layout !== 'focus_minimal'" />
        </div>
      </div>
    </div>

    <FocusOverlay v-if="focus.isOpen" :interactive="!settingsOpen" />
    <SettingsModal v-if="settingsOpen" @close="settingsOpen = false" />
    <AntiBurnOverlay />

    <div v-if="board.loadError" class="load-error" role="alert">
      加载失败：{{ board.loadError }}
    </div>
  </div>
</template>

<style scoped>
.desktick-viewport {
  position: absolute;
  inset: 0;
  overflow: hidden;
}

.desktick-scaler {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 1280px;
  height: 480px;
  transform-origin: center center;
  will-change: transform;
}

.desktick-board {
  display: grid;
  width: 1280px;
  height: 480px;
}

.desktick-board[data-layout="standard_3col"] {
  grid-template-columns: 340px 500px 440px;
}

.desktick-board[data-layout="agent_wide"] {
  grid-template-columns: 300px 640px 340px;
}

.desktick-board[data-layout="focus_minimal"] {
  grid-template-columns: 300px 980px;
}

.load-error {
  position: fixed;
  top: 10px;
  left: 50%;
  z-index: 75;
  max-width: 70vw;
  padding: 8px 14px;
  border: 1px solid rgba(239, 68, 68, 0.5);
  border-radius: 10px;
  background: rgba(20, 6, 6, 0.92);
  color: #fca5a5;
  font-size: 11.5px;
  transform: translateX(-50%);
}
</style>
