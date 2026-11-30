import { beforeEach, describe, expect, it, vi } from "vitest"

import { createTodoStore } from "./store"

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }))
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }))

describe("todo persistence transport", () => {
  beforeEach(() => {
    invokeMock.mockReset()
    delete window.__TAURI_INTERNALS__
    window.localStorage.clear()
  })

  it("uses only the typed Tauri commands when the native bridge exists", async () => {
    window.__TAURI_INTERNALS__ = {}
    invokeMock.mockResolvedValue([])
    const store = createTodoStore()

    expect(store.kind).toBe("native")
    await store.list(null)
    await store.get("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")
    await store.create("11111111-1111-4111-8111-111111111111", "Title", "Notes", "2026-12-01")
    await store.update("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", "Title", "Notes", null)
    await store.setStatus("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", "done")
    await store.linkDoc(
      "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      "11111111-1111-4111-8111-111111111111",
      "guide.md",
    )
    await store.unlinkDoc("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", "link-id")

    expect(invokeMock.mock.calls).toEqual([
      ["todos_list", { projectId: null }],
      ["todo_get", { todoId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa" }],
      [
        "todo_create",
        {
          projectId: "11111111-1111-4111-8111-111111111111",
          title: "Title",
          description: "Notes",
          dueAt: "2026-12-01",
        },
      ],
      [
        "todo_update",
        {
          todoId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          title: "Title",
          description: "Notes",
          dueAt: null,
        },
      ],
      ["todo_set_status", { todoId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", status: "done" }],
      [
        "todo_link_doc",
        {
          todoId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          projectId: "11111111-1111-4111-8111-111111111111",
          relativePath: "guide.md",
        },
      ],
      ["todo_unlink_doc", { todoId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", linkId: "link-id" }],
    ])
    expect(window.localStorage.length).toBe(0)
  })

  it("fails honestly in the browser instead of using localStorage", async () => {
    const store = createTodoStore()
    expect(store.kind).toBe("browser-unavailable")
    await expect(store.list(null)).rejects.toThrow(
      /only available in the Merlin desktop application/,
    )
    await expect(store.create(null, "Title", "Notes", null)).rejects.toThrow(
      /only available in the Merlin desktop application/,
    )
    expect(window.localStorage.length).toBe(0)
  })
})
