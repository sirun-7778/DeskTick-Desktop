<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useBoardStore } from "@/stores/useBoardStore";
import { useAgentStore } from "@/stores/useAgentStore";
import {
  agentStatusLabel,
  formatHHMM,
  modeLabel,
  parseIso,
  scheduleStatusLabel,
  withLiveStatuses,
} from "@/lib/time";

const emit = defineEmits<{ "open-settings": [] }>();

const board = useBoardStore();
const agent = useAgentStore();

const now = ref(new Date());
let timer: number | undefined;

onMounted(() => {
  timer = window.setInterval(() => {
    now.value = new Date();
  }, 30_000);
});

onUnmounted(() => {
  if (timer !== undefined) window.clearInterval(timer);
});

const liveSchedule = computed(() =>
  withLiveStatuses(board.schedule.items, now.value).sort(
    (a, b) => new Date(a.startTime).getTime() - new Date(b.startTime).getTime(),
  ),
);

const ongoingCount = computed(
  () => liveSchedule.value.filter((item) => item.status === "ongoing").length,
);

const scheduleCountText = computed(() => {
  const total = liveSchedule.value.length;
  if (total === 0) return "今日 0 项日程";
  const ongoing = ongoingCount.value;
  return ongoing > 0
    ? `今日 ${total} 项 · ${ongoing} 进行中`
    : `今日 ${total} 项`;
});

const showAgent = computed(
  () => board.config.mode === "agent" || agent.isActive,
);

const agentTitle = computed(
  () =>
    agent.agent.taskTitle.trim() ||
    (board.config.mode === "agent" ? "等待任务下发" : ""),
);

const progress = computed(() =>
  Math.min(100, Math.max(0, Math.round(agent.agent.progress))),
);

const syncErrorSummary = computed(() => {
  const errors = board.schedule.errors;
  if (errors.length === 0) return "";
  const names = errors.map((error) => error.sourceName).join("、");
  return `${errors.length} 个日历源同步失败：${names}`;
});

const syncErrorTitle = computed(() =>
  board.schedule.errors
    .map((error) => `${error.sourceName}: ${error.message}`)
    .join("\n"),
);

function startHM(value: string): string {
  const date = parseIso(value);
  return date ? formatHHMM(date) : "--:--";
}

function endHM(value: string): string {
  const date = parseIso(value);
  return date ? formatHHMM(date) : "--:--";
}
</script>

<template>
  <section class="desktick-pane center-pane">
    <header class="center-head">
      <span class="mode-pill">{{ modeLabel(board.config.mode) }}</span>
      <span class="head-meta">{{ scheduleCountText }}</span>
      <button
        class="icon-btn"
        title="立即同步日历"
        aria-label="立即同步日历"
        :class="{ spinning: board.syncingCalendars }"
        @click="board.syncCalendars()"
      >
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M20 11a8 8 0 1 0-2.3 5.7" />
          <path d="M20 4v7h-7" />
        </svg>
      </button>
      <button
        class="icon-btn"
        title="设置"
        aria-label="设置"
        @click="emit('open-settings')"
      >
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
          <path d="M4 7h10M18 7h2M4 17h2M10 17h10" />
          <circle cx="16" cy="7" r="2.2" />
          <circle cx="8" cy="17" r="2.2" />
        </svg>
      </button>
    </header>

    <Transition name="agent-card">
      <article v-if="showAgent" class="agent-card" :class="agent.agent.status">
        <div class="agent-top">
          <span class="status-dot" aria-hidden="true"></span>
          <span class="agent-status">{{ agentStatusLabel(agent.agent.status) }}</span>
          <span class="agent-tag">AGENT</span>
        </div>
        <div class="agent-title">{{ agentTitle }}</div>
        <div class="agent-progress-row">
          <div class="progress-track" role="progressbar" :aria-valuenow="progress" aria-valuemin="0" aria-valuemax="100">
            <div class="progress-fill" :style="{ width: `${progress}%` }"></div>
          </div>
          <span class="progress-value mono">{{ progress }}%</span>
        </div>
        <div v-if="agent.agent.detail" class="agent-detail">{{ agent.agent.detail }}</div>
      </article>
    </Transition>

    <div class="schedule-scroll">
      <div
        v-if="syncErrorSummary"
        class="sync-warning"
        :title="syncErrorTitle"
      >
        <span aria-hidden="true">⚠</span>
        <span>{{ syncErrorSummary }}</span>
      </div>

      <div v-if="liveSchedule.length === 0" class="schedule-empty">
        <div class="empty-title">今天还没有日程</div>
        <div class="empty-sub">
          {{ board.config.calendars.length === 0
            ? "在设置中添加 .ics 订阅或 CalDAV 日历源"
            : "下拉刷新，或检查日历源连接" }}
        </div>
      </div>

      <ol v-else class="schedule-list">
        <li
          v-for="item in liveSchedule"
          :key="item.id"
          class="schedule-item"
          :class="item.status"
        >
          <div class="time-col mono">
            <span class="time-start">{{ item.isAllDay ? "全天" : startHM(item.startTime) }}</span>
            <span v-if="!item.isAllDay" class="time-end">{{ endHM(item.endTime) }}</span>
          </div>
          <div class="schedule-body">
            <div class="schedule-title">{{ item.title }}</div>
            <div class="schedule-meta">
              <span v-if="item.locationOrLink" class="schedule-location">{{ item.locationOrLink }}</span>
              <span class="schedule-source">{{ item.sourceName }}</span>
            </div>
          </div>
          <span class="status-pill">{{ scheduleStatusLabel(item.status) }}</span>
        </li>
      </ol>
    </div>
  </section>
</template>

<style scoped>
.center-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.mode-pill {
  padding: 4px 10px;
  border-radius: var(--radius-chip);
  background: var(--accent-primary-soft);
  color: var(--accent-primary);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.04em;
  white-space: nowrap;
}

.head-meta {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 11.5px;
  color: var(--text-secondary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.spinning svg {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.agent-card {
  margin-top: 10px;
  padding: 9px 12px;
  border: 1px solid var(--border-subtle);
  border-left: 3px solid var(--text-muted);
  border-radius: 12px;
  background: var(--bg-inset);
}

.agent-card.working {
  border-left-color: var(--accent-primary);
}

.agent-card.waiting_approval {
  border-left-color: var(--accent-warning);
}

.agent-card.done {
  border-left-color: var(--accent-primary);
}

.agent-card.error {
  border-left-color: var(--accent-danger);
}

.agent-top {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 10.5px;
}

.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--text-muted);
}

.agent-card.working .status-dot {
  background: var(--accent-primary);
  animation: pulse 1.4s ease-in-out infinite;
}

.agent-card.waiting_approval .status-dot {
  background: var(--accent-warning);
  animation: pulse 0.9s ease-in-out infinite;
}

.agent-card.done .status-dot {
  background: var(--accent-primary);
}

.agent-card.error .status-dot {
  background: var(--accent-danger);
}

.agent-status {
  font-weight: 600;
  color: var(--text-secondary);
}

.agent-tag {
  margin-left: auto;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.16em;
  color: var(--text-muted);
}

.agent-title {
  margin-top: 4px;
  overflow: hidden;
  font-size: 14.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.agent-progress-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 7px;
}

.progress-track {
  flex: 1;
  height: 4px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--border-subtle);
}

.progress-fill {
  height: 100%;
  border-radius: inherit;
  background: var(--accent-primary);
  transition: width 320ms ease;
}

.agent-card.waiting_approval .progress-fill {
  background: var(--accent-warning);
}

.agent-card.error .progress-fill {
  background: var(--accent-danger);
}

.progress-value {
  min-width: 34px;
  text-align: right;
  font-size: 10.5px;
  color: var(--text-secondary);
}

.agent-detail {
  margin-top: 5px;
  overflow: hidden;
  font-size: 10.5px;
  color: var(--text-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.agent-card-enter-active,
.agent-card-leave-active {
  transition: opacity 180ms ease, transform 180ms ease;
}

.agent-card-enter-from,
.agent-card-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

.schedule-scroll {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  margin-top: 10px;
  padding-right: 4px;
  overflow-y: auto;
}

.sync-warning {
  display: flex;
  gap: 6px;
  align-items: flex-start;
  margin-bottom: 8px;
  padding: 6px 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 9px;
  background: var(--accent-primary-soft);
  font-size: 10.5px;
  line-height: 1.45;
  color: var(--accent-warning);
}

.schedule-empty {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 18px 12px;
  text-align: center;
}

.empty-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-secondary);
}

.empty-sub {
  font-size: 11px;
  line-height: 1.5;
  color: var(--text-muted);
}

.schedule-list {
  display: flex;
  flex-direction: column;
  gap: 7px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.schedule-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 11px;
  border: 1px solid transparent;
  border-radius: 12px;
  background: var(--bg-inset);
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.schedule-item:hover {
  background: var(--bg-card-hover);
}

.schedule-item.ongoing {
  border-color: var(--accent-primary);
  background: var(--accent-primary-soft);
}

.schedule-item.done {
  opacity: 0.48;
}

.time-col {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: flex-start;
  width: 48px;
  font-size: 12px;
  line-height: 1.35;
}

.time-start {
  font-weight: 600;
}

.time-end {
  font-size: 10px;
  color: var(--text-muted);
}

.schedule-body {
  flex: 1;
  min-width: 0;
}

.schedule-title {
  overflow: hidden;
  font-size: 13.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.schedule-meta {
  display: flex;
  gap: 8px;
  margin-top: 3px;
  overflow: hidden;
  font-size: 10.5px;
  color: var(--text-muted);
  white-space: nowrap;
}

.schedule-location {
  overflow: hidden;
  text-overflow: ellipsis;
}

.schedule-source {
  flex: none;
  color: var(--text-secondary);
}

.schedule-meta > .schedule-source:first-child {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-pill {
  flex: none;
  font-size: 10px;
  color: var(--text-muted);
}

.schedule-item.ongoing .status-pill {
  color: var(--accent-primary);
  font-weight: 600;
}

@keyframes pulse {
  0%,
  100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.4;
    transform: scale(0.82);
  }
}

@media (prefers-reduced-motion: reduce) {
  .spinning svg,
  .status-dot {
    animation: none;
  }
}
</style>
