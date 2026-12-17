<script setup lang="ts">
import { computed, ref } from "vue";
import type { CalendarSource, CalendarSourceType, SourceKey } from "@/types/protocol";

const emit = defineEmits<{
  add: [source: CalendarSource];
  close: [];
}>();

type ProviderId = "feishu" | "wecom" | "dingtalk" | "dida" | "ics" | "caldav";

interface ProviderOption {
  id: ProviderId;
  name: string;
  badge: string;
  accent: string;
  summary: string;
  kind: CalendarSourceType;
  sourceKey: SourceKey;
  defaultName: string;
  defaultUrl?: string;
  urlLabel: string;
  urlPlaceholder: string;
  steps: string[];
  note?: string;
}

const providers: ProviderOption[] = [
  {
    id: "feishu",
    name: "飞书日历",
    badge: "飞",
    accent: "#3370ff",
    summary: "用飞书自带的日历同步",
    kind: "caldav",
    sourceKey: "feishu",
    defaultName: "飞书日历",
    defaultUrl: "https://caldav.feishu.cn",
    urlLabel: "服务器地址",
    urlPlaceholder: "https://caldav.feishu.cn",
    steps: [
      "打开飞书桌面端，点击头像 → 设置 → 日历。",
      "找到「CalDAV 同步」，选择要同步的设备，点击「生成」，记下用户名和专用密码。",
      "服务器地址已帮你填好；只需再填用户名和专用密码。DeskTick 会自动找到你的日历。",
    ],
  },
  {
    id: "wecom",
    name: "企业微信",
    badge: "企",
    accent: "#2f8f83",
    summary: "用企业微信的 Exchange 账户同步",
    kind: "exchange",
    sourceKey: "wecom",
    defaultName: "企业微信日程",
    defaultUrl: "https://wecom.work",
    urlLabel: "服务器",
    urlPlaceholder: "wecom.work",
    steps: [
      "打开企业微信，点击头像 → 设置 → 日程 → 同步至其他日历。",
      "页面会显示 Exchange 账户信息：复制账号 / 用户名，点击「获取密码」并复制专用密码。",
      "服务器已填好（wecom.work）；填入账号和专用密码即可。DeskTick 会用 Exchange ActiveSync 只读拉取日程。",
    ],
  },
  {
    id: "dingtalk",
    name: "钉钉日历",
    badge: "钉",
    accent: "#1677ff",
    summary: "用钉钉自带的日历同步",
    kind: "caldav",
    sourceKey: "dingtalk",
    defaultName: "钉钉日历",
    defaultUrl: "https://calendar.dingtalk.com",
    urlLabel: "服务器地址",
    urlPlaceholder: "https://calendar.dingtalk.com",
    steps: [
      "打开钉钉，进入 日历 → 日历设置 → 同步 → CalDAV 同步 → 进入配置。",
      "选择你的设备，点击「生成」，记下用户名和专用密码。",
      "服务器地址已填好；填入用户名和专用密码即可。",
    ],
  },
  {
    id: "dida",
    name: "滴答清单",
    badge: "滴",
    accent: "#4a7cff",
    summary: "粘贴滴答清单生成的订阅链接",
    kind: "ics",
    sourceKey: "personal",
    defaultName: "滴答清单",
    urlLabel: "订阅链接",
    urlPlaceholder: "https://...",
    steps: [
      "打开滴答清单桌面端，点击头像 → 设置 → 关联与导入 → 其他 → 订阅滴答清单。",
      "点击「获取 URL」，选择要显示的清单，复制生成的链接。",
      "把链接粘贴到下边。DeskTick 只读拉取，不会修改你的任务。",
    ],
    note: "订阅里带日期的条目会出现在日程列表中；可以随时暂停或删除连接。",
  },
  {
    id: "ics",
    name: "其他日历订阅",
    badge: "ICS",
    accent: "#8b5cf6",
    summary: "任何 .ics 订阅链接",
    kind: "ics",
    sourceKey: "personal",
    defaultName: "日历订阅",
    urlLabel: "订阅链接",
    urlPlaceholder: "https://.../calendar.ics",
    steps: [
      "在日历应用的设置中找到「订阅」「iCal」或「ICS 链接」并复制。",
      "把链接粘贴到下边即可；如果拿到的是导出文件，请先在原应用生成订阅链接。",
    ],
  },
  {
    id: "caldav",
    name: "其他 CalDAV 日历",
    badge: "DAV",
    accent: "#a8784d",
    summary: "服务器地址 + 账号 + 专用密码",
    kind: "caldav",
    sourceKey: "personal",
    defaultName: "CalDAV 日历",
    urlLabel: "服务器地址 / 日历地址",
    urlPlaceholder: "https://caldav.example.com",
    steps: [
      "填写服务器地址、用户名和密码（或应用专用密码）。",
      "如果拿到的是完整日历地址，也可以直接粘贴；DeskTick 会先自动查找日历，找不到时再按完整地址连接。",
    ],
  },
];

const selectedId = ref<ProviderId | null>(null);
const name = ref("");
const url = ref("");
const username = ref("");
const password = ref("");
const error = ref("");

const selected = computed(
  () => providers.find((provider) => provider.id === selectedId.value) ?? null,
);

function choose(provider: ProviderOption): void {
  selectedId.value = provider.id;
  name.value = provider.defaultName;
  url.value = provider.defaultUrl ?? "";
  username.value = "";
  password.value = "";
  error.value = "";
}

function back(): void {
  selectedId.value = null;
  error.value = "";
}

function newSourceId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `calendar-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function normalizeAddress(raw: string): string {
  let value = raw.trim();
  if (value.toLowerCase().startsWith("webcal://")) {
    value = `https://${value.slice("webcal://".length)}`;
  } else if (value && !/^[a-z][a-z0-9+.-]*:\/\//i.test(value)) {
    value = `https://${value}`;
  }
  return value;
}

function submit(): void {
  const provider = selected.value;
  if (!provider) return;
  error.value = "";

  const normalizedUrl = normalizeAddress(url.value);
  if (!normalizedUrl) {
    error.value = provider.kind === "ics" ? "请粘贴订阅链接。" : "请填写服务器地址。";
    return;
  }
  try {
    const parsed = new URL(normalizedUrl);
    if (!["http:", "https:"].includes(parsed.protocol)) {
      error.value = "只支持 http(s) 地址。";
      return;
    }
  } catch {
    error.value = "地址格式不正确，请检查后再试。";
    return;
  }

  const needsCredentials = provider.kind !== "ics";
  if (needsCredentials && (!username.value.trim() || !password.value)) {
    error.value = "请填写账号 / 用户名和专用密码（或密码）。";
    return;
  }

  const source: CalendarSource = {
    id: newSourceId(),
    name: name.value.trim() || provider.defaultName,
    type: provider.kind,
    sourceKey: provider.sourceKey,
    url: normalizedUrl,
    username: needsCredentials ? username.value.trim() : null,
    password: needsCredentials ? password.value : null,
    enabled: true,
    syncIntervalMinutes: 10,
  };
  emit("add", source);
}

function close(): void {
  emit("close");
}
</script>

<template>
  <div class="calendar-wizard-overlay">
    <div class="wizard-panel" role="dialog" aria-modal="true" aria-label="连接日历">
      <header class="wizard-head">
        <div class="head-left">
          <button v-if="selected" class="wizard-icon-btn" type="button" title="返回" aria-label="返回平台选择" @click="back">
            ←
          </button>
          <div>
            <h2>{{ selected ? `连接 ${selected.name}` : "连接日历" }}</h2>
            <p>{{ selected ? selected.summary : "只读同步 · 选一个你正在使用的日历，按步骤连接即可" }}</p>
          </div>
        </div>
        <button class="wizard-icon-btn" type="button" title="关闭" aria-label="关闭连接日历" @click="close">✕</button>
      </header>

      <div class="wizard-body">
        <template v-if="!selected">
          <div class="provider-grid">
            <button
              v-for="provider in providers"
              :key="provider.id"
              class="provider-card"
              type="button"
              @click="choose(provider)"
            >
              <span class="provider-badge" :style="{ backgroundColor: provider.accent }">{{ provider.badge }}</span>
              <span class="provider-copy">
                <strong>{{ provider.name }}</strong>
                <small>{{ provider.summary }}</small>
              </span>
            </button>
          </div>
          <p class="privacy-note">
            这些连接全部只读取日程，不会修改或删除你的日历；连接后可以暂停或删除。需要的是日历应用自己给出的同步密码，不是开发者 API。
          </p>
        </template>

        <template v-else>
          <div class="wizard-grid">
            <section class="guide-card">
              <h3>怎么拿到这些信息</h3>
              <ol class="steps">
                <li v-for="(step, index) in selected.steps" :key="index">{{ step }}</li>
              </ol>
              <p v-if="selected.note" class="provider-note">{{ selected.note }}</p>
            </section>

            <section class="form-card">
              <label class="wizard-field">
                <span>显示名称（可改）</span>
                <input v-model="name" class="wizard-input" type="text" maxlength="40" />
              </label>
              <label class="wizard-field">
                <span>{{ selected.urlLabel }}</span>
                <input
                  v-model="url"
                  class="wizard-input"
                  type="url"
                  :placeholder="selected.urlPlaceholder"
                  autocomplete="off"
                />
              </label>
              <template v-if="selected.kind !== 'ics'">
                <label class="wizard-field">
                  <span>账号 / 用户名</span>
                  <input v-model="username" class="wizard-input" type="text" autocomplete="off" placeholder="粘贴日历页面给出的用户名" />
                </label>
                <label class="wizard-field">
                  <span>{{ selected.kind === "exchange" ? "密码 / 专用密码" : "专用密码" }}</span>
                  <input v-model="password" class="wizard-input" type="password" autocomplete="new-password" placeholder="只保存在本机" />
                </label>
              </template>
              <p v-if="error" class="wizard-error" role="alert">{{ error }}</p>
            </section>
          </div>

          <p class="privacy-note">填好后点击「添加并连接」，DeskTick 会保存并马上尝试读取你的日历。密码只保存在本机配置文件里。</p>
        </template>
      </div>

      <footer class="wizard-foot">
        <button class="wizard-ghost" type="button" @click="close">取消</button>
        <button v-if="selected" class="wizard-primary" type="button" @click="submit">添加并连接</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.calendar-wizard-overlay {
  position: fixed;
  inset: 0;
  z-index: 85;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  background: rgba(2, 3, 5, 0.72);
  backdrop-filter: blur(10px);
}

.wizard-panel {
  display: flex;
  flex-direction: column;
  width: min(900px, 100%);
  max-height: calc(100vh - 32px);
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 18px;
  background-color: var(--bg-panel);
  background-image: var(--panel-gradient);
  box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
}

.wizard-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 22px;
  border-bottom: 1px solid var(--border-subtle);
}

.head-left {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.wizard-head h2 {
  margin: 0;
  font-size: 16px;
  letter-spacing: -0.01em;
}

.wizard-head p {
  margin: 3px 0 0;
  font-size: 11px;
  color: var(--text-muted);
}

.wizard-icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  flex: none;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  font-size: 13px;
}

.wizard-icon-btn:hover {
  border-color: var(--border-strong);
  color: var(--text-primary);
}

.wizard-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 18px 22px;
  overflow-y: auto;
}

.provider-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.provider-card {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--border-subtle);
  border-radius: 12px;
  background: var(--bg-inset);
  color: var(--text-primary);
  text-align: left;
  cursor: pointer;
  transition: border-color 140ms ease, background 140ms ease, transform 140ms ease;
}

.provider-card:hover {
  border-color: var(--border-strong);
  background: var(--bg-card-hover);
  transform: translateY(-1px);
}

.provider-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  flex: none;
  border-radius: 10px;
  color: #fff;
  font-size: 11px;
  font-weight: 800;
  letter-spacing: -0.02em;
}

.provider-copy {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.provider-copy strong {
  font-size: 12.5px;
  font-weight: 650;
}

.provider-copy small {
  color: var(--text-muted);
  font-size: 10.5px;
  line-height: 1.4;
}

.wizard-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.05fr) minmax(0, 0.95fr);
  gap: 16px;
  align-items: start;
}

.guide-card,
.form-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--border-subtle);
  border-radius: 12px;
  background: var(--bg-inset);
}

.guide-card h3 {
  margin: 0;
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.08em;
}

.steps {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 0;
  padding-left: 20px;
  color: var(--text-secondary);
  font-size: 12px;
  line-height: 1.65;
}

.steps li::marker {
  color: var(--accent-primary);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 700;
}

.provider-note {
  margin: 0;
  padding-top: 10px;
  border-top: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 10.5px;
  line-height: 1.55;
}

.wizard-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.wizard-field > span {
  color: var(--text-secondary);
  font-size: 11px;
}

.wizard-input {
  width: 100%;
  min-height: 34px;
  padding: 7px 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--bg-panel);
  color: var(--text-primary);
  color-scheme: dark;
  font-size: 12px;
}

.wizard-input:focus {
  outline: none;
  border-color: var(--accent-primary);
}

.wizard-input::placeholder {
  color: var(--text-muted);
}

.wizard-error {
  margin: 0;
  color: var(--accent-danger);
  font-size: 11px;
  line-height: 1.5;
}

.privacy-note {
  margin: 0;
  color: var(--text-muted);
  font-size: 10.5px;
  line-height: 1.6;
}

.wizard-foot {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 11px 22px;
  border-top: 1px solid var(--border-subtle);
}

.wizard-ghost,
.wizard-primary {
  padding: 8px 16px;
  border-radius: 9px;
  font-size: 12px;
  cursor: pointer;
}

.wizard-ghost {
  border: 1px solid var(--border-subtle);
  background: transparent;
  color: var(--text-secondary);
}

.wizard-ghost:hover {
  border-color: var(--border-strong);
  color: var(--text-primary);
}

.wizard-primary {
  border: none;
  background: var(--accent-primary);
  color: var(--on-accent);
  font-weight: 700;
}

.wizard-primary:hover {
  filter: brightness(1.06);
}

@media (max-width: 760px) {
  .provider-grid,
  .wizard-grid {
    grid-template-columns: 1fr;
  }
}

@media (prefers-reduced-motion: reduce) {
  .provider-card {
    transition: none;
  }
}
</style>
