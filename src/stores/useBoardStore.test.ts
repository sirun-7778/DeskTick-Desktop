import { beforeEach, describe, expect, it } from "vitest";
import { nextTick } from "vue";
import { createPinia, setActivePinia } from "pinia";
import { useBoardStore } from "./useBoardStore";

describe("useBoardStore", () => {
  beforeEach(() => {
    localStorage.clear();
    setActivePinia(createPinia());
  });

  it("loads mock config and snapshot outside Tauri", async () => {
    const board = useBoardStore();
    const snapshot = await board.init();
    expect(snapshot).not.toBeNull();
    expect(board.config.mode).toBe("work");
    expect(board.schedule.items.length).toBeGreaterThan(0);
    expect(board.weather?.description).toBeTruthy();
  });

  it("adds, orders and persists todos", async () => {
    const board = useBoardStore();
    expect(board.todos).toHaveLength(0);
    expect(board.addTodo("   ", null, "normal")).toBeNull();
    expect(board.addTodo("bad deadline", "25:99", "normal")).toBeNull();

    board.addTodo("普通任务", null, "normal");
    board.addTodo("紧急任务", null, "urgent");
    const ddlId = board.addTodo("DDL 任务", "18:00", "normal");
    expect(ddlId).toBeTruthy();
    expect(board.todos).toHaveLength(3);
    // 紧急在前；同级保持插入顺序（新的在前）
    expect(board.orderedTodos.map((todo) => todo.title)).toEqual([
      "紧急任务",
      "DDL 任务",
      "普通任务",
    ]);
    expect(board.selectedTodoId).toBe(ddlId);

    await nextTick();
    const stored = JSON.parse(localStorage.getItem("desktick.todos.v1") ?? "[]") as unknown[];
    expect(stored).toHaveLength(3);
  });

  it("selects, wraps, pins and completes", () => {
    const board = useBoardStore();
    const first = board.addTodo("A", null, "normal");
    const second = board.addTodo("B", null, "normal");
    const third = board.addTodo("C", null, "normal");
    if (!first || !second || !third) throw new Error("addTodo failed");
    expect(board.selectedTodoId).toBe(third);
    // orderedTodos = [third, second, first]（新加入的排在同级前面）
    board.selectNext();
    expect(board.selectedTodoId).toBe(second);
    board.selectPrev();
    expect(board.selectedTodoId).toBe(third);

    board.togglePin(second);
    expect(board.pinnedTodos.map((todo) => todo.id)).toEqual([second]);

    board.toggleComplete(first);
    expect(board.todos.find((todo) => todo.id === first)?.completed).toBe(true);
    expect(board.orderedTodos[board.orderedTodos.length - 1]?.id).toBe(first);

    board.selectedTodoId = third;
    board.toggleSelectedPin();
    expect(board.pinnedTodos.map((todo) => todo.id).sort()).toEqual(
      [second, third].sort(),
    );
  });

  it("repairs selection when the selected todo is removed", () => {
    const board = useBoardStore();
    const first = board.addTodo("A", null, "normal");
    const second = board.addTodo("B", null, "normal");
    if (!first || !second) throw new Error("addTodo failed");
    expect(board.selectedTodoId).toBe(second);
    board.removeTodo(second);
    expect(board.selectedTodoId).toBe(first);
    board.removeTodo(first);
    expect(board.selectedTodoId).toBeNull();
  });

  it("mirrors automatic todo feeds while keeping manual todos", async () => {
    const board = useBoardStore();
    board.setConfig({
      ...board.config,
      todoFeeds: [
        {
          id: "feed-1",
          name: "滴答清单待办",
          url: "https://dida365.com/pub/calendar/feeds/example",
          enabled: true,
          syncIntervalMinutes: 10,
        },
      ],
    });
    const manualId = board.addTodo("手动待办", null, "normal");
    const importedId = "import:feed-1:abc";
    const synced = (title: string, completed = false) => ({
      updatedAt: new Date().toISOString(),
      feeds: [
        {
          sourceId: "feed-1",
          sourceName: "滴答清单待办",
          error: null,
          items: [
            {
              id: importedId,
              title,
              deadline: "18:00",
              priority: "urgent" as const,
              completed,
            },
          ],
        },
      ],
    });

    board.applyTodoSyncResult(synced("自动待办"));
    expect(board.todos.map((todo) => todo.title).sort()).toEqual(["手动待办", "自动待办"]);
    board.togglePin(importedId);
    board.applyTodoSyncResult(synced("自动待办（已更新）", true));
    expect(board.todos.find((todo) => todo.id === importedId)).toMatchObject({
      title: "自动待办（已更新）",
      pinned: true,
      completed: true,
    });
    expect(board.todos.some((todo) => todo.id === manualId)).toBe(true);

    // A failed feed keeps the last successful items.
    board.applyTodoSyncResult({
      updatedAt: new Date().toISOString(),
      feeds: [
        {
          sourceId: "feed-1",
          sourceName: "滴答清单待办",
          error: "网络请求失败",
          items: [],
        },
      ],
    });
    expect(board.todos.some((todo) => todo.id === importedId)).toBe(true);

    // A successful empty feed removes only that feed's old imported items.
    board.applyTodoSyncResult({
      updatedAt: new Date().toISOString(),
      feeds: [
        {
          sourceId: "feed-1",
          sourceName: "滴答清单待办",
          error: null,
          items: [],
        },
      ],
    });
    expect(board.todos.some((todo) => todo.id === importedId)).toBe(false);
    expect(board.todos.some((todo) => todo.id === manualId)).toBe(true);
  });
});
