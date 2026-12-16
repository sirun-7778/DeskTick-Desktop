<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useBoardStore } from "@/stores/useBoardStore";
import { useAgentStore } from "@/stores/useAgentStore";
import { useFocusStore } from "@/stores/useFocusStore";
import type { PetMood } from "@/types/protocol";
import {
  agentStatusLabel,
  daysUntilDate,
  formatCountdown,
  formatDateLabel,
  formatHHMM,
  formatTimeRange,
  nextScheduleItem,
  pad2,
  petMoodLabel,
  weatherGlyph,
} from "@/lib/time";
import sleepPet from "@/assets/pets/sleep.svg";
import typingPet from "@/assets/pets/typing.svg";
import alertPet from "@/assets/pets/alert.svg";
import happyPet from "@/assets/pets/happy.svg";

const board = useBoardStore();
const agent = useAgentStore();
const focus = useFocusStore();

const now = ref(new Date());
let timer: number | undefined;

onMounted(() => {
  timer = window.setInterval(() => {
    now.value = new Date();
  }, 500);
});

onUnmounted(() => {
  if (timer !== undefined) window.clearInterval(timer);
});

const hoursMinutes = computed(() => formatHHMM(now.value));
const seconds = computed(() => pad2(now.value.getSeconds()));
const dateLabel = computed(() => formatDateLabel(now.value));

const nextMeeting = computed(() => nextScheduleItem(board.schedule.items, now.value));
const nextMeetingCountdown = computed(() => {
  const info = nextMeeting.value;
  if (!info) return "";
  if (info.ongoing) return "进行中";
  const start = new Date(info.item.startTime);
  if (Number.isNaN(start.getTime())) return "";
  return formatCountdown(start, now.value);
});

const examInfo = computed(() => {
  const date = board.config.examOrMilestoneDate;
  if (!date) return null;
  const days = daysUntilDate(date, now.value);
  if (!Number.isFinite(days)) return null;
  const label = days < 0 ? "已结束" : days === 0 ? "就是今天" : `${days} 天后`;
  return {
    title: board.config.examOrMilestoneTitle?.trim() || "目标日",
    date,
    days,
    label,
  };
});

const weather = computed(() => board.weather);
const weatherGlyphChar = computed(() =>
  weather.value ? weatherGlyph(weather.value.weatherCode) : "—",
);

const petMap: Record<PetMood, string> = {
  sleep: sleepPet,
  typing: typingPet,
  alert: alertPet,
  happy: happyPet,
};
const petSrc = computed(() => petMap[agent.agent.petMood] ?? sleepPet);
const petLabel = computed(() => petMoodLabel(agent.agent.petMood));
const agentStatus = computed(() => agentStatusLabel(agent.agent.status));
</script>

<template>
  <aside class="desktick-pane left-pane">
    <div
      class="clock-block"
      role="button"
      tabindex="0"
      title="点击进入聚焦倒计时（Alt+F）"
      @click="focus.open()"
      @keydown.enter.prevent="focus.open()"
      @keydown.space.prevent="focus.open()"
    >
      <div class="clock-time">
        <span class="clock-hm">{{ hoursMinutes }}</span>
        <span class="clock-sec">{{ seconds }}</span>
      </div>
      <div class="clock-date">{{ dateLabel }}</div>
    </div>

    <div class="weather-pill" :class="{ cached: weather?.fromCache }">
      <span class="weather-icon" aria-hidden="true">{{ weatherGlyphChar }}</span>
      <div class="weather-main">
        <div class="weather-line">
          <span class="weather-temp">{{ weather ? `${Math.round(weather.temperatureC)}°` : "--" }}</span>
          <span class="weather-desc">{{ weather ? weather.description : "天气未同步" }}</span>
          <span v-if="weather?.fromCache" class="weather-cache">缓存</span>
        </div>
        <div class="weather-sub">
          <template v-if="weather">
            {{ Math.round(weather.tempMinC) }}° / {{ Math.round(weather.tempMaxC) }}° · {{ board.config.weather.cityName }}
          </template>
          <template v-else>在设置中配置城市后自动拉取</template>
        </div>
      </div>
    </div>

    <div class="left-slot">
      <template v-if="board.config.mode === 'work'">
        <div class="slot-card">
          <div class="slot-label">下一场会议</div>
          <template v-if="nextMeeting">
            <div class="slot-title">{{ nextMeeting.item.title }}</div>
            <div class="slot-big">{{ nextMeeting.ongoing ? "进行中" : nextMeetingCountdown }}</div>
            <div class="slot-meta">
              {{ formatTimeRange(nextMeeting.item) }}
              <template v-if="nextMeeting.item.locationOrLink">
                · {{ nextMeeting.item.locationOrLink }}
              </template>
            </div>
          </template>
          <div v-else class="slot-empty">今日暂无会议</div>
        </div>
      </template>

      <template v-else-if="board.config.mode === 'study'">
        <div class="slot-card study">
          <div class="slot-label">目标倒计时</div>
          <template v-if="examInfo">
            <div class="slot-title">{{ examInfo.title }}</div>
            <div class="slot-big">{{ examInfo.label }}</div>
            <div class="slot-meta">{{ examInfo.date }}</div>
          </template>
          <div v-else class="slot-empty">在设置中填写考试或目标日期</div>
        </div>
      </template>

      <template v-else>
        <div class="pet-card" :class="agent.agent.petMood">
          <img class="pet-img" :src="petSrc" :alt="petLabel" draggable="false" />
          <div class="pet-info">
            <div class="pet-name">Tick</div>
            <div class="pet-mood">{{ petLabel }}</div>
            <div class="pet-status">{{ agentStatus }}</div>
          </div>
        </div>
      </template>
    </div>
  </aside>
</template>

<style scoped>
.left-pane {
  background-image: var(--hero-bg), var(--panel-gradient);
}

.clock-block {
  padding: 6px 4px 0;
  border-radius: 12px;
  cursor: pointer;
  transition: opacity var(--transition-fast);
}

.clock-block:hover {
  opacity: 0.9;
}

.clock-time {
  display: flex;
  align-items: baseline;
  gap: 8px;
  line-height: 1;
}

.clock-hm {
  font-family: var(--font-mono);
  font-size: 68px;
  font-weight: 600;
  letter-spacing: -0.05em;
  font-variant-numeric: tabular-nums;
}

.clock-sec {
  font-family: var(--font-mono);
  font-size: 22px;
  font-weight: 500;
  color: var(--accent-primary);
  font-variant-numeric: tabular-nums;
  min-width: 28px;
}

.clock-date {
  margin-top: 8px;
  font-size: 13px;
  letter-spacing: 0.04em;
  color: var(--text-secondary);
}

.weather-pill {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 16px;
  padding: 10px 12px;
  border: 1px solid var(--border-subtle);
  border-radius: 14px;
  background: var(--bg-inset);
}

.weather-icon {
  font-size: 26px;
  line-height: 1;
}

.weather-main {
  min-width: 0;
  flex: 1;
}

.weather-line {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.weather-temp {
  font-family: var(--font-mono);
  font-size: 20px;
  font-weight: 600;
  letter-spacing: -0.03em;
}

.weather-desc {
  overflow: hidden;
  font-size: 12px;
  color: var(--text-secondary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.weather-cache {
  flex: none;
  padding: 1px 6px;
  border-radius: var(--radius-chip);
  background: var(--accent-primary-soft);
  color: var(--accent-primary);
  font-size: 9px;
}

.weather-sub {
  margin-top: 3px;
  overflow: hidden;
  font-size: 10.5px;
  color: var(--text-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.left-slot {
  display: flex;
  flex: 1;
  min-height: 0;
  margin-top: 14px;
}

.slot-card {
  display: flex;
  flex-direction: column;
  justify-content: center;
  width: 100%;
  min-height: 0;
  padding: 14px 16px;
  border: 1px solid var(--border-subtle);
  border-radius: 16px;
  background: var(--bg-inset);
}

.slot-label {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.16em;
  color: var(--text-muted);
  text-transform: uppercase;
}

.slot-title {
  margin-top: 8px;
  overflow: hidden;
  font-size: 16px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.slot-big {
  margin-top: 4px;
  font-family: var(--font-mono);
  font-size: 30px;
  font-weight: 600;
  letter-spacing: -0.04em;
  color: var(--accent-primary);
}

.slot-card.study .slot-big {
  font-family: var(--font-sans);
  letter-spacing: -0.02em;
}

.slot-meta {
  margin-top: 6px;
  overflow: hidden;
  font-size: 11.5px;
  color: var(--text-secondary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.slot-empty {
  margin-top: 10px;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--text-muted);
}

.pet-card {
  display: flex;
  align-items: center;
  gap: 14px;
  width: 100%;
  padding: 10px 14px;
  border: 1px solid var(--border-subtle);
  border-radius: 16px;
  background: var(--bg-inset);
}

.pet-img {
  width: 112px;
  height: 112px;
  flex: none;
  animation: pet-bob 3.4s ease-in-out infinite;
  user-select: none;
}

.pet-card.alert .pet-img {
  animation-duration: 1.1s;
}

.pet-card.typing .pet-img {
  animation-duration: 2.2s;
}

.pet-info {
  min-width: 0;
}

.pet-name {
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.pet-mood {
  margin-top: 3px;
  font-size: 13px;
  color: var(--accent-primary);
}

.pet-status {
  margin-top: 8px;
  padding: 3px 8px;
  display: inline-block;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-chip);
  font-size: 10px;
  color: var(--text-secondary);
}

@keyframes pet-bob {
  0%,
  100% {
    transform: translateY(0) rotate(-1deg);
  }
  50% {
    transform: translateY(-5px) rotate(1deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .pet-img {
    animation: none;
  }
}
</style>
