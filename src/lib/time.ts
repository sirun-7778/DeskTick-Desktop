import type {
  AgentRunStatus,
  PetMood,
  SceneMode,
  ScheduleItem,
} from "@/types/protocol";

const WEEKDAYS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

export function pad2(value: number): string {
  return value < 10 ? `0${value}` : String(value);
}

export function formatHHMM(date: Date): string {
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

export function formatHHMMSS(date: Date): string {
  return `${formatHHMM(date)}:${pad2(date.getSeconds())}`;
}

export function formatDateLabel(date: Date): string {
  return `${date.getMonth() + 1}月${date.getDate()}日 ${WEEKDAYS[date.getDay()]}`;
}

export function startOfLocalDay(date: Date): Date {
  const copy = new Date(date);
  copy.setHours(0, 0, 0, 0);
  return copy;
}

export function parseIso(value: string): Date | null {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

export function formatTimer(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  return `${pad2(Math.floor(safe / 60))}:${pad2(safe % 60)}`;
}

/** 判断某个小时是否处于夜间休眠区间，支持跨午夜（如 23 → 7）。 */
export function isSleepWindow(
  hour: number,
  startHour: number,
  endHour: number,
): boolean {
  if (startHour === endHour) return false;
  if (startHour < endHour) return hour >= startHour && hour < endHour;
  return hour >= startHour || hour < endHour;
}

export function localDateKey(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

export function computeScheduleStatus(
  start: Date,
  end: Date,
  now: Date,
): ScheduleItem["status"] {
  if (now.getTime() < start.getTime()) return "upcoming";
  if (now.getTime() < end.getTime()) return "ongoing";
  return "done";
}

/** 根据当前时间重算状态，避免使用过期的缓存状态。 */
export function withLiveStatus(item: ScheduleItem, now: Date = new Date()): ScheduleItem {
  const start = parseIso(item.startTime);
  const end = parseIso(item.endTime);
  if (!start || !end) return item;
  const status = computeScheduleStatus(start, end, now);
  return status === item.status ? item : { ...item, status };
}

export function withLiveStatuses(items: ScheduleItem[], now: Date = new Date()): ScheduleItem[] {
  return items.map((item) => withLiveStatus(item, now));
}

export interface NextScheduleInfo {
  item: ScheduleItem;
  ongoing: boolean;
}

/** 找到正在进行的或最近一场即将开始的日程。 */
export function nextScheduleItem(
  items: ScheduleItem[],
  now: Date = new Date(),
): NextScheduleInfo | null {
  const live = withLiveStatuses(items, now).sort(
    (a, b) => new Date(a.startTime).getTime() - new Date(b.startTime).getTime(),
  );
  const ongoing = live.find((item) => item.status === "ongoing");
  if (ongoing) return { item: ongoing, ongoing: true };
  const upcoming = live.find((item) => item.status === "upcoming");
  return upcoming ? { item: upcoming, ongoing: false } : null;
}

export function formatCountdown(target: Date, now: Date): string {
  const diff = target.getTime() - now.getTime();
  if (diff <= 60_000) return "即将开始";
  const minutes = Math.floor(diff / 60_000);
  if (minutes < 60) return `${minutes} 分钟后`;
  const hours = Math.floor(minutes / 60);
  const restMinutes = minutes % 60;
  if (hours < 24) {
    return restMinutes > 0 ? `${hours} 小时 ${restMinutes} 分钟后` : `${hours} 小时后`;
  }
  const days = Math.floor(hours / 24);
  const restHours = hours % 24;
  return restHours > 0 ? `${days} 天 ${restHours} 小时后` : `${days} 天后`;
}

/** 目标日期（YYYY-MM-DD）距今天的天数，按本地日历日计算。 */
export function daysUntilDate(dateKey: string, now: Date = new Date()): number {
  const [y, m, d] = dateKey.split("-").map(Number);
  const target = Date.UTC(y, m - 1, d);
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  return Math.round((target - today) / 86_400_000);
}

export function formatTimeRange(item: Pick<ScheduleItem, "startTime" | "endTime" | "isAllDay">): string {
  if (item.isAllDay) return "全天";
  const start = parseIso(item.startTime);
  const end = parseIso(item.endTime);
  if (!start || !end) return "";
  return `${formatHHMM(start)} – ${formatHHMM(end)}`;
}

export interface DeadlineInfo {
  overdue: boolean;
  label: string;
}

/** 解析 "HH:mm" 或 "YYYY-MM-DD" 形式的 DDL，并判断是否已过期。 */
export function deadlineInfo(deadline: string | null | undefined, now: Date = new Date()): DeadlineInfo | null {
  if (!deadline) return null;
  if (deadline.includes("T")) {
    const date = parseIso(deadline);
    if (!date) return null;
    return { overdue: now.getTime() > date.getTime(), label: formatHHMM(date) };
  }
  const timeMatch = /^(\d{2}):(\d{2})$/.exec(deadline);
  if (timeMatch) {
    const target = new Date(now);
    target.setHours(Number(timeMatch[1]), Number(timeMatch[2]), 0, 0);
    return { overdue: now.getTime() > target.getTime(), label: deadline };
  }
  if (/^\d{4}-\d{2}-\d{2}$/.test(deadline)) {
    const [y, m, d] = deadline.split("-").map(Number);
    const endOfDay = new Date(y, m - 1, d, 23, 59, 59, 999);
    return { overdue: now.getTime() > endOfDay.getTime(), label: deadline.slice(5) };
  }
  return { overdue: false, label: deadline };
}

export function modeLabel(mode: SceneMode): string {
  switch (mode) {
    case "work":
      return "上班模式";
    case "study":
      return "学生模式";
    case "agent":
      return "Agent 模式";
  }
}

export function agentStatusLabel(status: AgentRunStatus): string {
  switch (status) {
    case "idle":
      return "空闲";
    case "working":
      return "执行中";
    case "waiting_approval":
      return "等待确认";
    case "done":
      return "已完成";
    case "error":
      return "出错";
  }
}

export function petMoodLabel(mood: PetMood): string {
  switch (mood) {
    case "sleep":
      return "打盹中";
    case "typing":
      return "敲键盘中";
    case "alert":
      return "等你确认";
    case "happy":
      return "开心";
  }
}

export function scheduleStatusLabel(status: ScheduleItem["status"]): string {
  switch (status) {
    case "upcoming":
      return "未开始";
    case "ongoing":
      return "进行中";
    case "done":
      return "已结束";
  }
}

/** 根据 WMO 天气代码返回展示字符。 */
export function weatherGlyph(code: number): string {
  if (code === 0) return "☀";
  if (code <= 2) return "⛅";
  if (code === 3) return "☁";
  if (code === 45 || code === 48) return "🌫";
  if (code >= 51 && code <= 67) return "🌦";
  if (code >= 71 && code <= 77) return "❄";
  if (code >= 80 && code <= 82) return "🌧";
  if (code >= 85 && code <= 86) return "🌨";
  if (code >= 95) return "⛈";
  return "🌡";
}
