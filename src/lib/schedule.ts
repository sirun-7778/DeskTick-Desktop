import type {
  Mode,
  ScheduleCard,
  ScheduleItem,
  SourceKey,
  TodayCard,
} from "@/types/protocol";

export const SOURCE_META: Record<
  SourceKey,
  { label: string; color: string; bg: string; text: string }
> = {
  wecom: { label: "企微", color: "#3B82F6", bg: "rgba(59,130,246,0.16)", text: "#60A5FA" },
  feishu: { label: "飞书", color: "#10B981", bg: "rgba(16,185,129,0.16)", text: "#34D399" },
  dingtalk: { label: "钉钉", color: "#F59E0B", bg: "rgba(245,158,11,0.16)", text: "#FBBF24" },
  dida: { label: "滴答清单", color: "#22C7B8", bg: "rgba(34,199,184,0.16)", text: "#5EEAD4" },
  personal: { label: "个人/课表", color: "#A855F7", bg: "rgba(168,85,247,0.16)", text: "#C084FC" },
};

export const FILTER_OPTIONS: Array<{ key: SourceKey | "all"; label: string; dot?: string }> = [
  { key: "all", label: "全部" },
  { key: "wecom", label: "企微", dot: SOURCE_META.wecom.color },
  { key: "feishu", label: "飞书", dot: SOURCE_META.feishu.color },
  { key: "dingtalk", label: "钉钉", dot: SOURCE_META.dingtalk.color },
  { key: "dida", label: "滴答清单", dot: SOURCE_META.dida.color },
  { key: "personal", label: "个人/课表", dot: SOURCE_META.personal.color },
];

/** 「个人/课表」只属于学生模式；工作模式不显示该筛选按钮。 */
export function filterOptionsForMode(mode: Mode) {
  return FILTER_OPTIONS.filter((option) => option.key !== "personal" || mode === "student");
}

const SOURCE_KEYS: SourceKey[] = ["wecom", "feishu", "dingtalk", "dida", "personal"];
const WEEKDAYS = ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"];

export function isSourceKey(value: unknown): value is SourceKey {
  return typeof value === "string" && (SOURCE_KEYS as string[]).includes(value);
}

/** 旧配置没有 sourceKey 时，根据来源名称推断一个筛选色标。 */
export function sourceKeyFromName(name: string): SourceKey {
  const text = name.toLowerCase();
  if (text.includes("企业微信") || text.includes("企微") || text.includes("wecom") || text.includes("weixin")) {
    return "wecom";
  }
  if (text.includes("飞书") || text.includes("feishu") || text.includes("lark")) return "feishu";
  if (text.includes("钉钉") || text.includes("dingtalk")) return "dingtalk";
  if (text.includes("滴答") || text.includes("dida") || text.includes("ticktick")) return "dida";
  return "personal";
}

export function normalizeSourceKey(value: unknown, sourceName = ""): SourceKey {
  return isSourceKey(value) ? value : sourceKeyFromName(sourceName);
}

export function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

export function formatHHMM(date: Date): string {
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

export function formatClockDate(date: Date): string {
  return `${date.getMonth() + 1}月${date.getDate()}日 ${WEEKDAYS[date.getDay()]}`;
}

export function sameLocalDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

function daySerial(date: Date): number {
  return Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000;
}

/** 今天 / 明天 / 本周周X / 下周X / 月-日 周X。 */
export function dateGroupLabel(date: Date, now: Date): string {
  const serial = daySerial(date);
  const today = daySerial(now);
  const diff = serial - today;
  if (diff === 0) return "今天";
  if (diff === 1) return "明天";
  const weekday = WEEKDAYS[date.getDay()];
  const shortWeekday = weekday.slice(2);
  const mondayOffset = (date.getDay() + 6) % 7;
  const todayMondayOffset = (now.getDay() + 6) % 7;
  const weekDiff = Math.round(
    (serial - mondayOffset - (today - todayMondayOffset)) / 7,
  );
  if (weekDiff === 0) return `周${shortWeekday}`;
  if (weekDiff === 1) return `下周${shortWeekday}`;
  return `${date.getMonth() + 1}月${date.getDate()}日 周${shortWeekday}`;
}

export interface ScheduleEntry {
  item: ScheduleItem;
  startAt: Date;
  endAt: Date;
  source: SourceKey;
  group: string;
  card: ScheduleCard;
}

export function buildScheduleEntries(items: ScheduleItem[], now: Date): ScheduleEntry[] {
  return items
    .flatMap((item) => {
      const startAt = new Date(item.startTime);
      const endAt = new Date(item.endTime);
      if (Number.isNaN(startAt.getTime()) || Number.isNaN(endAt.getTime())) return [];
      const source = normalizeSourceKey(item.sourceKey, item.sourceName);
      const group = dateGroupLabel(startAt, now);
      const start = item.isAllDay ? "全天" : formatHHMM(startAt);
      const end = item.isAllDay ? "" : formatHHMM(endAt);
      const location = item.locationOrLink?.trim() || "无地点";
      const card: ScheduleCard = {
        id: item.id,
        group,
        start,
        end,
        title: item.title,
        location,
        source,
        tag: item.sourceName,
        isAllDay: item.isAllDay,
      };
      return [{ item, startAt, endAt, source, group, card }];
    })
    .sort((a, b) => a.startAt.getTime() - b.startAt.getTime() || a.item.title.localeCompare(b.item.title));
}

export function filterScheduleEntries(
  entries: ScheduleEntry[],
  sourceFilter: SourceKey | "all",
): ScheduleEntry[] {
  if (sourceFilter === "all") return entries;
  return entries.filter((entry) => entry.source === sourceFilter);
}

export function groupScheduleEntries(
  entries: ScheduleEntry[],
): Array<[string, ScheduleEntry[]]> {
  const groups = new Map<string, ScheduleEntry[]>();
  for (const entry of entries) {
    const list = groups.get(entry.group);
    if (list) list.push(entry);
    else groups.set(entry.group, [entry]);
  }
  return [...groups.entries()];
}

export interface TodayComputed {
  list: TodayCard[];
  remainingCount: number;
  nextBadgeText: string;
  isAllDone: boolean;
}

function countdownText(diffMin: number, suffix: string): string {
  if (diffMin >= 60) {
    return `${Math.floor(diffMin / 60)}h ${diffMin % 60}m${suffix}`;
  }
  return `${diffMin}m${suffix}`;
}

/** 右栏执行视角：今日全部条目 + 实时状态/进度/倒计时/顶部徽章。 */
export function buildToday(entries: ScheduleEntry[], now: Date): TodayComputed {
  const nowMs = now.getTime();
  const today = entries
    .filter((entry) => sameLocalDay(entry.startAt, now))
    .sort((a, b) => a.startAt.getTime() - b.startAt.getTime());
  let remainingCount = 0;
  let nextDiffMin: number | null = null;
  let activeCount = 0;

  const list: TodayCard[] = today.map((entry) => {
    const startMs = entry.startAt.getTime();
    const endMs = entry.endAt.getTime();
    let status: TodayCard["status"] = "upcoming";
    let progress = 0;
    let remainMin = 0;
    let diffText = "";

    if (nowMs >= endMs) {
      status = "done";
    } else if (nowMs >= startMs) {
      status = "active";
      activeCount++;
      remainingCount++;
      progress = Math.min(100, Math.max(0, Math.round(((nowMs - startMs) / Math.max(1, endMs - startMs)) * 100)));
      remainMin = Math.max(0, Math.ceil((endMs - nowMs) / 60_000));
    } else {
      status = "upcoming";
      remainingCount++;
      const diff = Math.max(0, Math.ceil((startMs - nowMs) / 60_000));
      if (nextDiffMin === null || diff < nextDiffMin) nextDiffMin = diff;
      diffText = countdownText(diff, " 后");
    }

    return { ...entry.card, status, progress, remainMin, diffText };
  });

  const nextBadgeText =
    nextDiffMin !== null
      ? `距下场 ${countdownText(nextDiffMin, "")}`
      : activeCount > 0
        ? "正在进行"
        : "今日已收尾";

  return {
    list,
    remainingCount,
    nextBadgeText,
    isAllDone: remainingCount === 0,
  };
}
