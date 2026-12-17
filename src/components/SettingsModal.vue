<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { useBoardStore } from "@/stores/useBoardStore";
import type {
  AppConfig,
  CalendarSource,
  GeocodeResult,
  MonitorInfo,
} from "@/types/protocol";
import { defaultConfig } from "@/lib/defaults";
import { validateConfig } from "@/lib/validation";
import { geocodeCity, listMonitors } from "@/lib/api";
import CalendarConnectWizard from "./CalendarConnectWizard.vue";

const emit = defineEmits<{ close: [] }>();

const board = useBoardStore();

function cloneConfig(cfg: AppConfig): AppConfig {
  return JSON.parse(JSON.stringify(cfg)) as AppConfig;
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
  next.weather.cityName = next.weather.cityName.trim();
  next.calendars = next.calendars.map((calendar) => ({
    ...calendar,
    name: calendar.name.trim(),
    url: normalizeCalendarUrl(calendar.url),
    username: calendar.username?.trim() || null,
    password: calendar.password || null,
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

function restoreDefaults(): void {
  const calendars = draft.value.calendars.map((calendar) => ({ ...calendar }));
  draft.value = { ...defaultConfig(), calendars };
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
      text: `已连接「${source.name}」：读取到 ${count} 个日程。`,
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
          <h3>场景与界面皮肤</h3>
          <div class="grid-2">
            <label class="field">
              <span class="field-label">默认场景</span>
              <select v-model="draft.mode" class="field-input" data-testid="settings-mode">
                <option value="work">办公模式（work）</option>
                <option value="student">学习模式（student）</option>
              </select>
              <span class="field-hint">主界面点击左上角模式胶囊也可以切换；这里设置默认值。</span>
            </label>
            <label class="field">
              <span class="field-label">界面皮肤</span>
              <select v-model="draft.skin" class="field-input" data-testid="settings-skin">
                <option value="eink">1. 纸感墨水护眼（E-Ink）</option>
                <option value="braun">2. 博朗工业极简（Braun）</option>
                <option value="cyber">3. 赛博霓虹玻璃（Cyber）</option>
                <option value="qinghua">4. 天青烟雨 · 青绿山水</option>
                <option value="peach">5. 十里桃源 · 暖粉朝霞</option>
                <option value="bamboo">6. 月白琉璃 · 清雅竹韵</option>
              </select>
              <span class="field-hint">三套界面来自同一个 1280×480 布局，保存后立即换肤。</span>
            </label>
          </div>
        </section>


        <section class="section">
          <h3>天气</h3>
          <div class="grid-3">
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
          <span class="field-hint">
            输入城市名后会自动通过 Open-Meteo 地理编码填入经纬度（如「威海」或「朝阳, 辽宁」），也可手动修改。
            天气数据来自 Open-Meteo 免 Key 接口，自动获取当前天气、±2 小时逐小时温度与空气质量；离线时回退本地缓存。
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
            <label class="field source-color-field">
              <span class="field-label">日历来源色标</span>
              <select
                v-model="source.sourceKey"
                class="field-input"
                data-testid="settings-source-key"
              >
                <option value="wecom">企微 · 蓝</option>
                <option value="feishu">飞书 · 绿</option>
                <option value="dingtalk">钉钉 · 橙</option>
                <option value="dida">滴答清单 · 青</option>
                <option value="personal">个人 / 课表 · 紫</option>
              </select>
              <span class="field-hint">
                控制主界面上方来源筛选胶囊的圆点颜色与日程来源色条；修改后点底部「保存」生效。
              </span>
            </label>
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

.source-color-field {
  max-width: 440px;
  margin-top: 2px;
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
