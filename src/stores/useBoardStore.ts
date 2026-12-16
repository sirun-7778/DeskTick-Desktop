import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type {
  AppConfig,
  CalendarSyncResult,
  Snapshot,
  TodoItem,
  TodoSyncResult,
  WeatherSnapshot,
} from "@/types/protocol";
import { defaultConfig, emptySyncResult } from "@/lib/defaults";
import * as api from "@/lib/api";
import { isValidDeadline } from "@/lib/validation";

const TODOS_KEY = "desktick.todos.v1";

function isTodoItem(value: unknown): value is TodoItem {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.id === "string" &&
    typeof candidate.title === "string" &&
    (candidate.priority === "normal" || candidate.priority === "urgent") &&
    typeof candidate.pinned === "boolean" &&
    typeof candidate.completed === "boolean"
  );
}

function loadTodos(): TodoItem[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(TODOS_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(isTodoItem).map((todo) => ({
      ...todo,
      deadline: typeof todo.deadline === "string" ? todo.deadline : null,
    }));
  } catch {
    return [];
  }
}

function persistTodos(todos: TodoItem[]): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(TODOS_KEY, JSON.stringify(todos));
  } catch {
    /* 存储不可用时保持内存状态 */
  }
}

function newId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `todo-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export const useBoardStore = defineStore("board", () => {
  const config = ref<AppConfig>(defaultConfig());
  const schedule = ref<CalendarSyncResult>(emptySyncResult());
  const weather = ref<WeatherSnapshot | null>(null);
  const todos = ref<TodoItem[]>(loadTodos());
  const configWarnings = ref<string[]>([]);
  const loadError = ref<string | null>(null);
  const initialized = ref(false);
  const syncingCalendars = ref(false);
  const syncingWeather = ref(false);
  const syncingTodos = ref(false);
  const todoSyncMessage = ref("");

  /** 未完成置顶在前，其次普通未完成，最后已完成；同级紧急优先。 */
  const orderedTodos = computed<TodoItem[]>(() => {
    return [...todos.value].sort((a, b) => {
      const rank = (todo: TodoItem) =>
        todo.completed ? 2 : todo.pinned ? 0 : 1;
      const byRank = rank(a) - rank(b);
      if (byRank !== 0) return byRank;
      return (a.priority === "urgent" ? 0 : 1) - (b.priority === "urgent" ? 0 : 1);
    });
  });

  const pinnedTodos = computed<TodoItem[]>(() =>
    orderedTodos.value.filter((todo) => todo.pinned && !todo.completed),
  );

  const selectedTodoId = ref<string | null>(orderedTodos.value[0]?.id ?? null);
  const selectedTodo = computed<TodoItem | null>(
    () => orderedTodos.value.find((todo) => todo.id === selectedTodoId.value) ?? null,
  );

  watch(
    todos,
    (value) => {
      persistTodos(value);
    },
    { deep: true },
  );

  watch(orderedTodos, (list) => {
    if (selectedTodoId.value && list.some((todo) => todo.id === selectedTodoId.value)) {
      return;
    }
    selectedTodoId.value = list[0]?.id ?? null;
  });

  async function init(): Promise<Snapshot | null> {
    try {
      const [cfg, snapshot] = await Promise.all([
        api.getConfig(),
        api.getSnapshot(),
      ]);
      config.value = cfg;
      schedule.value = snapshot.schedule;
      weather.value = snapshot.weather;
      loadError.value = null;
      initialized.value = true;
      return snapshot;
    } catch (error) {
      loadError.value = error instanceof Error ? error.message : String(error);
      initialized.value = true;
      return null;
    }
  }

  function setConfig(next: AppConfig): void {
    config.value = next;
  }

  async function saveConfig(next: AppConfig): Promise<string[]> {
    const result = await api.saveConfig(next);
    config.value = result.config;
    configWarnings.value = result.warnings;
    return result.warnings;
  }

  async function setMode(mode: AppConfig["mode"]): Promise<void> {
    await saveConfig({ ...config.value, mode });
  }

  function setScheduleResult(result: CalendarSyncResult): void {
    schedule.value = result;
  }

  function setWeather(snapshot: WeatherSnapshot | null): void {
    weather.value = snapshot;
  }

  function feedIdFromImported(todoId: string): string | null {
    if (!todoId.startsWith("import:")) return null;
    const rest = todoId.slice("import:".length);
    const separator = rest.lastIndexOf(":");
    return separator > 0 ? rest.slice(0, separator) : null;
  }

  /**
   * Mirror successful todo feeds into the local todo list.
   * Manually created todos are never touched. Imported todos keep the local
   * pinned/completed state on re-sync; failed feeds keep their previous items.
   */
  function applyTodoSyncResult(result: TodoSyncResult): void {
    const feedById = new Map(result.feeds.map((feed) => [feed.sourceId, feed]));
    const activeFeedIds = new Set(
      config.value.todoFeeds.filter((feed) => feed.enabled).map((feed) => feed.id),
    );
    const previous = todos.value;
    const previousById = new Map(previous.map((todo) => [todo.id, todo]));
    const kept: TodoItem[] = [];
    for (const todo of previous) {
      const feedId = feedIdFromImported(todo.id);
      if (!feedId) {
        kept.push(todo);
      } else if (!activeFeedIds.has(feedId)) {
        // Feed was removed or disabled: also remove its imported todos.
      } else {
        const feedResult = feedById.get(feedId);
        if (!feedResult || feedResult.error) {
          kept.push(todo);
        }
        // Successful feeds are re-added below from the fresh result.
      }
    }
    const imported: TodoItem[] = [];
    for (const feed of result.feeds) {
      if (feed.error) continue;
      for (const item of feed.items) {
        const old = previousById.get(item.id);
        imported.push({
          id: item.id,
          title: item.title,
          deadline: item.deadline ?? null,
          priority: item.priority,
          pinned: old?.pinned ?? false,
          completed: Boolean(old?.completed) || item.completed,
        });
      }
    }
    todos.value = [...imported, ...kept];

    const errors = result.feeds.filter((feed) => feed.error);
    if (errors.length > 0) {
      todoSyncMessage.value = `待办同步失败：${errors
        .map((feed) => `${feed.sourceName}（${feed.error}）`)
        .join("；")}`;
    } else if (result.feeds.length > 0) {
      const count = result.feeds.reduce((sum, feed) => sum + feed.items.length, 0);
      todoSyncMessage.value = `待办已自动同步：${count} 条`;
    }
  }

  async function syncTodoFeeds(): Promise<TodoSyncResult | null> {
    if (!config.value.todoFeeds.some((feed) => feed.enabled)) return null;
    syncingTodos.value = true;
    try {
      const result = await api.syncTodoFeeds();
      applyTodoSyncResult(result);
      return result;
    } catch (error) {
      todoSyncMessage.value = `待办同步失败：${
        error instanceof Error ? error.message : String(error)
      }`;
      return null;
    } finally {
      syncingTodos.value = false;
    }
  }

  async function syncCalendars(): Promise<CalendarSyncResult> {
    syncingCalendars.value = true;
    try {
      const result = await api.syncCalendars();
      schedule.value = result;
      return result;
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      const failed: CalendarSyncResult = {
        ...schedule.value,
        errors: [
          ...schedule.value.errors,
          { sourceId: "manual-sync", sourceName: "日历同步", message },
        ],
        fromCache: true,
      };
      schedule.value = failed;
      return failed;
    } finally {
      syncingCalendars.value = false;
    }
  }

  async function syncWeather(): Promise<WeatherSnapshot | null> {
    syncingWeather.value = true;
    try {
      const snapshot = await api.syncWeather();
      weather.value = snapshot;
      return snapshot;
    } catch {
      return weather.value;
    } finally {
      syncingWeather.value = false;
    }
  }

  function selectTodo(id: string): void {
    if (todos.value.some((todo) => todo.id === id)) {
      selectedTodoId.value = id;
    }
  }

  function selectNext(): void {
    const list = orderedTodos.value;
    if (list.length === 0) {
      selectedTodoId.value = null;
      return;
    }
    const index = list.findIndex((todo) => todo.id === selectedTodoId.value);
    selectedTodoId.value = list[(index + 1) % list.length].id;
  }

  function selectPrev(): void {
    const list = orderedTodos.value;
    if (list.length === 0) {
      selectedTodoId.value = null;
      return;
    }
    const index = list.findIndex((todo) => todo.id === selectedTodoId.value);
    const nextIndex = index < 0 ? list.length - 1 : (index - 1 + list.length) % list.length;
    selectedTodoId.value = list[nextIndex].id;
  }

  function addTodo(
    title: string,
    deadline: string | null,
    priority: TodoItem["priority"],
  ): string | null {
    const trimmed = title.trim();
    if (!trimmed) return null;
    const deadlineText = deadline?.trim() || null;
    if (deadlineText && !isValidDeadline(deadlineText)) return null;

    const todo: TodoItem = {
      id: newId(),
      title: trimmed,
      deadline: deadlineText,
      priority,
      pinned: false,
      completed: false,
    };
    todos.value.unshift(todo);
    selectedTodoId.value = todo.id;
    return todo.id;
  }

  function toggleComplete(id: string): void {
    const todo = todos.value.find((item) => item.id === id);
    if (todo) todo.completed = !todo.completed;
  }

  function removeTodo(id: string): void {
    const list = orderedTodos.value;
    const index = list.findIndex((todo) => todo.id === id);
    const wasSelected = selectedTodoId.value === id;
    todos.value = todos.value.filter((todo) => todo.id !== id);
    if (wasSelected) {
      const nextList = orderedTodos.value;
      selectedTodoId.value =
        nextList[Math.min(Math.max(index, 0), Math.max(nextList.length - 1, 0))]?.id ?? null;
    }
  }

  function togglePin(id: string): void {
    const todo = todos.value.find((item) => item.id === id);
    if (todo) todo.pinned = !todo.pinned;
  }

  function toggleSelectedPin(): void {
    if (selectedTodo.value) togglePin(selectedTodo.value.id);
  }

  return {
    config,
    schedule,
    weather,
    todos,
    orderedTodos,
    pinnedTodos,
    selectedTodoId,
    selectedTodo,
    configWarnings,
    loadError,
    initialized,
    syncingCalendars,
    syncingWeather,
    syncingTodos,
    todoSyncMessage,
    init,
    setConfig,
    saveConfig,
    setMode,
    setScheduleResult,
    setWeather,
    syncCalendars,
    syncWeather,
    syncTodoFeeds,
    applyTodoSyncResult,
    selectTodo,
    selectNext,
    selectPrev,
    addTodo,
    toggleComplete,
    removeTodo,
    togglePin,
    toggleSelectedPin,
  };
});
