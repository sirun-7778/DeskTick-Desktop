<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useBoardStore } from "@/stores/useBoardStore";
import type {
  AppConfig,
  CalendarSource,
  GeocodeResult,
  MonitorInfo,
  TodoFeedConfig,
} from "@/types/protocol";
import { defaultConfig } from "@/lib/defaults";
import { isHexColor, validateConfig } from "@/lib/validation";
import { geocodeCity, listMonitors } from "@/lib/api";
import { pad2 } from "@/lib/time";
import CalendarConnectWizard from "./CalendarConnectWizard.vue";

const emit = defineEmits<{ close: [] }>();

const board = useBoardStore();

function cloneConfig(cfg: AppConfig): AppConfig {
  return JSON.parse(JSON.stringify(cfg)) as AppConfig;
}

function newTodoFeedId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `todo-feed-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function normalizeCalendarUrl(raw: string): string {
  let value = raw.trim().replace(/^webcal:\/\//i, "https://");
  if (value && !/^[a-z][a-z0-9+.-]*:\/\//i.test(value)) {
    value = `https://${value}`;
  }
  return value;
}

const draft = ref<AppConfig>(cloneConfig(board.config));
const monitors = ref<MonitorInfo[]>([]);
const errors = ref<string[]>([]);
const warnings = ref<string[]>([]);
const saving = ref(false);
const syncing = ref(false);
const syncMessage = ref("");
const wizardOpen = ref(false);
const editingId = ref<string | null>(null);
const calendarMessage = ref<{ kind: "ok" | "error"; text: string } | null>(null);
const geocoding = ref(false);
const geocodeResults = ref<GeocodeResult[]>([]);
const geocodeMessage = ref<{ kind: "ok" | "hint" | "error"; text: string } | null>(null);
const lastGeocodeQuery = ref(draft.value.weather.cityName.trim());

const hours = Array.from({ length: 24 }, (_, index) => index);

const accentValue = computed({
  get: () =>
    draft.value.accentColorOverride && isHexColor(draft.value.accentColorOverride)
      ? draft.value.accentColorOverride
      : "#ff6b00",
  set: (value: string) => {
    draft.value.accentColorOverride = value;
  },
});

const accentLabel = computed(
  () => draft.value.accentColorOverride || "跟随主题",
);

const weatherCityCoordsMismatch = computed(() => {
  const city = draft.value.weather.cityName.trim();
  if (!city || city === "北京") return false;
  const defaults = defaultConfig().weather;
  return (
    Math.abs(draft.value.weather.latitude - defaults.latitude) < 0.01 &&
    Math.abs(draft.value.weather.longitude - defaults.longitude) < 0.01
  );
});

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function placeRegion(result: GeocodeResult): string {
  return [result.admin1?.trim(), result.country?.trim()].filter(Boolean).join(" · ");
}

function clearGeocodeState(): void {
  geocodeResults.value = [];
  geocodeMessage.value = null;
  lastGeocodeQuery.value = "";
}

function onCityInput(): void {
  clearGeocodeState();
}

function applyGeocode(result: GeocodeResult): void {
  const latitude = Math.round(result.latitude * 10000) / 10000;
  const longitude = Math.round(result.longitude * 10000) / 10000;
  draft.value.weather.cityName = result.name;
  draft.value.weather.latitude = latitude;
  draft.value.weather.longitude = longitude;
  lastGeocodeQuery.value = result.name;
  geocodeResults.value = [];
  const region = placeRegion(result);
  geocodeMessage.value = {
    kind: "ok",
    text: `已填入：${result.name}${region ? `（${region}）` : ""} · ${latitude.toFixed(4)}, ${longitude.toFixed(4)}`,
  };
}

async function lookupCity(): Promise<void> {
  const query = draft.value.weather.cityName.trim();
  if (query.length < 2) {
    geocodeResults.value = [];
    geocodeMessage.value = { kind: "error", text: "请输入至少 2 个字的城市名" };
    return;
  }
  geocoding.value = true;
  geocodeResults.value = [];
  geocodeMessage.value = null;
  try {
    const results = await geocodeCity(query);
    if (draft.value.weather.cityName.trim() !== query) return;
    lastGeocodeQuery.value = query;
    if (results.length === 1) {
      applyGeocode(results[0]);
    } else if (results.length > 1) {
      geocodeResults.value = results;
      geocodeMessage.value = {
        kind: "hint",
        text: `找到 ${results.length} 个地点，请选择一个后再保存：`,
      };
    } else {
      geocodeMessage.value = { kind: "error", text: "没有找到匹配的城市，请换个写法或手动填写经纬度。" };
    }
  } catch (error) {
    if (draft.value.weather.cityName.trim() === query) {
      lastGeocodeQuery.value = query;
      geocodeMessage.value = { kind: "error", text: `查找失败：${errorMessage(error)}` };
    }
  } finally {
    geocoding.value = false;
  }
}

async function onCityChange(): Promise<void> {
  const query = draft.value.weather.cityName.trim();
  if (geocoding.value || query.length < 2 || query === lastGeocodeQuery.value) return;
  await lookupCity();
}

async function ensureCityResolved(): Promise<boolean> {
  const query = draft.value.weather.cityName.trim();
  if (query.length >= 2 && query !== lastGeocodeQuery.value) {
    await lookupCity();
  }
  if (geocodeResults.value.length > 0) {
    geocodeMessage.value = {
      kind: "hint",
      text: "找到多个同名地点，请先选择一个再保存。",
    };
    return false;
  }
  return true;
}

function normalizeForSave(source: AppConfig): AppConfig {
  const next = cloneConfig(source);
  next.accentColorOverride = next.accentColorOverride?.trim() || null;
  next.examOrMilestoneTitle = next.examOrMilestoneTitle?.trim() || null;
  next.examOrMilestoneDate = next.examOrMilestoneDate?.trim() || null;
  next.weather.cityName = next.weather.cityName.trim();
  next.weather.customApiUrl = next.weather.customApiUrl?.trim() || null;
  next.hotkeys = {
    toggleFocus: next.hotkeys.toggleFocus.trim(),
    togglePin: next.hotkeys.togglePin.trim(),
    selectPrev: next.hotkeys.selectPrev.trim(),
    selectNext: next.hotkeys.selectNext.trim(),
  };
  next.calendars = next.calendars.map((calendar) => ({
    ...calendar,
    name: calendar.name.trim(),
    url: normalizeCalendarUrl(calendar.url),
    username: calendar.username?.trim() || null,
    password: calendar.password || null,
  }));
  next.todoFeeds = next.todoFeeds.map((feed) => ({
    ...feed,
    name: feed.name.trim(),
    url: feed.url.trim().replace(/^webcal:\/\//i, "https://"),
  }));
  return next;
}

function openCalendarWizard(): void {
  errors.value = [];
  calendarMessage.value = null;
  wizardOpen.value = true;
}

function toggleEdit(id: string): void {
  editingId.value = editingId.value === id ? null : id;
}

function sourceSummary(source: CalendarSource): string {
  const address = source.url.replace(/^https?:\/\//i, "");
  if (source.type === "caldav" || source.type === "exchange") {
    return `${source.username || "未填账号"} · ${address}`;
  }
  return address;
}

function sourceTypeLabel(source: CalendarSource): string {
  if (source.type === "exchange") return "Exchange";
  return source.type === "caldav" ? "CalDAV" : "ICS 订阅";
}

function sourceAddressLabel(source: CalendarSource): string {
  if (source.type === "exchange") return "Exchange 服务器";
  return source.type === "caldav" ? "服务器地址 / 日历地址" : "订阅链接";
}

function clearEditors(): void {
  editingId.value = null;
  errors.value = [];
}

function removeCalendar(index: number): void {
  const removing = draft.value.calendars[index];
  draft.value.calendars.splice(index, 1);
  if (removing && editingId.value === removing.id) {
    editingId.value = null;
  }
  calendarMessage.value = null;
  errors.value = [];
  warnings.value = [];
}

function addTodoFeed(): void {
  const feed: TodoFeedConfig = {
    id: newTodoFeedId(),
    name: "滴答清单待办",
    url: "",
    enabled: true,
    syncIntervalMinutes: 10,
  };
  draft.value.todoFeeds.push(feed);
  errors.value = [];
  warnings.value = [];
}

function removeTodoFeed(index: number): void {
  draft.value.todoFeeds.splice(index, 1);
  errors.value = [];
  warnings.value = [];
}

function restoreDefaults(): void {
  const calendars = draft.value.calendars.map((calendar) => ({ ...calendar }));
  const todoFeeds = draft.value.todoFeeds.map((feed) => ({ ...feed }));
  draft.value = { ...defaultConfig(), calendars, todoFeeds };
  clearEditors();
  warnings.value = [];
  syncMessage.value = "";
  calendarMessage.value = null;
  clearGeocodeState();
  lastGeocodeQuery.value = draft.value.weather.cityName.trim();
}

async function persistDraft(closeOnSuccess: boolean): Promise<boolean> {
  const cityResolved = await ensureCityResolved();
  if (!cityResolved) return false;
  const next = normalizeForSave(draft.value);
  const validationErrors = validateConfig(next);
  if (validationErrors.length > 0) {
    errors.value = validationErrors;
    warnings.value = [];
    return false;
  }
  saving.value = true;
  errors.value = [];
  warnings.value = [];
  try {
    const resultWarnings = await board.saveConfig(next);
    draft.value = cloneConfig(board.config);
    warnings.value = resultWarnings;
    if (closeOnSuccess && resultWarnings.length === 0) {
      emit("close");
    }
    return true;
  } catch (error) {
    errors.value = (error instanceof Error ? error.message : String(error))
      .split("\n")
      .filter(Boolean);
    return false;
  } finally {
    saving.value = false;
  }
}

async function save(): Promise<void> {
  await persistDraft(true);
}

async function connectCalendar(source: CalendarSource): Promise<void> {
  wizardOpen.value = false;
  editingId.value = null;
  calendarMessage.value = null;
  draft.value.calendars.push(source);
  syncMessage.value = "";

  const saved = await persistDraft(false);
  if (!saved) {
    calendarMessage.value = { kind: "error", text: "请先修正上方标出的配置错误，再重新连接。" };
    return;
  }

  syncing.value = true;
  calendarMessage.value = { kind: "ok", text: `正在连接「${source.name}」…` };
  try {
    const schedule = await board.syncCalendars();
    const sourceError = schedule.errors.find((error) => error.sourceId === source.id);
    if (sourceError) {
      calendarMessage.value = {
        kind: "error",
        text: `已保存「${source.name}」，但连接失败：${sourceError.message}`,
      };
      return;
    }
    const count = schedule.items.filter((item) => item.sourceName === source.name).length;
    calendarMessage.value = {
      kind: "ok",
      text: `已连接「${source.name}」：今天读取到 ${count} 个日程。`,
    };
  } catch (error) {
    calendarMessage.value = {
      kind: "error",
      text: `已保存「${source.name}」，但同步失败：${error instanceof Error ? error.message : String(error)}`,
    };
  } finally {
    syncing.value = false;
  }
}

async function syncNow(): Promise<void> {
  syncing.value = true;
  syncMessage.value = "";
  try {
    const schedule = await board.syncCalendars();
    await board.syncWeather();
    syncMessage.value =
      schedule.errors.length > 0
        ? `同步完成，${schedule.errors.length} 个日历源失败（使用已保存配置）`
        : "同步完成（使用已保存配置）";
  } catch (error) {
    syncMessage.value = `同步失败：${
      error instanceof Error ? error.message : String(error)
    }`;
  } finally {
    syncing.value = false;
  }
}

function close(): void {
  emit("close");
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    event.preventDefault();
    if (wizardOpen.value) {
      wizardOpen.value = false;
    } else {
      close();
    }
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  try {
    monitors.value = await listMonitors();
  } catch {
    monitors.value = [];
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div class="settings-overlay" data-testid="settings-modal">
    <div class="modal-panel" role="dialog" aria-modal="true" aria-label="DeskTick 设置">
      <header class="modal-head">
        <div>
          <h2>设置</h2>
          <p>DeskTick 配置中心 · 保存后立即应用</p>
        </div>
        <button
          class="icon-btn"
          type="button"
          title="关闭"
          aria-label="关闭设置"
          data-testid="settings-close"
          @click="close"
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </header>

      <div class="modal-scroll">
        <div v-if="errors.length > 0" class="notice error" role="alert">
          <div v-for="message in errors" :key="message">· {{ message }}</div>
        </div>
        <div v-if="warnings.length > 0" class="notice warning">
          <div>配置已保存，但有以下提醒：</div>
          <div v-for="message in warnings" :key="message">· {{ message }}</div>
        </div>

        <section class="section">
          <h3>场景与外观</h3>
          <div class="grid-3">
            <label class="field">
              <span class="field-label">场景模式</span>
              <select v-model="draft.mode" class="field-input">
                <option value="work">上班模式（work）</option>
                <option value="study">学生模式（study）</option>
                <option value="agent">Agent 模式（agent）</option>
              </select>
              <span class="field-hint">决定左栏倒计时槽位与默认展示内容。</span>
            </label>
            <label class="field">
              <span class="field-label">主题皮肤</span>
              <select v-model="draft.theme" class="field-input">
                <option value="obsidian">Obsidian · 暗黑极简</option>
                <option value="braun">Braun · 博朗工业</option>
                <option value="night-focus">Night Focus · 高对比专注</option>
              </select>
              <span class="field-hint">Agent 可通过 ui_override 临时覆盖。</span>
            </label>
            <label class="field">
              <span class="field-label">布局预设</span>
              <select v-model="draft.layoutPreset" class="field-input">
                <option value="standard_3col">标准三栏 340 / 500 / 440</option>
                <option value="agent_wide">Agent 宽屏 300 / 640 / 340</option>
                <option value="focus_minimal">极简专注 300 / 980（隐藏右栏）</option>
              </select>
              <span class="field-hint">1280×480 基准画布内等比铺排。</span>
            </label>
          </div>
          <div class="field">
            <span class="field-label">强调色覆盖</span>
            <div class="accent-row">
              <input
                v-model="accentValue"
                class="color-input"
                type="color"
                aria-label="强调色"
              />
              <span class="accent-value mono">{{ accentLabel }}</span>
              <button
                v-if="draft.accentColorOverride"
                class="ghost-btn small-btn"
                type="button"
                @click="draft.accentColorOverride = null"
              >
                清除覆盖
              </button>
            </div>
            <span class="field-hint">只覆盖 --accent-primary，需为 #RRGGBB；其余边框与背景维持当前主题。</span>
          </div>
        </section>

        <section class="section">
          <h3>目标倒计时</h3>
          <div class="grid-2">
            <label class="field">
              <span class="field-label">考试 / 目标名称</span>
              <input
                v-model="draft.examOrMilestoneTitle"
                class="field-input"
                type="text"
                maxlength="40"
                placeholder="如 考研初试 / 项目上线"
              />
            </label>
            <label class="field">
              <span class="field-label">目标日期</span>
              <input
                v-model="draft.examOrMilestoneDate"
                class="field-input"
                type="date"
              />
              <span class="field-hint">学生模式下显示；按本地时区当日计算天数。</span>
            </label>
          </div>
        </section>

        <section class="section">
          <h3>天气</h3>
          <div class="grid-3">
            <label class="field">
              <span class="field-label">服务</span>
              <select v-model="draft.weather.provider" class="field-input">
                <option value="open-meteo">Open-Meteo</option>
                <option value="custom">自定义（Open-Meteo 兼容）</option>
              </select>
            </label>
            <div class="field">
              <span class="field-label">城市名称</span>
              <div class="city-lookup-row">
                <input
                  v-model="draft.weather.cityName"
                  class="field-input"
                  type="text"
                  maxlength="40"
                  placeholder="北京"
                  data-testid="settings-city"
                  @input="onCityInput"
                  @change="onCityChange"
                  @keyup.enter="lookupCity"
                />
                <button
                  class="ghost-btn small-btn city-lookup-btn"
                  type="button"
                  :disabled="geocoding"
                  @click="lookupCity"
                >
                  {{ geocoding ? "查找中…" : "查找城市" }}
                </button>
              </div>
            </div>
            <label class="field">
              <span class="field-label">刷新周期（分钟）</span>
              <input
                v-model.number="draft.weather.refreshMinutes"
                class="field-input"
                type="number"
                min="1"
                max="1440"
              />
            </label>
            <label class="field">
              <span class="field-label">纬度（自动填入）</span>
              <input
                v-model.number="draft.weather.latitude"
                class="field-input"
                type="number"
                step="0.0001"
                min="-90"
                max="90"
                data-testid="settings-latitude"
              />
            </label>
            <label class="field">
              <span class="field-label">经度（自动填入）</span>
              <input
                v-model.number="draft.weather.longitude"
                class="field-input"
                type="number"
                step="0.0001"
                min="-180"
                max="180"
                data-testid="settings-longitude"
              />
            </label>
            <label class="field">
              <span class="field-label">自定义接口地址</span>
              <input
                v-model="draft.weather.customApiUrl"
                class="field-input"
                type="url"
                placeholder="仅自定义服务时使用"
              />
            </label>
          </div>
          <div
            v-if="geocodeMessage"
            class="geo-message"
            :class="geocodeMessage.kind"
            role="status"
          >
            {{ geocodeMessage.text }}
          </div>
          <div v-if="geocodeResults.length > 0" class="geo-results">
            <button
              v-for="(result, index) in geocodeResults"
              :key="`${result.name}-${result.latitude}-${result.longitude}-${index}`"
              class="geo-result"
              type="button"
              @click="applyGeocode(result)"
            >
              <span class="geo-name">{{ result.name }}</span>
              <span class="geo-region">{{ placeRegion(result) }}</span>
              <span class="geo-coords mono">{{ result.latitude.toFixed(4) }}, {{ result.longitude.toFixed(4) }}</span>
            </button>
          </div>
          <p v-if="weatherCityCoordsMismatch" class="field-hint weather-mismatch">
            城市名与当前经纬度可能不一致：经纬度仍是北京的默认值，请点击「查找城市」自动获取。
          </p>
          <span class="field-hint">
            输入城市名后会自动通过 Open-Meteo 地理编码填入经纬度（如「威海」或「朝阳, 辽宁」），也可手动修改。
            离线时自动回退到本地缓存；接口需返回 Open-Meteo 的 current / daily 结构。
          </span>
        </section>

        <section class="section">
          <div class="section-head">
            <h3>日历与日程（只读）</h3>
            <button class="ghost-btn" type="button" @click="openCalendarWizard">
              + 连接日历
            </button>
          </div>
          <p class="section-hint">
            支持飞书、企业微信、钉钉、滴答清单以及其他日历订阅。只读同步，不会修改你的日历；
            点「连接日历」按步骤操作即可。
          </p>
          <div
            v-if="calendarMessage"
            class="connection-result"
            :class="calendarMessage.kind"
            role="status"
          >
            {{ calendarMessage.text }}
          </div>
          <div v-if="draft.calendars.length === 0" class="empty-sources">
            还没有连接日历。点右上角「连接日历」，选你正在使用的应用，照着步骤连接。
          </div>
          <div
            v-for="(source, index) in draft.calendars"
            :key="source.id"
            class="source-card"
          >
            <div class="source-top">
              <span class="source-index mono">#{{ index + 1 }}</span>
              <span class="source-type">{{ sourceTypeLabel(source) }}</span>
              <strong class="source-name">{{ source.name || "未命名日历" }}</strong>
              <label class="check-inline">
                <input v-model="source.enabled" type="checkbox" />
                启用
              </label>
              <button
                class="ghost-btn small-btn"
                type="button"
                @click="toggleEdit(source.id)"
              >
                {{ editingId === source.id ? "收起" : "编辑" }}
              </button>
              <button
                class="ghost-btn danger small-btn"
                type="button"
                @click="removeCalendar(index)"
              >
                删除
              </button>
            </div>
            <div class="source-summary">{{ sourceSummary(source) }}</div>
            <div v-if="editingId === source.id" class="source-edit">
              <div class="grid-2">
                <label class="field">
                  <span class="field-label">显示名称</span>
                  <input
                    v-model="source.name"
                    class="field-input"
                    type="text"
                    maxlength="40"
                  />
                </label>
                <label class="field">
                  <span class="field-label">同步周期（分钟）</span>
                  <input
                    v-model.number="source.syncIntervalMinutes"
                    class="field-input"
                    type="number"
                    min="1"
                    max="1440"
                  />
                </label>
              </div>
              <label class="field">
                <span class="field-label">
                  {{ sourceAddressLabel(source) }}
                </span>
                <input
                  v-model="source.url"
                  class="field-input"
                  type="url"
                />
              </label>
              <div v-if="source.type !== 'ics'" class="grid-2">
                <label class="field">
                  <span class="field-label">账号 / 用户名</span>
                  <input
                    v-model="source.username"
                    class="field-input"
                    type="text"
                    autocomplete="off"
                  />
                </label>
                <label class="field">
                  <span class="field-label">专用密码</span>
                  <input
                    v-model="source.password"
                    class="field-input"
                    type="password"
                    autocomplete="new-password"
                    placeholder="只保存在本机"
                  />
                </label>
              </div>
              <p class="source-edit-hint">
                改完点底部「保存」生效。想换一种连接方式，可以删除这个源后用「连接日历」重新添加。
              </p>
            </div>
          </div>
        </section>

        <section class="section">
          <div class="section-head">
            <h3>待办自动同步（只读）</h3>
            <button class="ghost-btn" type="button" @click="addTodoFeed">
              + 连接滴答清单待办
            </button>
          </div>
          <p class="section-hint">
            在滴答清单桌面端：头像 → 设置 → 关联与导入 → 其他 → 订阅滴答清单 → 获取 URL，
            选择要同步的清单并复制链接，粘贴到下面。DeskTick 会按周期自动拉取有日期的任务，
            合并到「待办 / DDL」，不需要手工导出导入。
          </p>
          <p class="section-hint">
            只读：滴答清单里的新增、修改、完成或删除会在下次同步时反映到 DeskTick；
            在 DeskTick 本地勾选/置顶不会写回滴答清单。滴答清单订阅只包含有日期的任务，
            已完成的任务不会出现在订阅中。
          </p>
          <div v-if="draft.todoFeeds.length === 0" class="empty-sources">
            还没有待办同步源。点击右上角「连接滴答清单待办」添加。
          </div>
          <div v-for="(feed, index) in draft.todoFeeds" :key="feed.id" class="source-card">
            <div class="source-top">
              <span class="source-index mono">#{{ index + 1 }}</span>
              <span class="source-type">待办订阅</span>
              <strong class="source-name">{{ feed.name || "未命名待办源" }}</strong>
              <label class="check-inline">
                <input v-model="feed.enabled" type="checkbox" />
                启用
              </label>
              <button
                class="ghost-btn danger small-btn"
                type="button"
                @click="removeTodoFeed(index)"
              >
                删除
              </button>
            </div>
            <div class="grid-2">
              <label class="field">
                <span class="field-label">显示名称</span>
                <input v-model="feed.name" class="field-input" type="text" maxlength="40" />
              </label>
              <label class="field">
                <span class="field-label">同步周期（分钟）</span>
                <input
                  v-model.number="feed.syncIntervalMinutes"
                  class="field-input"
                  type="number"
                  min="1"
                  max="1440"
                />
              </label>
            </div>
            <label class="field">
              <span class="field-label">滴答清单「获取 URL」链接</span>
              <input
                v-model="feed.url"
                class="field-input"
                type="url"
                placeholder="https://dida365.com/pub/calendar/feeds/..."
              />
            </label>
            <p class="source-edit-hint">保存后会自动尝试同步一次；之后按周期在后台自动同步。</p>
          </div>
        </section>

        <section class="section">
          <h3>窗口与多屏</h3>
          <div class="grid-2">
            <label class="field">
              <span class="field-label">目标显示器</span>
              <select v-model="draft.targetMonitorIndex" class="field-input">
                <option :value="null">窗口模式（不强制全屏）</option>
                <option
                  v-for="monitor in monitors"
                  :key="monitor.index"
                  :value="monitor.index"
                >
                  {{ monitor.index + 1 }}. {{ monitor.name || "显示器" }} ·
                  {{ monitor.width }}×{{ monitor.height
                  }}{{ monitor.isPrimary ? " · 主屏" : "" }}
                </option>
              </select>
              <span class="field-hint">
                {{ monitors.length > 0 ? `检测到 ${monitors.length} 台显示器；` : "" }}全屏时内容按 8:3 等比居中。
              </span>
            </label>
            <label class="check-field">
              <input v-model="draft.alwaysOnTop" type="checkbox" />
              <span>窗口置顶（always on top）</span>
            </label>
          </div>
        </section>

        <section class="section">
          <h3>快捷键</h3>
          <div class="grid-2">
            <label class="field">
              <span class="field-label">聚焦倒计时 · 全局</span>
              <input v-model="draft.hotkeys.toggleFocus" class="field-input mono" type="text" placeholder="Alt+F" />
            </label>
            <label class="field">
              <span class="field-label">置顶选中待办 · 全局</span>
              <input v-model="draft.hotkeys.togglePin" class="field-input mono" type="text" placeholder="Alt+P" />
            </label>
            <label class="field">
              <span class="field-label">选择上一项 · 窗口内</span>
              <input v-model="draft.hotkeys.selectPrev" class="field-input mono" type="text" placeholder="Alt+Up" />
            </label>
            <label class="field">
              <span class="field-label">选择下一项 · 窗口内</span>
              <input v-model="draft.hotkeys.selectNext" class="field-input mono" type="text" placeholder="Alt+Down" />
            </label>
          </div>
          <span class="field-hint">
            形如 Alt+F、Ctrl+Shift+K。焦点与置顶为系统级全局快捷键，保存时会校验注册结果；
            上下选择只在 DeskTick 窗口聚焦时生效，避免劫持系统 Alt+↑/↓。
          </span>
        </section>

        <section class="section">
          <h3>夜间休眠与防残影</h3>
          <div class="grid-2">
            <label class="check-field">
              <input v-model="draft.nightSleep.enabled" type="checkbox" />
              <span>启用夜间休眠降亮</span>
            </label>
            <label class="check-field">
              <input v-model="draft.pixelShift.enabled" type="checkbox" />
              <span>启用微像素偏移（Pixel Shift）</span>
            </label>
          </div>
          <div class="grid-3">
            <label class="field">
              <span class="field-label">休眠开始</span>
              <select v-model.number="draft.nightSleep.startHour" class="field-input">
                <option v-for="hour in hours" :key="hour" :value="hour">{{ pad2(hour) }}:00</option>
              </select>
            </label>
            <label class="field">
              <span class="field-label">休眠结束</span>
              <select v-model.number="draft.nightSleep.endHour" class="field-input">
                <option v-for="hour in hours" :key="hour" :value="hour">{{ pad2(hour) }}:00</option>
              </select>
            </label>
            <label class="field">
              <span class="field-label">临时唤醒（秒）</span>
              <input
                v-model.number="draft.nightSleep.wakeSeconds"
                class="field-input"
                type="number"
                min="1"
                max="3600"
              />
            </label>
            <label class="field">
              <span class="field-label">休眠时内容可见度 {{ Math.round(draft.nightSleep.dimOpacity * 100) }}%</span>
              <input
                v-model.number="draft.nightSleep.dimOpacity"
                type="range"
                min="0.05"
                max="0.95"
                step="0.01"
                class="range-input"
              />
            </label>
            <label class="field">
              <span class="field-label">像素偏移周期（分钟）</span>
              <input
                v-model.number="draft.pixelShift.intervalMinutes"
                class="field-input"
                type="number"
                min="1"
                max="1440"
              />
            </label>
            <label class="field">
              <span class="field-label">最大偏移（像素）</span>
              <input
                v-model.number="draft.pixelShift.maxOffsetPx"
                class="field-input"
                type="number"
                min="0"
                max="8"
              />
            </label>
          </div>
          <span class="field-hint">
            休眠支持跨午夜区间（如 23 点至次日 7 点）；鼠标 / 键盘操作会临时唤醒。
          </span>
        </section>

        <section class="section">
          <h3>Agent 与本地服务</h3>
          <div class="grid-2">
            <label class="field">
              <span class="field-label">心跳超时（秒）</span>
              <input
                v-model.number="draft.agentTimeoutSeconds"
                class="field-input"
                type="number"
                min="10"
                max="86400"
              />
              <span class="field-hint">超过该时间未收到 /api/agent 请求，自动回落 idle + sleep。</span>
            </label>
            <label class="field">
              <span class="field-label">本地 HTTP 端口</span>
              <input
                v-model.number="draft.localHttpPort"
                class="field-input"
                type="number"
                min="1024"
                max="65535"
                data-testid="settings-port"
              />
              <span class="field-hint">修改后若端口可用会立即重启本地服务；仅绑定 127.0.0.1。</span>
            </label>
          </div>
          <div class="endpoint-box">
            <div class="endpoint-row">
              <span class="field-label">本地接口</span>
              <code>http://127.0.0.1:{{ draft.localHttpPort }}</code>
            </div>
            <div class="endpoint-row">
              <span class="field-label">MCP 启动命令</span>
              <code>desktick --mcp</code>
            </div>
            <p class="section-hint">
              GET /health · GET /api/state · POST /api/agent · POST /api/focus/start。
              更多用法见 README 与 scripts/mock_agent.py。
            </p>
          </div>
        </section>
      </div>

      <footer class="modal-foot">
        <div class="sync-area">
          <button class="ghost-btn" type="button" :disabled="syncing" @click="syncNow">
            {{ syncing ? "同步中…" : "立即同步" }}
          </button>
          <span class="sync-note">{{ syncMessage || "使用已保存的配置同步日历与天气" }}</span>
        </div>
        <div class="actions">
          <button class="ghost-btn" type="button" @click="restoreDefaults">
            恢复默认（保留日历）
          </button>
          <button class="ghost-btn" type="button" @click="close">取消</button>
          <button
            class="primary-btn"
            type="button"
            :disabled="saving"
            data-testid="settings-save"
            @click="save"
          >
            {{ saving ? "保存中…" : "保存" }}
          </button>
        </div>
      </footer>
    </div>
    <CalendarConnectWizard
      v-if="wizardOpen"
      @add="connectCalendar"
      @close="wizardOpen = false"
    />
  </div>
</template>

<style scoped>
.settings-overlay {
  position: fixed;
  inset: 0;
  z-index: 70;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  background: rgba(2, 3, 5, 0.62);
  backdrop-filter: blur(8px);
  animation: settings-in 160ms ease-out;
}

.modal-panel {
  display: flex;
  flex-direction: column;
  width: min(1040px, 100%);
  max-height: calc(100vh - 32px);
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 18px;
  background-color: var(--bg-panel);
  background-image: var(--panel-gradient);
  box-shadow: 0 30px 80px rgba(0, 0, 0, 0.55);
}

.modal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 22px;
  border-bottom: 1px solid var(--border-subtle);
}

.modal-head h2 {
  margin: 0;
  font-size: 16px;
  letter-spacing: -0.01em;
}

.modal-head p {
  margin: 3px 0 0;
  font-size: 10.5px;
  color: var(--text-muted);
}

.modal-scroll {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 16px;
  min-height: 0;
  padding: 16px 22px;
  overflow-y: auto;
}

.notice {
  padding: 9px 12px;
  border-radius: 10px;
  font-size: 11.5px;
  line-height: 1.55;
  white-space: pre-wrap;
}

.notice.error {
  border: 1px solid rgba(239, 68, 68, 0.4);
  background: rgba(239, 68, 68, 0.1);
  color: var(--accent-danger);
}

.notice.warning {
  border: 1px solid color-mix(in srgb, var(--accent-warning) 45%, transparent);
  background: color-mix(in srgb, var(--accent-warning) 10%, transparent);
  color: var(--accent-warning);
}

.section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--border-subtle);
}

.section:last-child {
  padding-bottom: 0;
  border-bottom: none;
}

.section h3 {
  margin: 0;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.16em;
  color: var(--text-muted);
  text-transform: uppercase;
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.section-hint {
  margin: 0;
  font-size: 10.5px;
  line-height: 1.55;
  color: var(--text-muted);
}

.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 14px;
}

.grid-3 {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
}

.field-label {
  font-size: 11px;
  color: var(--text-secondary);
}

.field-hint {
  font-size: 10px;
  line-height: 1.45;
  color: var(--text-muted);
}

.field-input {
  width: 100%;
  padding: 7px 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--bg-inset);
  color: var(--text-primary);
  color-scheme: dark;
  font-size: 12px;
  transition: border-color var(--transition-fast), background var(--transition-fast);
}

.field-input.mono {
  font-family: var(--font-mono);
}

.field-input::placeholder {
  color: var(--text-muted);
}

.field-input:focus {
  outline: none;
  border-color: var(--accent-primary);
  background: var(--bg-panel);
}

.city-lookup-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.city-lookup-row .field-input {
  flex: 1;
  min-width: 0;
}

.city-lookup-btn {
  flex: none;
  white-space: nowrap;
}

.geo-message {
  font-size: 10.5px;
  line-height: 1.5;
}

.geo-message.ok { color: var(--accent-primary); }
.geo-message.hint { color: var(--accent-warning); }
.geo-message.error { color: var(--accent-danger); }

.geo-results {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.geo-result {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--bg-inset);
  color: var(--text-secondary);
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}

.geo-result:hover {
  border-color: var(--accent-primary);
  color: var(--text-primary);
}

.geo-name {
  min-width: 64px;
  color: var(--text-primary);
  font-weight: 650;
}

.geo-region {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.geo-coords {
  color: var(--text-muted);
  font-size: 10px;
}

.weather-mismatch {
  color: var(--accent-warning);
}

.range-input {
  width: 100%;
  accent-color: var(--accent-primary);
}

.accent-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.color-input {
  width: 40px;
  height: 30px;
  padding: 2px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--bg-inset);
  cursor: pointer;
}

.accent-value {
  font-size: 11.5px;
  color: var(--text-secondary);
}

.small-btn {
  padding: 4px 9px;
  font-size: 10.5px;
}

.check-field {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--text-secondary);
}

.check-field input,
.check-inline input {
  accent-color: var(--accent-primary);
}

.check-inline {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11.5px;
  color: var(--text-secondary);
}

.empty-sources {
  padding: 16px;
  border: 1px dashed var(--border-subtle);
  border-radius: 12px;
  text-align: center;
  font-size: 11.5px;
  color: var(--text-muted);
}

.connection-result {
  padding: 8px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 9px;
  font-size: 11px;
  line-height: 1.55;
  white-space: pre-wrap;
}

.connection-result.ok {
  border-color: color-mix(in srgb, var(--accent-primary) 40%, transparent);
  background: var(--accent-primary-soft);
  color: var(--text-primary);
}

.connection-result.error {
  border-color: color-mix(in srgb, var(--accent-danger) 45%, transparent);
  background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
  color: var(--accent-danger);
}

.source-card {
  display: flex;
  flex-direction: column;
  gap: 9px;
  padding: 12px;
  border: 1px solid var(--border-subtle);
  border-radius: 12px;
  background: var(--bg-inset);
}

.source-top {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}

.source-top .danger {
  margin-left: 0;
}

.source-index {
  font-size: 11px;
  color: var(--text-muted);
}

.source-type {
  padding: 2px 6px;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  color: var(--text-muted);
  font-size: 9px;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}

.source-name {
  flex: 1;
  min-width: 96px;
  overflow: hidden;
  color: var(--text-primary);
  font-size: 12.5px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.source-summary {
  overflow: hidden;
  color: var(--text-muted);
  font-size: 10.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.source-edit {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border-subtle);
}

.source-edit-hint {
  margin: 0;
  color: var(--text-muted);
  font-size: 10px;
  line-height: 1.5;
}

.danger:hover {
  border-color: var(--accent-danger);
  color: var(--accent-danger);
}

.endpoint-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 11px 12px;
  border: 1px solid var(--border-subtle);
  border-radius: 12px;
  background: var(--bg-inset);
}

.endpoint-row {
  display: flex;
  align-items: baseline;
  gap: 10px;
}

.endpoint-row code {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--text-secondary);
}

.modal-foot {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 11px 22px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-panel);
}

.sync-area {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.sync-note {
  overflow: hidden;
  font-size: 10.5px;
  color: var(--text-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.actions {
  display: flex;
  flex: none;
  gap: 8px;
}

.primary-btn {
  padding: 8px 18px;
  border: none;
  border-radius: 9px;
  background: var(--accent-primary);
  color: var(--on-accent);
  font-size: 12px;
  font-weight: 700;
  transition: filter var(--transition-fast), transform var(--transition-fast);
}

.primary-btn:hover:not(:disabled) {
  filter: brightness(1.06);
  transform: translateY(-1px);
}

.primary-btn:disabled {
  opacity: 0.6;
  cursor: default;
}

@keyframes settings-in {
  from {
    opacity: 0;
    transform: scale(0.985);
  }
  to {
    opacity: 1;
    transform: scale(1);
  }
}

@media (max-width: 760px) {
  .grid-2,
  .grid-3 {
    grid-template-columns: 1fr;
  }

  .modal-foot {
    flex-direction: column;
    align-items: stretch;
  }

  .actions {
    justify-content: flex-end;
  }
}

@media (prefers-reduced-motion: reduce) {
  .settings-overlay {
    animation: none;
  }
}
</style>
