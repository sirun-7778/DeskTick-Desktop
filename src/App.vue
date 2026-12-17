<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import SettingsModal from "@/components/SettingsModal.vue";
import { useBoardStore } from "@/stores/useBoardStore";
import type {
  AppConfig,
  CalendarSyncResult,
  Mode,
  ScheduleCard,
  SourceKey,
  WeatherSnapshot,
} from "@/types/protocol";
import { EVENTS, isDesktop, onEvent } from "@/lib/api";
import {
  SOURCE_META,
  buildScheduleEntries,
  buildToday,
  filterOptionsForMode,
  filterScheduleEntries,
  formatClockDate,
  formatHHMM,
  groupScheduleEntries,
  pad2,
} from "@/lib/schedule";
import { SKINS } from "@/lib/skin";
import {
  WEATHER_META,
  aqiLabel,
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
const skin = computed(() => board.config.skin);
const currentSkin = computed(() => SKINS[skin.value] ?? SKINS.eink);
const ui = computed(() => currentSkin.value.ui);
const guofeng = computed(() => Boolean(currentSkin.value.guofeng));
const currentSec = computed(() => pad2(now.value.getSeconds()));
const clockHHMM = computed(() => formatHHMM(now.value));
const dateLabel = computed(() => formatClockDate(now.value));

const rootStyle = computed<Record<string, string>>(() => {
  const style: Record<string, string> = {
    "--accent-primary": currentSkin.value.accentHex,
    "--accent-primary-soft": currentSkin.value.accentSoft,
    "--accent-primary-glow": currentSkin.value.accentGlow,
    "--on-accent": currentSkin.value.onAccent,
  };
  if (currentSkin.value.stageBackground) {
    style.background = currentSkin.value.stageBackground;
  }
  return style;
});

const modePillText = computed(
  () =>
    currentSkin.value.modeLabels?.[mode.value] ??
    (mode.value === "work" ? "WORK MODE" : "STUDENT MODE"),
);

const entries = computed(() => buildScheduleEntries(board.schedule.items, now.value));
const visibleFilterOptions = computed(() => filterOptionsForMode(mode.value));
const filteredEntries = computed(() => filterScheduleEntries(entries.value, sourceFilter.value));
const groupedAllSchedules = computed<Array<[string, ScheduleCard[]]>>(() =>
  groupScheduleEntries(filteredEntries.value).map(
    ([group, list]) => [group, list.map((entry) => entry.card)] as [string, ScheduleCard[]],
  ),
);
const todayComputed = computed(() => buildToday(entries.value, now.value));

const weatherKey = computed(() => weatherKeyForCode(board.weather?.weatherCode ?? -1));
const currentWeatherCfg = computed(() => WEATHER_META[weatherKey.value]);
const weatherDesc = computed(() => {
  if (guofeng.value) {
    return currentSkin.value.weatherCopy?.[weatherKey.value]?.desc ?? currentWeatherCfg.value.desc;
  }
  const description = board.weather?.description?.trim();
  return description && description !== currentWeatherCfg.value.name
    ? description
    : currentWeatherCfg.value.desc;
});
const weatherTip = computed(
  () => currentSkin.value.weatherCopy?.[weatherKey.value]?.tip ?? currentWeatherCfg.value.tip,
);
const weatherLabel = computed(() => (guofeng.value ? "今日天象" : "实时天气"));
const footerText = computed(() => currentSkin.value.footerPoem ?? currentSkin.value.footerName);
const currentTemps = computed(() => temperaturePoints(board.weather));
const currentTempStr = computed(() =>
  board.weather ? `${Math.round(board.weather.temperatureC)}°` : "--°",
);
const curveData = computed(() => buildTemperatureCurve(currentTemps.value));
const currentAqiShort = computed(() => {
  const value = board.weather?.airQuality;
  return value === null || value === undefined ? "空气未知" : `${aqiLabel(value)} ${Math.round(value)}`;
});

const syncErrorSummary = computed(() => {
  const errors = board.schedule.errors;
  if (errors.length === 0) return "";
  return errors.map((error) => `${error.sourceName}：${error.message}`).join("\n");
});

const displayError = computed(() => actionError.value ?? board.loadError);

const scalerStyle = computed(() => ({
  transform: `translate(-50%, -50%) scale(${scale.value})`,
}));

function sourceColor(source: SourceKey): string {
  return currentSkin.value.sourceColors[source] ?? currentSkin.value.accentHex;
}

function filterColor(key: SourceKey | "all"): string {
  return key === "all" ? "transparent" : sourceColor(key);
}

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

function toggleMode(): void {
  void switchMode(mode.value === "work" ? "student" : "work");
}

/** 无边框窗口的拖动：从非交互、非滚动区域按下鼠标即可移动窗口。 */
function startWindowDrag(event: MouseEvent): void {
  if (!isDesktop || event.button !== 0) return;
  const target = event.target instanceof Element ? event.target : null;
  if (
    target?.closest(
      "button, a, input, select, textarea, [role='button'], .custom-scroll, [data-no-drag]",
    )
  ) {
    return;
  }
  event.preventDefault();
  void getCurrentWindow()
    .startDragging()
    .catch((error: unknown) => {
      actionError.value = `窗口拖动失败：${error instanceof Error ? error.message : String(error)}`;
    });
}

watch(mode, (nextMode) => {
  if (nextMode === "work" && sourceFilter.value === "personal") {
    sourceFilter.value = "all";
  }
});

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
  <div class="desktick-viewport-wrap" data-theme="obsidian" :style="rootStyle">
    <div ref="viewport" class="desktick-viewport">
      <div class="desktick-scaler" :style="scalerStyle">
        <main class="desktick-frame select-none" :class="`theme-${skin}`" @mousedown="startWindowDrag">
          <!-- 国风山水系列：宣纸微肌理、远山剪影与桃花飘落 -->
          <div v-if="guofeng" class="paper-texture"></div>
          <svg
            v-if="guofeng"
            class="absolute inset-x-0 bottom-0 w-full h-[210px] pointer-events-none z-0"
            viewBox="0 0 1280 210"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path d="M0,135 Q160,72 340,120 T720,96 T1080,128 T1280,105 L1280,210 L0,210 Z" :fill="ui.mountainFar" />
            <path d="M0,158 Q210,115 430,148 T860,132 T1280,152 L1280,210 L0,210 Z" :fill="ui.mountainMid" />
            <path d="M0,182 Q280,145 560,178 T1120,164 L1280,176 L1280,210 L0,210 Z" :fill="ui.mountainNear" />
          </svg>
          <div v-if="skin === 'peach'" class="absolute inset-0 pointer-events-none overflow-hidden z-[2]" aria-hidden="true">
            <svg class="w-4 h-4 absolute top-4 left-[280px] text-[#E598A1]" style="animation: petalFloat 8s linear infinite" viewBox="0 0 20 20" fill="currentColor">
              <path d="M10 2C13 6 16 9 10 18C4 9 7 6 10 2Z" />
            </svg>
            <svg class="w-3.5 h-3.5 absolute top-8 left-[740px] text-[#EBAAB2]" style="animation: petalFloat 10s linear 2.2s infinite" viewBox="0 0 20 20" fill="currentColor">
              <path d="M10 2C13 6 16 9 10 18C4 9 7 6 10 2Z" />
            </svg>
            <svg class="w-3 h-3 absolute top-2 left-[1060px] text-[#E598A1]" style="animation: petalFloat 9s linear 4.5s infinite" viewBox="0 0 20 20" fill="currentColor">
              <path d="M10 2C13 6 16 9 10 18C4 9 7 6 10 2Z" />
            </svg>
          </div>

          <!-- 左栏：实时时间 + 天气动画 + ±2h 曲线 -->
          <section class="relative z-10 flex flex-col justify-between p-5 border-r" :class="ui.divider">
            <div class="flex flex-col gap-3">
              <div class="flex items-center justify-between cursor-grab active:cursor-grabbing">
                <div class="flex items-center gap-2">
                  <span class="w-2.5 h-2.5 rounded-full" :class="ui.brandDot"></span>
                  <span
                    class="text-xs font-bold tracking-widest"
                    :class="[ui.textMuted, guofeng ? 'font-serif-sc' : 'uppercase']"
                    title="按住此处拖动窗口"
                  >DeskTick<template v-if="currentSkin.poemTag"> · {{ currentSkin.poemTag }}</template></span>
                  <button
                    class="ml-1 flex h-5 w-5 items-center justify-center rounded-md transition hover:opacity-70"
                    :class="ui.textMuted"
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
                <button
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold transition hover:opacity-80"
                  :class="ui.modePill"
                  type="button"
                  title="点击切换 Work / Student 模式"
                  data-testid="mode-toggle"
                  @click="toggleMode"
                >
                  {{ modePillText }}
                </button>
              </div>

              <div class="mt-2 cursor-grab active:cursor-grabbing" title="按住空白处拖动窗口">
                <div class="flex items-baseline gap-1.5">
                  <span class="text-[54px] font-mono leading-none tracking-tight tabular-nums" :class="[ui.clockText, guofeng ? 'font-semibold' : 'font-extrabold']">{{ clockHHMM }}</span>
                  <span class="text-lg font-mono tabular-nums" :class="[ui.accentText, guofeng ? 'font-medium' : 'font-semibold']">{{ currentSec }}</span>
                </div>
                <div class="mt-1.5 flex items-center justify-between text-xs font-medium" :class="ui.textMuted">
                  <span :class="guofeng ? 'font-serif-sc' : ''">{{ dateLabel }}</span>
                  <span>{{ board.config.weather.cityName }}</span>
                </div>
              </div>
            </div>

            <!-- 天气卡片 -->
            <div class="relative overflow-hidden rounded-2xl p-3.5 flex flex-col justify-between h-[268px] border backdrop-blur-md" :class="ui.weatherCard">
              <div class="flex items-center justify-between">
                <span class="text-[11px]" :class="[ui.textMuted, guofeng ? 'font-serif-sc font-medium' : 'font-semibold']">{{ weatherLabel }}</span>
                <button
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold transition disabled:opacity-50"
                  :class="ui.chipBtn"
                  type="button"
                  title="立即刷新天气"
                  :disabled="board.syncingWeather"
                  @click="refreshWeather"
                >
                  {{ board.syncingWeather ? "刷新中…" : "刷新天气" }}
                </button>
              </div>

              <div class="flex items-center justify-between my-0.5">
                <div>
                  <div class="text-[38px] font-bold font-mono leading-none tabular-nums" :class="ui.textMain">{{ currentTempStr }}</div>
                  <div class="mt-1.5 flex items-center gap-2">
                    <span class="text-sm font-semibold" :class="[ui.textMain, guofeng ? 'font-serif-sc' : '']">{{ currentWeatherCfg.name }}</span>
                    <span class="text-[11px]" :class="ui.textMuted">{{ weatherDesc }}</span>
                  </div>
                </div>

                <!-- 适配三套主题的 SVG 天气动画 -->
                <svg v-if="weatherKey === 'sunny'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-spin-slow" :stroke="ui.sunColor" stroke-width="3.5" stroke-linecap="round">
                    <line x1="50" y1="8" x2="50" y2="18" /><line x1="50" y1="82" x2="50" y2="92" />
                    <line x1="8" y1="50" x2="18" y2="50" /><line x1="82" y1="50" x2="92" y2="50" />
                    <line x1="20" y1="20" x2="27" y2="27" /><line x1="73" y1="73" x2="80" y2="80" />
                    <line x1="80" y1="20" x2="73" y2="27" /><line x1="27" y1="73" x2="20" y2="80" />
                  </g>
                  <circle class="anim-sun-pulse" cx="50" cy="50" r="21" :fill="ui.sunColor" />
                </svg>

                <svg v-else-if="weatherKey === 'rainy'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-cloud-drift">
                    <path d="M26 56h46a14 14 0 0 0 2-27.8A20 20 0 0 0 35 24a16 16 0 0 0-9 32z" :fill="ui.cloudColor" />
                  </g>
                  <g :stroke="ui.accentHex" stroke-width="3" stroke-linecap="round">
                    <line x1="34" y1="62" x2="31" y2="70" style="animation: rainFall 1.1s linear infinite" />
                    <line x1="48" y1="62" x2="45" y2="70" style="animation: rainFall 1.1s linear 0.35s infinite" />
                    <line x1="62" y1="62" x2="59" y2="70" style="animation: rainFall 1.1s linear 0.7s infinite" />
                  </g>
                </svg>

                <svg v-else-if="weatherKey === 'snowy'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-cloud-drift">
                    <path d="M26 54h46a14 14 0 0 0 2-27.8A20 20 0 0 0 35 22a16 16 0 0 0-9 32z" :fill="ui.cloudColor" />
                  </g>
                  <g :fill="ui.snowColor">
                    <circle cx="32" cy="60" r="2.8" style="animation: snowFall 2.4s linear infinite" />
                    <circle cx="46" cy="58" r="2.4" style="animation: snowFall 2.8s linear 0.6s infinite" />
                    <circle cx="60" cy="61" r="3" style="animation: snowFall 2.2s linear 1.1s infinite" />
                  </g>
                </svg>

                <svg v-else-if="weatherKey === 'cloudy'" class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <circle cx="62" cy="36" r="15" :fill="ui.sunColor" opacity="0.9" class="anim-sun-pulse" />
                  <g class="anim-cloud-drift">
                    <path d="M22 68h48a14 14 0 0 0 2-27.8A20 20 0 0 0 33 36a16 16 0 0 0-11 32z" :fill="ui.cloudColor" />
                  </g>
                </svg>

                <svg v-else class="w-20 h-20 shrink-0 overflow-visible" viewBox="0 0 100 100">
                  <g class="anim-cloud-drift">
                    <path d="M24 54h48a14 14 0 0 0 2-27.8A20 20 0 0 0 35 22a16 16 0 0 0-11 32z" :fill="ui.cloudColor" />
                  </g>
                  <polygon class="anim-lightning" points="51,50 40,68 49,68 44,86 62,63 52,63" :fill="ui.sunColor" />
                </svg>
              </div>

              <!-- ±2h 温度趋势曲线 -->
              <div class="pt-1.5 border-t" :class="ui.subDivider">
                <div class="flex items-center justify-between mb-0.5 px-0.5">
                  <span class="text-[10px] font-semibold" :class="ui.textMuted">±2h 温度趋势</span>
                  <span class="text-[10px] font-mono tabular-nums" :class="ui.textMuted">{{ curveData.minT }}° ~ {{ curveData.maxT }}°</span>
                </div>
                <div class="w-full h-[68px]">
                  <svg :viewBox="`0 0 ${curveData.w} ${curveData.h}`" class="w-full h-full overflow-visible">
                    <defs>
                      <linearGradient :id="`g_${skin}`" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" :stop-color="ui.accentHex" stop-opacity="0.34" />
                        <stop offset="100%" :stop-color="ui.accentHex" stop-opacity="0" />
                      </linearGradient>
                    </defs>
                    <line
                      :x1="curveData.nowPt.x" :y1="curveData.nowPt.y"
                      :x2="curveData.nowPt.x" :y2="curveData.botY + 10"
                      :stroke="ui.accentHex" stroke-width="1.2" stroke-dasharray="2.5 2.5" opacity="0.55"
                    />
                    <path :d="curveData.areaPath" :fill="`url(#g_${skin})`" />
                    <path :d="curveData.linePath" fill="none" :stroke="ui.accentHex" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
                    <g v-for="p in curveData.pts" :key="p.label">
                      <text
                        :x="p.x" :y="p.y - (p.isNow ? 8.5 : 6.5)" text-anchor="middle"
                        font-family="JetBrains Mono, monospace" :font-size="p.isNow ? 10.5 : 9.5"
                        :font-weight="p.isNow ? 700 : 500" :fill="p.isNow ? ui.tempNowText : ui.tempSubText"
                      >{{ p.t }}°</text>
                      <template v-if="p.isNow">
                        <circle :cx="p.x" :cy="p.y" r="7" :fill="ui.accentHex" class="temp-now-pulse" />
                        <circle :cx="p.x" :cy="p.y" r="3.8" :fill="ui.dotBg" :stroke="ui.accentHex" stroke-width="2.2" />
                      </template>
                      <circle v-else :cx="p.x" :cy="p.y" r="2.4" :fill="ui.accentHex" />
                      <text
                        :x="p.x" :y="curveData.h - 2" text-anchor="middle" font-size="9"
                        :font-weight="p.isNow ? 700 : 500" :fill="p.isNow ? ui.accentHex : ui.tempLabelText"
                      >{{ p.label }}</text>
                    </g>
                  </svg>
                </div>
              </div>

              <div class="flex items-center justify-between pt-1.5 border-t text-[10px] font-medium" :class="[ui.subDivider, ui.textMuted]">
                <span :class="guofeng ? 'font-serif-sc' : ''">{{ weatherTip }}</span>
                <span class="font-semibold" :class="ui.accentText">{{ currentAqiShort }}</span>
              </div>
            </div>
          </section>

          <!-- 中栏：所有日程列表 -->
          <section class="relative z-10 flex flex-col p-5 border-r overflow-hidden" :class="ui.divider">
            <div class="flex items-center justify-between mb-3 cursor-grab active:cursor-grabbing" title="按住空白处拖动窗口">
              <div class="flex items-center gap-2">
                <h2 class="font-bold" :class="[ui.textMain, guofeng ? 'text-[16px] font-serif-sc tracking-wide' : 'text-[15px] tracking-tight']">所有日程</h2>
                <span class="px-1.5 py-0.5 rounded text-[10px] font-mono font-bold" :class="ui.badge">
                  {{ filteredEntries.length }}
                </span>
              </div>
              <span
                v-if="syncErrorSummary"
                class="text-[10px] font-mono cursor-help"
                :class="ui.accentText"
                :title="syncErrorSummary"
              >⚠ {{ board.schedule.errors.length }} 源异常</span>
              <span v-else class="text-[10px] font-mono" :class="ui.textMuted">CalDAV · 多源聚合</span>
            </div>

            <div class="flex items-center gap-1.5 mb-3 overflow-x-auto pb-0.5" data-testid="source-filters">
              <button
                v-for="f in visibleFilterOptions" :key="f.key"
                class="shrink-0 flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium border transition"
                :class="sourceFilter === f.key ? ui.modePill : [ui.chipBtn, ui.subDivider]"
                type="button"
                :data-testid="`source-filter-${f.key}`"
                @click="sourceFilter = f.key"
              >
                <span v-if="f.dot" class="w-1.5 h-1.5 rounded-full" :style="{ background: filterColor(f.key) }"></span>
                <span>{{ f.label }}</span>
              </button>
            </div>

            <div class="flex-1 overflow-y-auto custom-scroll pr-1.5 space-y-3.5">
              <div v-if="filteredEntries.length === 0" class="h-full flex flex-col items-center justify-center gap-2 text-xs" :class="ui.textMuted">
                <span>{{ board.config.calendars.length === 0 ? "还没有连接日历" : sourceFilter === "all" ? "今天起暂无日程" : "当前筛选下暂无日程" }}</span>
                <button
                  v-if="board.config.calendars.length === 0"
                  class="text-[11px] transition hover:opacity-70"
                  :class="ui.accentText"
                  type="button"
                  @click="settingsOpen = true"
                >
                  去设置里连接日历 →
                </button>
              </div>
              <div v-for="[dateGroup, items] in groupedAllSchedules" :key="dateGroup">
                <div class="flex items-center justify-between pb-1.5 mb-1.5 border-b" :class="ui.subDivider">
                  <span class="text-[11px]" :class="[dateGroup === '今天' ? ui.accentText : ui.textMuted, guofeng ? 'font-serif-sc font-semibold tracking-wider' : 'font-bold tracking-wide']">
                    {{ dateGroup }}
                  </span>
                  <span class="text-[10px] font-mono" :class="ui.textMuted">{{ items.length }} 项</span>
                </div>
                <div class="space-y-2">
                  <div
                    v-for="item in items" :key="item.id"
                    class="flex items-center gap-3 p-2.5 rounded-xl border backdrop-blur-sm transition"
                    :class="ui.listItem"
                  >
                    <span class="w-1 h-8 rounded-full shrink-0" :style="{ background: sourceColor(item.source) }"></span>
                    <div class="w-[58px] shrink-0 font-mono text-[11px] leading-tight tabular-nums" :class="ui.textMain">
                      <div class="font-semibold">{{ item.start }}</div>
                      <div class="text-[10px] mt-0.5" :class="ui.textMuted">{{ item.end }}</div>
                    </div>
                    <div class="flex-1 min-w-0">
                      <div class="text-[13px] font-semibold truncate" :class="ui.textMain">{{ item.title }}</div>
                      <div class="text-[11px] truncate mt-0.5" :class="ui.textMuted">{{ item.location }}</div>
                    </div>
                    <span class="shrink-0 px-1.5 py-0.5 rounded text-[10px] font-semibold" :class="ui.sourceTag">
                      {{ SOURCE_META[item.source].label }}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </section>

          <!-- 右栏：今日日程列表 -->
          <section class="relative z-10 flex flex-col p-5 overflow-hidden">
            <div class="flex items-center justify-between mb-3.5 cursor-grab active:cursor-grabbing" title="按住空白处拖动窗口">
              <div class="flex items-center gap-2">
                <h2 class="font-bold" :class="[ui.textMain, guofeng ? 'text-[16px] font-serif-sc tracking-wide' : 'text-[15px] tracking-tight']">今日日程</h2>
                <span class="w-2 h-2 rounded-full animate-pulse" :class="ui.brandDot"></span>
              </div>
              <span class="px-2.5 py-0.5 rounded-full text-[11px] font-mono font-semibold" :class="ui.modePill">
                剩余 {{ todayComputed.remainingCount }} 场 · {{ todayComputed.nextBadgeText }}
              </span>
            </div>

            <div class="flex-1 overflow-y-auto custom-scroll pr-1.5 space-y-2.5">
              <div v-if="todayComputed.list.length === 0" class="flex h-full items-center justify-center text-xs" :class="ui.textMuted">
                今天还没有日程，享受一下空白吧
              </div>
              <template v-for="item in todayComputed.list" :key="item.id">
                <!-- 已结束 -->
                <div v-if="item.status === 'done'" class="flex items-center gap-3 p-3 rounded-xl border opacity-50 backdrop-blur-sm" :class="ui.listItem">
                  <span class="w-1 h-7 rounded-full shrink-0 bg-slate-500"></span>
                  <div class="w-[74px] shrink-0 font-mono text-[11px] tabular-nums" :class="ui.textMuted">{{ item.isAllDay ? "全天" : `${item.start} - ${item.end}` }}</div>
                  <div class="flex-1 min-w-0 text-[13px] line-through truncate" :class="ui.textMuted">{{ item.title }}</div>
                  <span class="text-[10px]" :class="ui.textMuted">已结束</span>
                </div>

                <!-- 正在进行 -->
                <div v-else-if="item.status === 'active'" class="p-3.5 rounded-2xl border backdrop-blur-md shadow-sm" :class="[ui.activeCard, guofeng ? '' : 'border-2']">
                  <div class="flex items-center justify-between">
                    <div class="flex items-center gap-2">
                      <span class="w-2 h-2 rounded-full" :class="ui.brandDot"></span>
                      <span class="text-[11px]" :class="[ui.accentText, guofeng ? 'font-serif-sc font-semibold' : 'font-bold']">正在进行</span>
                      <span class="text-[11px] font-mono tabular-nums" :class="ui.textMuted">{{ item.isAllDay ? "全天" : `${item.start} - ${item.end}` }}</span>
                    </div>
                    <span class="px-2 py-0.5 rounded-full text-[10px] font-mono font-bold" :class="ui.modePill">
                      {{ item.isAllDay ? "全天" : `剩余 ${item.remainMin} 分钟` }}
                    </span>
                  </div>
                  <div class="mt-2 text-[14px] font-bold truncate" :class="ui.textMain">{{ item.title }}</div>
                  <div class="mt-1 flex items-center justify-between text-[11px]" :class="ui.textMuted">
                    <span>{{ item.location }}</span>
                    <span class="font-semibold">{{ SOURCE_META[item.source].label }}</span>
                  </div>
                  <div class="mt-3 h-2 w-full rounded-full overflow-hidden" :class="ui.progressTrack">
                    <div class="h-full rounded-full transition-all duration-500" :class="ui.progressBar" :style="{ width: `${item.progress}%` }"></div>
                  </div>
                </div>

                <!-- 即将开始 -->
                <div v-else class="flex items-center gap-3 p-3 rounded-xl border backdrop-blur-sm transition" :class="ui.listItem">
                  <span class="w-1 h-8 rounded-full shrink-0" :style="{ background: sourceColor(item.source) }"></span>
                  <div class="w-[70px] shrink-0 font-mono text-[11px] tabular-nums leading-tight" :class="ui.textMain">
                    <div class="font-semibold">{{ item.start }}</div>
                    <div class="text-[10px] mt-0.5" :class="ui.textMuted">{{ item.end }}</div>
                  </div>
                  <div class="flex-1 min-w-0">
                    <div class="text-[13px] font-semibold truncate" :class="ui.textMain">{{ item.title }}</div>
                    <div class="text-[11px] truncate mt-0.5" :class="ui.textMuted">{{ item.location }}</div>
                  </div>
                  <span class="shrink-0 px-2 py-0.5 rounded text-[10px] font-mono font-semibold" :class="ui.badge">
                    {{ item.diffText }}
                  </span>
                </div>
              </template>
            </div>

            <div class="mt-2.5 pt-2 border-t flex items-center justify-between text-[10px] font-mono" :class="[ui.subDivider, ui.textMuted]">
              <span :class="guofeng ? 'font-serif-sc' : ''">{{ footerText }}</span>
              <span class="font-mono">1280 × 480</span>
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
