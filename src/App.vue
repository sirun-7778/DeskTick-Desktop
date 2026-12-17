<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import SettingsModal from "@/components/SettingsModal.vue";
import { useBoardStore } from "@/stores/useBoardStore";
import type {
  AppConfig,
  CalendarSyncResult,
  Mode,
  SourceKey,
  WeatherSnapshot,
} from "@/types/protocol";
import { EVENTS, onEvent } from "@/lib/api";
import {
  FILTER_OPTIONS,
  SOURCE_META,
  buildScheduleEntries,
  buildToday,
  filterScheduleEntries,
  formatClockDate,
  formatHHMM,
  groupScheduleEntries,
  pad2,
} from "@/lib/schedule";
import {
  WEATHER_META,
  aqiText,
  buildTemperatureCurve,
  temperaturePoints,
  weatherKeyForCode,
} from "@/lib/weather";

const board = useBoardStore();
const now = ref(new Date());
const settingsOpen = ref(false);
const sourceFilter = ref<SourceKey | "all">("all");
const actionError = ref<string | null>(null);
const viewport = ref<HTMLElement | null>(null);
const scale = ref(1);

let tickTimer: number | undefined;
const unlisteners: UnlistenFn[] = [];

const mode = computed<Mode>(() => board.config.mode);
const modeBadge = computed(() => (mode.value === "work" ? "办公模式" : "学习模式"));
const currentSec = computed(() => pad2(now.value.getSeconds()));
const clockHHMM = computed(() => formatHHMM(now.value));
const dateLabel = computed(() => formatClockDate(now.value));

const entries = computed(() => buildScheduleEntries(board.schedule.items, now.value));
const filteredEntries = computed(() =>
  filterScheduleEntries(entries.value, sourceFilter.value),
);
const filteredAllSchedules = computed(() => filteredEntries.value.map((entry) => entry.card));
const groupedAllSchedules = computed(() =>
  groupScheduleEntries(filteredEntries.value).map(
    ([group, list]) =>
      [group, list.map((entry) => entry.card)] as [string, (typeof filteredAllSchedules.value)[number][]],
  ),
);
const todayComputed = computed(() => buildToday(entries.value, now.value));

const weatherKey = computed(() => weatherKeyForCode(board.weather?.weatherCode ?? -1));
const currentWeatherCfg = computed(() => WEATHER_META[weatherKey.value]);
const weatherDesc = computed(() => {
  const description = board.weather?.description?.trim();
  return description && description !== currentWeatherCfg.value.name
    ? description
    : currentWeatherCfg.value.desc;
});
const currentTemps = computed(() => temperaturePoints(board.weather));
const currentTempStr = computed(() =>
  board.weather ? `${Math.round(board.weather.temperatureC)}°` : "--°",
);
const curveData = computed(() => buildTemperatureCurve(currentTemps.value));
const currentAqiText = computed(() => aqiText(board.weather));

const syncErrorSummary = computed(() => {
  const errors = board.schedule.errors;
  if (errors.length === 0) return "";
  return errors.map((error) => `${error.sourceName}：${error.message}`).join("\n");
});

const displayError = computed(() => actionError.value ?? board.loadError);

const scalerStyle = computed(() => ({
  transform: `translate(-50%, -50%) scale(${scale.value})`,
}));

function computeScale(): void {
  const element = viewport.value;
  const width = element?.clientWidth || window.innerWidth;
  const height = element?.clientHeight || window.innerHeight;
  scale.value = width && height ? Math.min(width / 1280, height / 480) : 1;
}

async function switchMode(next: Mode): Promise<void> {
  if (mode.value === next) return;
  actionError.value = null;
  try {
    await board.setMode(next);
  } catch (error) {
    actionError.value = `模式保存失败：${error instanceof Error ? error.message : String(error)}`;
  }
}

async function refreshWeather(): Promise<void> {
  actionError.value = null;
  await board.syncWeather();
}

async function registerListeners(): Promise<void> {
  unlisteners.push(
    await onEvent<AppConfig>(EVENTS.configUpdated, (payload) => board.setConfig(payload)),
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
    await onEvent<null>(EVENTS.trayOpenSettings, () => {
      settingsOpen.value = true;
    }),
  );
}

onMounted(async () => {
  tickTimer = window.setInterval(() => {
    now.value = new Date();
  }, 1000);
  computeScale();
  window.addEventListener("resize", computeScale);
  await registerListeners();
  await board.init();
});

onUnmounted(() => {
  if (tickTimer !== undefined) window.clearInterval(tickTimer);
  window.removeEventListener("resize", computeScale);
  for (const unlisten of unlisteners) unlisten();
});
</script>

<template>
  <div class="desktick-viewport-wrap" data-theme="obsidian">
    <div ref="viewport" class="desktick-viewport">
      <div class="desktick-scaler" :style="scalerStyle">
        <main class="desktick-frame select-none" data-tauri-drag-region>
          <!-- 左栏：实时时间与实时天气动画 (320px) -->
          <section class="relative flex flex-col justify-between p-5 border-r border-white/[0.07] bg-gradient-to-b from-white/[0.025] to-transparent" data-tauri-drag-region>
            <div class="flex flex-col gap-3">
              <!-- 品牌与模式切换 -->
              <div class="flex items-center justify-between" data-tauri-drag-region>
                <div class="flex items-center gap-2">
                  <span class="w-2 h-2 rounded-full bg-sky-400 shadow-[0_0_8px_#38BDF8]"></span>
                  <span class="text-xs font-semibold tracking-widest uppercase text-slate-300" data-tauri-drag-region>DeskTick</span>
                  <button
                    class="ml-1 flex h-5 w-5 items-center justify-center rounded-md text-slate-500 transition hover:bg-white/[0.08] hover:text-slate-200"
                    type="button"
                    title="设置"
                    aria-label="打开设置"
                    data-testid="open-settings"
                    @click="settingsOpen = true"
                  >
                    <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                      <path d="M4 7h10M18 7h2M4 17h2M10 17h10" />
                      <circle cx="16" cy="7" r="2.2" />
                      <circle cx="8" cy="17" r="2.2" />
                    </svg>
                  </button>
                </div>
                <div class="flex items-center p-0.5 rounded-full bg-black/40 border border-white/[0.08]">
                  <button
                    class="px-2.5 py-1 rounded-full text-[11px] font-medium transition"
                    :class="mode === 'work' ? 'text-sky-300 bg-sky-500/20' : 'text-slate-400 hover:text-slate-200'"
                    type="button"
                    data-testid="mode-work"
                    @click="switchMode('work')"
                  >
                    Work
                  </button>
                  <button
                    class="px-2.5 py-1 rounded-full text-[11px] font-medium transition"
                    :class="mode === 'student' ? 'text-purple-300 bg-purple-500/25' : 'text-slate-400 hover:text-slate-200'"
                    type="button"
                    data-testid="mode-student"
                    @click="switchMode('student')"
                  >
                    Student
                  </button>
                </div>
              </div>

              <!-- 超大实时时钟 -->
              <div class="mt-3" data-tauri-drag-region>
                <div class="flex items-baseline gap-1.5">
                  <span class="text-[52px] font-bold font-mono leading-none tracking-tight text-white tabular-nums" data-tauri-drag-region>{{ clockHHMM }}</span>
                  <span class="text-lg font-mono text-sky-400/90 tabular-nums">{{ currentSec }}</span>
                </div>
                <div class="mt-1.5 flex items-center justify-between text-xs text-slate-400">
                  <span>{{ dateLabel }}</span>
                  <span
                    class="px-1.5 py-0.5 rounded text-[10px] font-medium"
                    :class="mode === 'work' ? 'bg-sky-500/15 text-sky-300' : 'bg-purple-500/20 text-purple-300'"
                  >
                    {{ modeBadge }}
                  </span>
                </div>
              </div>
            </div>

            <!-- 天气动画卡片 + ±2h 温度变化曲线 -->
            <div
              class="relative overflow-hidden rounded-2xl border border-white/[0.09] bg-slate-900/50 p-3.5 flex flex-col justify-between h-[268px] transition-all duration-500"
              :class="{ 'weather-storm-bg': currentWeatherCfg.storm }"
            >
              <div
                class="absolute -top-10 -right-10 w-40 h-40 rounded-full blur-3xl opacity-30 transition-colors duration-700 pointer-events-none"
                :class="currentWeatherCfg.glowClass"
              ></div>

              <!-- 顶部城市 -->
              <div class="relative z-10 flex items-center justify-between">
                <div class="flex items-center gap-1.5 text-xs text-slate-300 font-medium">
                  <svg class="w-3.5 h-3.5 text-sky-400" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M15 10.5a3 3 0 11-6 0 3 3 0 016 0z" />
                    <path stroke-linecap="round" stroke-linejoin="round" d="M19.5 10.5c0 7.142-7.5 11.25-7.5 11.25S4.5 17.642 4.5 10.5a7.5 7.5 0 1115 0z" />
                  </svg>
                  <span>{{ board.config.weather.cityName }}</span>
                </div>
                <button
                  class="px-2 py-0.5 rounded-full text-[10px] font-medium bg-white/[0.07] hover:bg-white/[0.14] text-slate-300 border border-white/[0.08] transition disabled:opacity-50"
                  type="button"
                  title="立即刷新天气"
                  :disabled="board.syncingWeather"
                  @click="refreshWeather"
                >
                  {{ board.syncingWeather ? "刷新中…" : "刷新天气" }}
                </button>
              </div>

              <!-- 温度与天气 SVG 动画 -->
              <div class="relative z-10 flex items-center justify-between my-0.5">
                <div class="flex flex-col justify-center">
                  <div class="text-[38px] font-semibold font-mono leading-none text-white tabular-nums">{{ currentTempStr }}</div>
                  <div class="mt-1.5 flex items-center gap-2">
                    <span class="text-sm font-medium text-slate-200">{{ currentWeatherCfg.name }}</span>
                    <span class="text-[11px] text-slate-400">{{ weatherDesc }}</span>
                  </div>
                </div>

                <svg v-if="weatherKey === 'sunny'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <defs>
                    <radialGradient id="sunCoreVue" cx="50%" cy="50%" r="50%">
                      <stop offset="0%" stop-color="#FDE68A" />
                      <stop offset="65%" stop-color="#F59E0B" />
                      <stop offset="100%" stop-color="#D97706" />
                    </radialGradient>
                  </defs>
                  <g class="anim-spin-slow" stroke="#FBBF24" stroke-width="3.5" stroke-linecap="round" opacity="0.75">
                    <line x1="50" y1="8" x2="50" y2="18" /><line x1="50" y1="82" x2="50" y2="92" />
                    <line x1="8" y1="50" x2="18" y2="50" /><line x1="82" y1="50" x2="92" y2="50" />
                    <line x1="20" y1="20" x2="27" y2="27" /><line x1="73" y1="73" x2="80" y2="80" />
                    <line x1="80" y1="20" x2="73" y2="27" /><line x1="27" y1="73" x2="20" y2="80" />
                  </g>
                  <circle class="anim-sun-pulse" cx="50" cy="50" r="22" fill="url(#sunCoreVue)" />
                </svg>

                <svg v-else-if="weatherKey === 'rainy'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-cloud-drift">
                    <path d="M26 56h46a14 14 0 0 0 2-27.8A20 20 0 0 0 35 24a16 16 0 0 0-9 32z" fill="#64748B" />
                    <path d="M28 54h44a12 12 0 0 0 1-24A18 18 0 0 0 36 27a14 14 0 0 0-8 27z" fill="#94A3B8" opacity="0.85" />
                  </g>
                  <g stroke="#38BDF8" stroke-width="2.8" stroke-linecap="round">
                    <line x1="34" y1="62" x2="31" y2="70" style="animation: rainFall 1.1s linear infinite" />
                    <line x1="48" y1="62" x2="45" y2="70" style="animation: rainFall 1.1s linear 0.35s infinite" />
                    <line x1="62" y1="62" x2="59" y2="70" style="animation: rainFall 1.1s linear 0.7s infinite" />
                  </g>
                </svg>

                <svg v-else-if="weatherKey === 'snowy'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-cloud-drift-slow">
                    <path d="M26 54h46a14 14 0 0 0 2-27.8A20 20 0 0 0 35 22a16 16 0 0 0-9 32z" fill="#CBD5E1" />
                  </g>
                  <g fill="#E2E8F0">
                    <circle cx="32" cy="60" r="2.8" style="animation: snowFall 2.4s linear infinite" />
                    <circle cx="46" cy="58" r="2.2" style="animation: snowFall 2.8s linear 0.6s infinite" />
                    <circle cx="60" cy="61" r="3" style="animation: snowFall 2.2s linear 1.1s infinite" />
                  </g>
                </svg>

                <svg v-else-if="weatherKey === 'cloudy'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <circle cx="62" cy="36" r="16" fill="#FBBF24" opacity="0.92" class="anim-sun-pulse" />
                  <g class="anim-cloud-drift">
                    <path d="M22 68h48a14 14 0 0 0 2-27.8A20 20 0 0 0 33 36a16 16 0 0 0-11 32z" fill="#94A3B8" />
                    <path d="M24 66h44a12 12 0 0 0 1-24A18 18 0 0 0 34 39a14 14 0 0 0-10 27z" fill="#CBD5E1" />
                  </g>
                </svg>

                <svg v-else class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-cloud-drift">
                    <path d="M24 54h48a14 14 0 0 0 2-27.8A20 20 0 0 0 35 22a16 16 0 0 0-11 32z" fill="#475569" />
                  </g>
                  <polygon class="anim-lightning" points="51,50 40,68 49,68 44,86 62,63 52,63" fill="#FDE047" />
                </svg>
              </div>

              <!-- ±2h 温度趋势平滑 SVG 曲线 -->
              <div class="relative z-10 pt-1.5 border-t border-white/[0.07]">
                <div class="flex items-center justify-between mb-0.5 px-0.5">
                  <span class="text-[10px] font-medium text-slate-400">±2h 温度趋势</span>
                  <span class="text-[10px] font-mono text-slate-400 tabular-nums">{{ curveData.minT }}° ~ {{ curveData.maxT }}°</span>
                </div>
                <div class="w-full h-[68px]">
                  <svg :viewBox="`0 0 ${curveData.w} ${curveData.h}`" class="w-full h-full overflow-visible">
                    <defs>
                      <linearGradient :id="`tempGrad_${weatherKey}`" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" :stop-color="currentWeatherCfg.curveFillTop" />
                        <stop offset="100%" :stop-color="currentWeatherCfg.curveFillBot" />
                      </linearGradient>
                    </defs>
                    <line
                      :x1="curveData.nowPt.x" :y1="curveData.nowPt.y"
                      :x2="curveData.nowPt.x" :y2="curveData.botY + 10"
                      :stroke="currentWeatherCfg.curveColor" stroke-width="1" stroke-dasharray="2.5 2.5" opacity="0.5"
                    />
                    <path :d="curveData.areaPath" :fill="`url(#tempGrad_${weatherKey})`" />
                    <path
                      :d="curveData.linePath" fill="none" :stroke="currentWeatherCfg.curveColor"
                      stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
                    />
                    <g v-for="p in curveData.pts" :key="p.label">
                      <text
                        :x="p.x" :y="p.y - (p.isNow ? 8.5 : 6.5)" text-anchor="middle"
                        font-family="JetBrains Mono, monospace" :font-size="p.isNow ? 10.5 : 9.5"
                        :font-weight="p.isNow ? 700 : 500" :fill="p.isNow ? '#FFFFFF' : '#CBD5E1'"
                      >{{ p.t }}°</text>
                      <template v-if="p.isNow">
                        <circle :cx="p.x" :cy="p.y" r="7" :fill="currentWeatherCfg.curveColor" class="temp-now-pulse" />
                        <circle :cx="p.x" :cy="p.y" r="3.6" fill="#0B0D12" :stroke="currentWeatherCfg.curveColor" stroke-width="2.2" />
                      </template>
                      <circle v-else :cx="p.x" :cy="p.y" r="2.3" :fill="currentWeatherCfg.curveColor" opacity="0.9" />
                      <text
                        :x="p.x" :y="curveData.h - 2" text-anchor="middle" font-size="9"
                        :font-weight="p.isNow ? 600 : 400" :fill="p.isNow ? currentWeatherCfg.curveColor : '#64748B'"
                      >{{ p.label }}</text>
                    </g>
                  </svg>
                </div>
              </div>

              <div class="relative z-10 flex items-center justify-between pt-1.5 border-t border-white/[0.06] text-[10px] text-slate-400">
                <span>{{ currentWeatherCfg.tip }}</span>
                <span class="flex items-center gap-1 font-medium text-emerald-400">
                  <span class="w-1.5 h-1.5 rounded-full bg-emerald-400"></span>
                  {{ currentAqiText }}
                </span>
              </div>
            </div>
          </section>

          <!-- 中栏：所有日程列表 (480px) -->
          <section class="flex flex-col p-5 border-r border-white/[0.07] overflow-hidden" data-tauri-drag-region>
            <div class="flex items-center justify-between mb-3">
              <div class="flex items-center gap-2">
                <h2 class="text-[15px] font-semibold text-white tracking-tight" data-tauri-drag-region>所有日程</h2>
                <span class="px-1.5 py-0.5 rounded-md text-[10px] font-mono font-medium bg-white/[0.07] text-slate-300">
                  {{ filteredAllSchedules.length }}
                </span>
              </div>
              <span
                v-if="syncErrorSummary"
                class="text-[10px] text-amber-400/90 font-mono cursor-help"
                :title="syncErrorSummary"
              >⚠ {{ board.schedule.errors.length }} 源异常</span>
              <span v-else class="text-[10px] text-slate-500 font-mono">CalDAV · 多源聚合</span>
            </div>

            <div class="flex items-center gap-1.5 mb-3 overflow-x-auto pb-0.5">
              <button
                v-for="f in FILTER_OPTIONS" :key="f.key"
                class="shrink-0 flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium border transition"
                :class="sourceFilter === f.key
                  ? 'bg-white/[0.12] text-white border-white/25'
                  : 'bg-white/[0.03] text-slate-400 border-white/[0.06] hover:bg-white/[0.07] hover:text-slate-200'"
                type="button"
                @click="sourceFilter = f.key"
              >
                <span v-if="f.dot" class="w-1.5 h-1.5 rounded-full" :style="{ background: f.dot }"></span>
                <span>{{ f.label }}</span>
              </button>
            </div>

            <div class="flex-1 overflow-y-auto custom-scroll pr-1.5 space-y-4">
              <div v-if="filteredAllSchedules.length === 0" class="h-full flex flex-col items-center justify-center gap-2 text-xs text-slate-500">
                <span>{{ board.config.calendars.length === 0 ? "还没有连接日历" : "当前筛选下暂无日程" }}</span>
                <button
                  v-if="board.config.calendars.length === 0"
                  class="text-[11px] text-sky-400 hover:text-sky-300 transition"
                  type="button"
                  @click="settingsOpen = true"
                >
                  去设置里连接日历 →
                </button>
              </div>
              <div v-for="[dateGroup, items] in groupedAllSchedules" :key="dateGroup">
                <div class="sticky top-0 z-10 flex items-center justify-between pb-1.5 mb-2 bg-[#0B0E14]/90 backdrop-blur-sm">
                  <span class="text-[11px] font-semibold tracking-wide" :class="dateGroup === '今天' ? 'text-sky-400' : 'text-slate-400'">
                    {{ dateGroup }}
                  </span>
                  <span class="text-[10px] font-mono text-slate-600">{{ items.length }} 项</span>
                </div>
                <div class="space-y-2">
                  <div
                    v-for="item in items" :key="item.id"
                    class="flex items-center gap-3 p-2.5 rounded-xl bg-white/[0.03] hover:bg-white/[0.06] border border-white/[0.05] transition"
                  >
                    <span class="w-1 h-9 rounded-full shrink-0" :style="{ background: SOURCE_META[item.source].color }"></span>
                    <div class="w-[62px] shrink-0 font-mono text-[11px] leading-tight text-slate-300 tabular-nums">
                      <div>{{ item.start }}</div>
                      <div class="text-slate-500 text-[10px] mt-0.5">{{ item.end }}</div>
                    </div>
                    <div class="flex-1 min-w-0">
                      <div class="text-[13px] font-medium text-slate-100 truncate">{{ item.title }}</div>
                      <div class="mt-0.5 text-[11px] text-slate-400 truncate">{{ item.location }}</div>
                    </div>
                    <span
                      class="shrink-0 px-1.5 py-0.5 rounded text-[10px] font-medium"
                      :style="{ background: SOURCE_META[item.source].bg, color: SOURCE_META[item.source].text }"
                    >
                      {{ SOURCE_META[item.source].label }}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </section>

          <!-- 右栏：今日日程列表 (480px) -->
          <section class="flex flex-col p-5 overflow-hidden bg-gradient-to-b from-sky-500/[0.03] to-transparent" data-tauri-drag-region>
            <div class="flex items-center justify-between mb-3.5">
              <div class="flex items-center gap-2">
                <h2 class="text-[15px] font-semibold text-white tracking-tight" data-tauri-drag-region>今日日程</h2>
                <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
              </div>
              <div class="flex items-center gap-2">
                <span class="px-2 py-0.5 rounded-full text-[11px] font-medium bg-white/[0.06] text-slate-300 border border-white/[0.08]">
                  剩余 {{ todayComputed.remainingCount }} 场
                </span>
                <span
                  class="px-2 py-0.5 rounded-full text-[11px] font-mono font-medium border"
                  :class="todayComputed.isAllDone
                    ? 'bg-emerald-500/15 text-emerald-300 border-emerald-400/25'
                    : 'bg-sky-500/15 text-sky-300 border-sky-400/30'"
                >
                  {{ todayComputed.nextBadgeText }}
                </span>
              </div>
            </div>

            <div class="flex-1 overflow-y-auto custom-scroll pr-1.5 space-y-2.5">
              <div v-if="todayComputed.list.length === 0" class="flex h-full items-center justify-center text-xs text-slate-500">
                今天还没有日程，享受一下空白吧
              </div>
              <template v-for="item in todayComputed.list" :key="item.id">
                <!-- 已结束 -->
                <div v-if="item.status === 'done'" class="flex items-center gap-3 p-3 rounded-xl bg-white/[0.015] border border-white/[0.04] opacity-45">
                  <span class="w-1 h-8 rounded-full shrink-0 bg-slate-600"></span>
                  <div class="w-[74px] shrink-0 font-mono text-[11px] text-slate-500 tabular-nums">{{ item.isAllDay ? "全天" : `${item.start} - ${item.end}` }}</div>
                  <div class="flex-1 min-w-0 text-[13px] text-slate-400 line-through truncate">{{ item.title }}</div>
                  <span class="shrink-0 text-[10px] text-slate-500">已结束</span>
                </div>

                <!-- 正在进行 -->
                <div v-else-if="item.status === 'active'" class="schedule-active-card relative p-3.5 rounded-2xl border border-sky-400/35">
                  <div class="flex items-start justify-between gap-2">
                    <div class="flex items-center gap-2 min-w-0">
                      <span class="w-2 h-2 rounded-full bg-sky-400 shadow-[0_0_8px_#38BDF8] shrink-0"></span>
                      <span class="text-[11px] font-semibold text-sky-300">正在进行</span>
                      <span class="text-[11px] font-mono text-slate-300 tabular-nums">{{ item.isAllDay ? "全天" : `${item.start} - ${item.end}` }}</span>
                    </div>
                    <span class="shrink-0 px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold bg-sky-400/20 text-sky-200">
                      {{ item.isAllDay ? "全天" : `剩余 ${item.remainMin} 分钟` }}
                    </span>
                  </div>
                  <div class="mt-2 text-[14px] font-semibold text-white truncate">{{ item.title }}</div>
                  <div class="mt-1 flex items-center justify-between text-[11px] text-slate-300">
                    <span>{{ item.location }}</span>
                    <span
                      class="px-1.5 py-0.5 rounded text-[10px]"
                      :style="{ background: SOURCE_META[item.source].bg, color: SOURCE_META[item.source].text }"
                    >
                      {{ SOURCE_META[item.source].label }}
                    </span>
                  </div>
                  <div class="mt-3 h-1.5 w-full rounded-full bg-black/40 overflow-hidden">
                    <div class="h-full rounded-full bg-gradient-to-r from-sky-400 to-cyan-300 transition-all duration-500" :style="{ width: `${item.progress}%` }"></div>
                  </div>
                </div>

                <!-- 即将开始 -->
                <div v-else class="flex items-center gap-3 p-3 rounded-xl bg-white/[0.04] hover:bg-white/[0.065] border border-white/[0.07] transition">
                  <span class="w-1 h-9 rounded-full shrink-0" :style="{ background: SOURCE_META[item.source].color }"></span>
                  <div class="w-[74px] shrink-0 font-mono text-[11px] text-slate-200 tabular-nums leading-tight">
                    <div>{{ item.start }}</div>
                    <div class="text-slate-500 text-[10px] mt-0.5">{{ item.end }}</div>
                  </div>
                  <div class="flex-1 min-w-0">
                    <div class="text-[13px] font-medium text-slate-100 truncate">{{ item.title }}</div>
                    <div class="text-[11px] text-slate-400 truncate mt-0.5">{{ item.location }}</div>
                  </div>
                  <span class="shrink-0 px-2 py-0.5 rounded-md text-[10px] font-mono bg-white/[0.06] text-amber-300/90 border border-white/[0.06]">
                    {{ item.diffText }}
                  </span>
                </div>
              </template>
            </div>

            <div class="mt-2.5 pt-2.5 border-t border-white/[0.06] flex items-center justify-between text-[11px] text-slate-500">
              <span>当前时间基准：{{ clockHHMM }}</span>
              <span class="text-slate-600 font-mono">1280 × 480</span>
            </div>
          </section>
        </main>
      </div>
    </div>

    <SettingsModal v-if="settingsOpen" @close="settingsOpen = false" />
    <div v-if="displayError" class="load-error" role="alert">{{ displayError }}</div>
  </div>
</template>

<style scoped>
.desktick-viewport-wrap {
  position: fixed;
  inset: 0;
  overflow: hidden;
  --accent-primary: #38bdf8;
  --accent-primary-soft: rgba(56, 189, 248, 0.14);
  --accent-primary-glow: rgba(56, 189, 248, 0.35);
  --on-accent: #04131c;
  --accent-warning: #fbbf24;
  --accent-danger: #fb7185;
  background:
    radial-gradient(ellipse 80% 50% at 50% 0%, rgba(56, 189, 248, 0.08), transparent 60%),
    radial-gradient(ellipse 60% 40% at 85% 90%, rgba(168, 85, 247, 0.07), transparent 55%),
    #050608;
  color: #f1f5f9;
}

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
