import { describe, expect, it } from "vitest"

import { groupTodos, TODO_STATUS_LABELS, type TodoSummary } from "./model"

function todo(overrides: Partial<TodoSummary> = {}): TodoSummary {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    projectId: null,
    title: "Todo",
    status: "todo",
    dueAt: null,
    createdAt: "2026-11-28T08:00:00Z",
    updatedAt: "2026-11-28T08:00:00Z",
    completedAt: null,
    ...overrides,
  }
}

describe("todo grouping", () => {
  it("groups in To do, In progress, Done order with due date then creation sorting", () => {
    const groups = groupTodos([
      todo({ id: "undated", title: "Undated", createdAt: "2026-11-20T00:00:00Z" }),
      todo({ id: "later", title: "Later due", dueAt: "2026-12-02" }),
      todo({ id: "earlier", title: "Earlier due", dueAt: "2026-12-01" }),
      todo({ id: "same-a", title: "Same due first", dueAt: "2026-12-03" }),
      todo({
        id: "same-b",
        title: "Same due second",
        dueAt: "2026-12-03",
        createdAt: "2026-11-29T00:00:00Z",
      }),
      todo({ id: "progress", status: "in_progress" }),
      todo({ id: "done", status: "done", completedAt: "2026-11-30T10:00:00Z" }),
    ])

    expect(groups.map((group) => group.status)).toEqual(["todo", "in_progress", "done"])
    expect(groups.map((group) => group.label)).toEqual([
      TODO_STATUS_LABELS.todo,
      TODO_STATUS_LABELS.in_progress,
      TODO_STATUS_LABELS.done,
    ])
    expect(groups[0]?.todos.map((entry) => entry.title)).toEqual([
      "Earlier due",
      "Later due",
      "Same due first",
      "Same due second",
      "Undated",
    ])
    expect(groups[1]?.todos.map((entry) => entry.id)).toEqual(["progress"])
    expect(groups[2]?.todos.map((entry) => entry.id)).toEqual(["done"])
  })

  it("keeps an empty group in the fixed order without fabricating rows", () => {
    const groups = groupTodos([])
    expect(groups.map((group) => [group.status, group.todos.length])).toEqual([
      ["todo", 0],
      ["in_progress", 0],
      ["done", 0],
    ])
  })
})
