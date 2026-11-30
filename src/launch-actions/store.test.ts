import { beforeEach, describe, expect, it, vi } from "vitest"

import { createLaunchActionStore } from "./store"

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }))
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }))

const projectId = "11111111-1111-4111-8111-111111111111"
const actionId = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee"
const input = {
  name: "Tool",
  actionKind: "application" as const,
  executablePath: "C:\\Tools\\tool.exe",
  arguments: [{ kind: "repository_path" as const }],
  workingDirectory: null,
  url: null,
  folderPath: null,
}

describe("launch action persistence transport", () => {
  beforeEach(() => {
    invokeMock.mockReset()
    delete window.__TAURI_INTERNALS__
    window.localStorage.clear()
  })

  it("uses only the typed Tauri commands when the native bridge exists", async () => {
    window.__TAURI_INTERNALS__ = {}
    invokeMock.mockResolvedValue(undefined)
    const store = createLaunchActionStore()

    expect(store.kind).toBe("native")
    await store.list(projectId)
    await store.create(projectId, input)
    await store.update(actionId, input)
    await store.delete(actionId)
    await store.execute(actionId)
    await store.openChatgptProject(projectId)

    expect(invokeMock.mock.calls).toEqual([
      ["launch_actions_list", { projectId }],
      ["launch_action_create", { projectId, input }],
      ["launch_action_update", { actionId, input }],
      ["launch_action_delete", { actionId }],
      ["launch_action_execute", { actionId }],
      ["project_open_chatgpt_url", { projectId }],
    ])
    expect(window.localStorage.length).toBe(0)
  })

  it("fails honestly in the browser instead of using localStorage", async () => {
    const store = createLaunchActionStore()
    expect(store.kind).toBe("browser-unavailable")
    await expect(store.list(projectId)).rejects.toThrow(
      /only available in the Merlin desktop application/,
    )
    await expect(store.create(projectId, input)).rejects.toThrow(
      /only available in the Merlin desktop application/,
    )
    await expect(store.execute(actionId)).rejects.toThrow(
      /only available in the Merlin desktop application/,
    )
    await expect(store.openChatgptProject(projectId)).rejects.toThrow(
      /only available in the Merlin desktop application/,
    )
    expect(window.localStorage.length).toBe(0)
  })
})
