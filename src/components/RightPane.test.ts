import { beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { createPinia, setActivePinia } from "pinia";
import RightPane from "./RightPane.vue";
import { useBoardStore } from "@/stores/useBoardStore";

describe("RightPane", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("adds a todo from the form", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const wrapper = mount(RightPane, { global: { plugins: [pinia] } });

    await wrapper.find("input.todo-input").setValue("买牛奶");
    await wrapper.find("form.todo-form").trigger("submit");
    await nextTick();

    expect(board.todos).toHaveLength(1);
    expect(board.todos[0].title).toBe("买牛奶");
    expect(board.todos[0].deadline).toBeNull();
    expect(wrapper.find(".todo-item").text()).toContain("买牛奶");

    await wrapper.find(".todo-item .pin-btn").trigger("click");
    await nextTick();
    expect(board.todos[0].pinned).toBe(true);
    expect(wrapper.findAll(".focus-card")).toHaveLength(1);

    wrapper.unmount();
  });

  it("rejects a malformed deadline", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const board = useBoardStore();
    const wrapper = mount(RightPane, { global: { plugins: [pinia] } });

    await wrapper.find("input.todo-input").setValue("任务");
    await wrapper.find("input.deadline-input").setValue("25:99");
    await wrapper.find("form.todo-form").trigger("submit");
    await nextTick();

    expect(board.todos).toHaveLength(0);
    expect(wrapper.find(".form-error").text()).toContain("DDL 格式");
    wrapper.unmount();
  });
});
