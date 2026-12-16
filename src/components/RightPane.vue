<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useBoardStore } from "@/stores/useBoardStore";
import type { TodoItem } from "@/types/protocol";
import { deadlineInfo } from "@/lib/time";
import { isValidDeadline } from "@/lib/validation";

const board = useBoardStore();

const title = ref("");
const deadline = ref("");
const urgent = ref(false);
const formError = ref("");

const now = ref(new Date());
let timer: number | undefined;

onMounted(() => {
  timer = window.setInterval(() => {
    now.value = new Date();
  }, 30_000);
});

onUnmounted(() => {
  if (timer !== undefined) window.clearInterval(timer);
});

const openCount = computed(
  () => board.todos.filter((todo) => !todo.completed).length,
);

watch([title, deadline], () => {
  formError.value = "";
});

function deadlineFor(todo: TodoItem) {
  return deadlineInfo(todo.deadline, now.value);
}

function submit(): void {
  const deadlineText = deadline.value.trim();
  if (deadlineText && !isValidDeadline(deadlineText)) {
    formError.value = "DDL 格式：HH:mm 或 YYYY-MM-DD";
    return;
  }
  const id = board.addTodo(
    title.value,
    deadlineText || null,
    urgent.value ? "urgent" : "normal",
  );
  if (!id) {
    formError.value = "请输入待办内容";
    return;
  }
  title.value = "";
  deadline.value = "";
  urgent.value = false;
  formError.value = "";
}
</script>

<template>
  <aside class="desktick-pane right-pane">
    <h3 class="pane-title">
      焦点
      <span class="pane-count">{{ board.pinnedTodos.length }}</span>
    </h3>

    <div class="focus-area">
      <div v-if="board.pinnedTodos.length === 0" class="focus-empty">
        双击待办或按 {{ board.config.hotkeys.togglePin }} 置顶
      </div>
      <article
        v-for="todo in board.pinnedTodos"
        :key="todo.id"
        class="focus-card"
        :class="{ selected: todo.id === board.selectedTodoId }"
        @click="board.selectTodo(todo.id)"
        @dblclick="board.togglePin(todo.id)"
      >
        <button
          class="check"
          type="button"
          :aria-label="`完成：${todo.title}`"
          @click.stop="board.toggleComplete(todo.id)"
        ></button>
        <div class="focus-body">
          <div class="focus-title">{{ todo.title }}</div>
          <div class="focus-meta">
            <span
              v-if="todo.deadline"
              :class="{ overdue: deadlineFor(todo)?.overdue }"
            >{{ deadlineFor(todo)?.label }}</span>
            <span v-if="todo.priority === 'urgent'" class="urgent-chip">紧急</span>
          </div>
        </div>
        <button
          class="icon-btn focus-unpin"
          type="button"
          title="取消置顶"
          aria-label="取消置顶"
          @click.stop="board.togglePin(todo.id)"
        >×</button>
      </article>
    </div>

    <div class="todo-header">
      <h3 class="pane-title">待办 / DDL</h3>
      <span class="pane-count">{{ openCount }}</span>
    </div>
    <p
      v-if="board.todoSyncMessage"
      class="todo-sync-note"
      :class="{ error: board.todoSyncMessage.includes('失败') }"
    >
      {{ board.todoSyncMessage }}
    </p>

    <form class="todo-form" @submit.prevent="submit">
      <input
        v-model="title"
        class="todo-input"
        type="text"
        maxlength="80"
        placeholder="添加待办，回车保存"
        aria-label="待办标题"
      />
      <div class="form-row">
        <input
          v-model="deadline"
          class="deadline-input"
          type="text"
          maxlength="10"
          placeholder="DDL 18:00 / 2026-12-20"
          aria-label="截止时间"
        />
        <button
          type="button"
          class="urgent-toggle"
          :class="{ active: urgent }"
          :aria-pressed="urgent"
          title="标记为紧急"
          @click="urgent = !urgent"
        >紧急</button>
        <button type="submit" class="ghost-btn add-btn">添加</button>
      </div>
      <p v-if="formError" class="form-error">{{ formError }}</p>
    </form>

    <ul class="todo-list">
      <li v-if="board.orderedTodos.length === 0" class="todo-empty">
        还没有待办，先添加一条吧
      </li>
      <li
        v-for="todo in board.orderedTodos"
        :key="todo.id"
        class="todo-item"
        :class="{
          selected: todo.id === board.selectedTodoId,
          completed: todo.completed,
          urgent: todo.priority === 'urgent',
        }"
        @click="board.selectTodo(todo.id)"
        @dblclick="board.togglePin(todo.id)"
      >
        <button
          class="check"
          :class="{ checked: todo.completed }"
          type="button"
          :aria-label="todo.completed ? `恢复：${todo.title}` : `完成：${todo.title}`"
          :aria-pressed="todo.completed"
          @click.stop="board.toggleComplete(todo.id)"
        ><span v-if="todo.completed">✓</span></button>
        <div class="todo-body">
          <div class="todo-title">{{ todo.title }}</div>
          <div class="todo-meta">
            <span
              v-if="todo.deadline"
              class="todo-deadline"
              :class="{ overdue: deadlineFor(todo)?.overdue }"
            >{{ deadlineFor(todo)?.label }}</span>
            <span v-if="todo.priority === 'urgent'" class="urgent-chip">紧急</span>
            <span v-if="todo.pinned" class="pin-chip">置顶</span>
          </div>
        </div>
        <button
          class="icon-btn pin-btn"
          type="button"
          :title="todo.pinned ? '取消置顶' : '置顶'"
          :aria-label="todo.pinned ? '取消置顶' : '置顶'"
          :class="{ pinned: todo.pinned }"
          @click.stop="board.togglePin(todo.id)"
        >{{ todo.pinned ? "▲" : "△" }}</button>
        <button
          class="icon-btn del-btn"
          type="button"
          title="删除"
          aria-label="删除"
          @click.stop="board.removeTodo(todo.id)"
        >×</button>
      </li>
    </ul>

    <div class="right-foot">
      {{ board.config.hotkeys.togglePin }} 置顶 ·
      {{ board.config.hotkeys.selectPrev }}/{{ board.config.hotkeys.selectNext }} 选择
    </div>
  </aside>
</template>

<style scoped>
.focus-area {
  display: flex;
  flex: 0 0 auto;
  flex-direction: column;
  gap: 6px;
  max-height: 118px;
  margin-top: 9px;
  overflow-y: auto;
  padding-right: 2px;
}

.focus-empty {
  padding: 14px 10px;
  border: 1px dashed var(--border-subtle);
  border-radius: 12px;
  text-align: center;
  font-size: 11px;
  line-height: 1.5;
  color: var(--text-muted);
}

.focus-card {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px 10px;
  border: 1px solid var(--border-subtle);
  border-left: 3px solid var(--accent-primary);
  border-radius: 11px;
  background: var(--bg-inset);
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.focus-card:hover {
  background: var(--bg-card-hover);
}

.focus-card.selected {
  background: var(--accent-primary-soft);
  border-color: var(--accent-primary);
  border-left-color: var(--accent-primary);
}

.focus-body {
  flex: 1;
  min-width: 0;
}

.focus-title {
  overflow: hidden;
  font-size: 12.5px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.focus-meta {
  display: flex;
  gap: 6px;
  margin-top: 2px;
  font-size: 10px;
  color: var(--text-muted);
}

.focus-unpin {
  flex: none;
  width: 22px;
  height: 22px;
  opacity: 0.6;
}

.todo-header {
  display: flex;
  align-items: center;
  margin-top: 10px;
}

.todo-header .pane-count {
  margin-left: auto;
}

.todo-sync-note {
  margin: 0 0 8px;
  color: var(--text-muted);
  font-size: 10px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.todo-sync-note.error {
  color: var(--accent-danger);
}

.todo-form {
  margin-top: 8px;
}

.todo-input,
.deadline-input {
  width: 100%;
  border: 1px solid var(--border-subtle);
  border-radius: 9px;
  background: var(--bg-inset);
  color: var(--text-primary);
  font-size: 12px;
  transition: border-color var(--transition-fast), background var(--transition-fast);
}

.todo-input {
  padding: 7px 10px;
}

.deadline-input {
  flex: 1;
  min-width: 0;
  padding: 5px 8px;
  font-size: 11px;
}

.todo-input::placeholder,
.deadline-input::placeholder {
  color: var(--text-muted);
}

.todo-input:focus,
.deadline-input:focus {
  outline: none;
  border-color: var(--accent-primary);
  background: var(--bg-panel);
}

.form-row {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
}

.urgent-toggle {
  flex: none;
  padding: 5px 8px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 10.5px;
  line-height: 1;
  transition: all var(--transition-fast);
}

.urgent-toggle.active {
  border-color: var(--accent-danger);
  background: rgba(239, 68, 68, 0.14);
  color: var(--accent-danger);
}

.add-btn {
  flex: none;
  padding: 5px 10px;
  font-size: 11px;
}

.form-error {
  margin: 5px 0 0;
  font-size: 10.5px;
  color: var(--accent-danger);
}

.todo-list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-height: 0;
  margin: 8px 0 0;
  padding: 0 2px 0 0;
  overflow-y: auto;
  list-style: none;
}

.todo-empty {
  padding: 14px 8px;
  text-align: center;
  font-size: 11px;
  color: var(--text-muted);
}

.todo-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 6px 6px 8px;
  border: 1px solid transparent;
  border-radius: 10px;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.todo-item:hover {
  background: var(--bg-card-hover);
}

.todo-item.selected {
  border-color: var(--border-strong);
  background: var(--bg-card-hover);
}

.todo-item.completed .todo-title {
  color: var(--text-muted);
  text-decoration: line-through;
}

.check {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  padding: 0;
  border: 1.5px solid var(--border-strong);
  border-radius: 50%;
  background: transparent;
  color: var(--on-accent);
  font-size: 10px;
  line-height: 1;
  transition: all var(--transition-fast);
}

.check:hover {
  border-color: var(--accent-primary);
}

.check.checked {
  border-color: var(--accent-primary);
  background: var(--accent-primary);
}

.todo-body {
  flex: 1;
  min-width: 0;
}

.todo-title {
  overflow: hidden;
  font-size: 12.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.todo-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 1px;
  font-size: 10px;
  color: var(--text-muted);
}

.todo-deadline.overdue,
.focus-meta .overdue {
  color: var(--accent-danger);
}

.urgent-chip,
.pin-chip {
  padding: 0 5px;
  border-radius: var(--radius-chip);
  font-size: 9px;
  line-height: 1.5;
}

.urgent-chip {
  background: rgba(239, 68, 68, 0.14);
  color: var(--accent-danger);
}

.pin-chip {
  background: var(--accent-primary-soft);
  color: var(--accent-primary);
}

.pin-btn,
.del-btn {
  flex: none;
  width: 22px;
  height: 22px;
  font-size: 11px;
  opacity: 0.65;
}

.pin-btn.pinned {
  color: var(--accent-primary);
  opacity: 1;
}

.todo-item:hover .pin-btn,
.todo-item:hover .del-btn,
.focus-card:hover .focus-unpin {
  opacity: 1;
}

.del-btn:hover {
  color: var(--accent-danger);
}

.right-foot {
  flex: none;
  margin-top: 6px;
  font-size: 9.5px;
  letter-spacing: 0.02em;
  color: var(--text-muted);
  text-align: right;
}
</style>
