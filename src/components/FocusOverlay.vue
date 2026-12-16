<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import { useFocusStore } from "@/stores/useFocusStore";
import { formatTimer } from "@/lib/time";

const props = withDefaults(defineProps<{ interactive?: boolean }>(), {
  interactive: true,
});

const focus = useFocusStore();

const RADIUS = 146;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

let timer: number | undefined;
let wheelAccumulator = 0;

const formatted = computed(() => formatTimer(focus.remainingSeconds));

const dashOffset = computed(() => {
  const total = Math.max(focus.totalSeconds, 1);
  const ratio = Math.min(1, Math.max(0, focus.remainingSeconds / total));
  return CIRCUMFERENCE * (1 - ratio);
});

const statusCaption = computed(() => {
  switch (focus.status) {
    case "IDLE":
      return "准备开始";
    case "RUNNING":
      return "专注进行中";
    case "PAUSED":
      return "已暂停";
    case "FINISHED":
      return "时间到";
  }
});

const primaryLabel = computed(() => {
  switch (focus.status) {
    case "IDLE":
      return "开始";
    case "RUNNING":
      return "暂停";
    case "PAUSED":
      return "继续";
    case "FINISHED":
      return "重置";
  }
});

function isTextInput(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target.closest("input, textarea, select, [contenteditable='true']") !== null
  );
}

function onKeydown(event: KeyboardEvent): void {
  if (!props.interactive) return;
  if (event.key === "Escape") {
    event.preventDefault();
    focus.close();
    return;
  }
  if (isTextInput(event.target)) return;

  if (event.code === "Space" || event.key === " ") {
    event.preventDefault();
    focus.toggle();
    return;
  }
  if (event.key === "ArrowLeft") {
    event.preventDefault();
    focus.adjustByStep(-1, event.shiftKey);
    return;
  }
  if (event.key === "ArrowRight") {
    event.preventDefault();
    focus.adjustByStep(1, event.shiftKey);
  }
}

function onWheel(event: WheelEvent): void {
  if (!props.interactive || !focus.canAdjust) return;
  // 向下滚动减少分钟数，向上滚动增加分钟数；累积到阈值触发一次，避免触控板过度调时。
  wheelAccumulator += event.deltaY;
  while (Math.abs(wheelAccumulator) >= 50) {
    const sign = wheelAccumulator > 0 ? 1 : -1;
    focus.adjustByStep(sign > 0 ? -1 : 1, event.shiftKey);
    wheelAccumulator -= sign * 50;
  }
}

onMounted(() => {
  timer = window.setInterval(() => focus.tick(), 1000);
  window.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  if (timer !== undefined) window.clearInterval(timer);
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div
    class="focus-overlay"
    :class="focus.status.toLowerCase()"
    role="dialog"
    aria-modal="true"
    aria-label="聚焦倒计时"
    @wheel.prevent="onWheel"
  >
    <header class="focus-top">
      <span class="focus-eyebrow">FOCUS SESSION</span>
      <button
        class="icon-btn focus-close"
        type="button"
        title="退出（Esc）"
        aria-label="退出聚焦"
        @click="focus.close()"
      >
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <path d="M6 6l12 12M18 6L6 18" />
        </svg>
      </button>
    </header>

    <div class="focus-shell">
      <div class="focus-ring-wrap">
        <svg class="focus-ring" viewBox="0 0 320 320" aria-hidden="true">
          <circle class="ring-track" cx="160" cy="160" :r="RADIUS" />
          <circle
            class="ring-progress"
            cx="160"
            cy="160"
            :r="RADIUS"
            :stroke-dasharray="CIRCUMFERENCE"
            :stroke-dashoffset="dashOffset"
          />
        </svg>
        <button
          class="timer-core"
          type="button"
          :aria-label="`${primaryLabel}计时器`"
          @click="focus.toggle()"
        >
          <span class="timer-value mono">{{ formatted }}</span>
          <span class="timer-caption">{{ statusCaption }}</span>
        </button>
      </div>

      <div class="focus-controls">
        <button
          class="dial-btn"
          type="button"
          title="减少分钟（←；按住 Shift ±5）"
          aria-label="减少分钟"
          :disabled="!focus.canAdjust"
          @click="focus.adjustByStep(-1, $event.shiftKey)"
        >−</button>
        <button class="primary-btn" type="button" @click="focus.toggle()">
          {{ primaryLabel }}
        </button>
        <button
          class="dial-btn"
          type="button"
          title="增加分钟（→；按住 Shift ±5）"
          aria-label="增加分钟"
          :disabled="!focus.canAdjust"
          @click="focus.adjustByStep(1, $event.shiftKey)"
        >+</button>
      </div>

      <p v-if="focus.status === 'FINISHED'" class="finish-note">
        这一轮专注结束了，起身活动一下吧。
      </p>
      <p v-else class="focus-hint">
        Space 启停 · ← / → 调时（Shift ±5 分钟）· 滚轮调时 · Esc 退出
      </p>
    </div>
  </div>
</template>

<style scoped>
.focus-overlay {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(4, 4, 6, 0.68);
  background: color-mix(in srgb, var(--bg-canvas) 84%, transparent);
  backdrop-filter: blur(18px) saturate(1.15);
  animation: focus-in 180ms ease-out;
}

.focus-top {
  position: absolute;
  top: 14px;
  right: 20px;
  left: 22px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  z-index: 2;
}

.focus-eyebrow {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.24em;
  color: var(--text-muted);
}

.focus-close {
  border-color: var(--border-subtle);
  background: var(--bg-panel);
}

.focus-shell {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: clamp(8px, 2vh, 18px);
  width: min(94vw, 560px);
  height: 100%;
  padding: 34px 20px 10px;
}

.focus-ring-wrap {
  position: relative;
  width: min(46vh, 340px);
  max-width: 78vw;
  aspect-ratio: 1;
  flex: none;
}

.focus-ring {
  width: 100%;
  height: 100%;
  overflow: visible;
}

.ring-track {
  fill: none;
  stroke: var(--border-subtle);
  stroke-width: 5;
  opacity: 0.7;
}

.ring-progress {
  fill: none;
  stroke: var(--accent-primary);
  stroke-width: 6;
  stroke-linecap: round;
  transform: rotate(-90deg);
  transform-origin: 50% 50%;
  transition: stroke-dashoffset 600ms linear, stroke 200ms ease;
}

.focus-overlay.paused .ring-progress {
  stroke: var(--accent-warning);
}

.focus-overlay.finished .ring-progress {
  animation: breathe 2.6s ease-in-out infinite;
}

.timer-core {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--text-primary);
  cursor: pointer;
}

.timer-value {
  font-size: clamp(44px, 12vh, 84px);
  font-weight: 600;
  line-height: 1;
  letter-spacing: -0.05em;
  font-variant-numeric: tabular-nums;
}

.timer-caption {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.18em;
  color: var(--text-secondary);
}

.focus-overlay.finished .timer-value {
  color: var(--accent-primary);
  animation: breathe 2.6s ease-in-out infinite;
}

.focus-controls {
  display: flex;
  align-items: center;
  gap: 14px;
}

.dial-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  padding: 0;
  border: 1px solid var(--border-subtle);
  border-radius: 50%;
  background: var(--bg-panel);
  color: var(--text-primary);
  font-size: 22px;
  line-height: 1;
  transition: background var(--transition-fast), border-color var(--transition-fast),
    opacity var(--transition-fast);
}

.dial-btn:hover:not(:disabled) {
  background: var(--bg-card-hover);
  border-color: var(--border-strong);
}

.dial-btn:disabled {
  opacity: 0.28;
  cursor: not-allowed;
}

.primary-btn {
  min-width: 148px;
  padding: 11px 28px;
  border: none;
  border-radius: var(--radius-chip);
  background: var(--accent-primary);
  color: var(--on-accent);
  font-size: 14px;
  font-weight: 700;
  letter-spacing: 0.06em;
  box-shadow: 0 10px 26px var(--accent-primary-glow);
  transition: transform var(--transition-fast), filter var(--transition-fast);
}

.primary-btn:hover {
  filter: brightness(1.06);
  transform: translateY(-1px);
}

.primary-btn:active {
  transform: translateY(0);
}

.focus-hint,
.finish-note {
  margin: 0;
  font-size: 11px;
  line-height: 1.5;
  color: var(--text-muted);
  text-align: center;
}

.finish-note {
  color: var(--accent-primary);
  font-weight: 600;
}

@keyframes breathe {
  0%,
  100% {
    opacity: 0.55;
    filter: drop-shadow(0 0 0 transparent);
  }
  50% {
    opacity: 1;
    filter: drop-shadow(0 0 16px var(--accent-primary-glow));
  }
}

@keyframes focus-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

@media (prefers-reduced-motion: reduce) {
  .focus-overlay,
  .focus-overlay.finished .ring-progress,
  .focus-overlay.finished .timer-value {
    animation: none;
  }
}
</style>
