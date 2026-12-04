import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type { DocsFileSummary, DocsManifest } from "@/docs/model"
import type { DocsStore } from "@/docs/store"
import type { ProjectSummary } from "@/projects/model"
import type { TodoDetail, TodoSummary } from "@/todos/model"
import { createTodoStore, type TodoStore } from "@/todos/store"

import { TodosPanel } from "./TodosPanel"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"
const OTHER_PROJECT_ID = "22222222-2222-4222-8222-222222222222"

function project(overrides: Partial<ProjectSummary> = {}): ProjectSummary {
  const id = overrides.id ?? PROJECT_ID
  return {
    id,
    name: "Merlin",
    description: "",
    status: "planned",
    createdAt: "2026-11-28T00:00:00Z",
    updatedAt: "2026-11-28T00:00:00Z",
    archivedAt: null,
    archiveReason: null,
    statusBeforeArchive: null,
    chatgptProjectUrl: null,
    repository: null,
    docsRoot: {
      kind: "project_store",
      relativePath: "",
      path: `C:/data/project-store/${id}/docs`,
      status: "active",
      available: true,
    },
    nextMilestone: null,
    projectStorePath: `C:/data/project-store/${id}`,
    projectStoreReady: true,
    resourcesAllocated: 0,
    ...overrides,
  }
}

function doc(relativePath: string, overrides: Partial<DocsFileSummary> = {}): DocsFileSummary {
  return {
    relativePath,
    kind: "markdown",
    sizeBytes: 10,
    modifiedAt: null,
    fileIdentity: null,
    contentHash: null,
    encoding: "utf-8",
    features: [],
    status: "present",
    lastSeenAt: "2026-11-28T00:00:00Z",
    ...overrides,
  }
}

function manifest(projectId: string, files: DocsFileSummary[]): DocsManifest {
  return {
    projectId,
    docsRootKind: "project_store",
    docsRootRelativePath: "",
    files,
    folders: [],
    scannedAt: "2026-11-28T00:00:00Z",
  }
}

function fakeDocsStore(manifests: Record<string, DocsManifest>): DocsStore {
  return {
    kind: "native",
    getManifest: vi.fn(async (projectId: string) => {
      const value = manifests[projectId]
      if (!value) throw new Error("no manifest")
      return value
    }),
  } as unknown as DocsStore
}

function todo(overrides: Partial<TodoDetail> = {}): TodoDetail {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    projectId: PROJECT_ID,
    title: "Todo",
    description: "",
    status: "todo",
    dueAt: null,
    createdAt: "2026-11-28T08:00:00Z",
    updatedAt: "2026-11-28T08:00:00Z",
    completedAt: null,
    links: [],
    ...overrides,
  }
}

function createFakeTodoStore(
  initial: TodoDetail[],
  manifests: Record<string, DocsManifest> = {},
  projectNames: Record<string, string> = {},
) {
  let todos = initial.map((entry) => ({ ...entry, links: [...entry.links] }))
  let linkSequence = 0
  const find = (todoId: string) => {
    const value = todos.find((candidate) => candidate.id === todoId)
    if (!value) throw new Error("missing todo")
    return value
  }
  const store: TodoStore = {
    kind: "native",
    list: vi.fn(async (projectId) => {
      const summaries: TodoSummary[] = todos
        .filter((entry) => entry.projectId === projectId)
        .map((entry) => ({
          id: entry.id,
          projectId: entry.projectId,
          title: entry.title,
          status: entry.status,
          dueAt: entry.dueAt,
          createdAt: entry.createdAt,
          updatedAt: entry.updatedAt,
          completedAt: entry.completedAt,
        }))
      return summaries
    }),
    get: vi.fn(async (todoId) => ({ ...find(todoId), links: [...find(todoId).links] })),
    create: vi.fn(async (projectId, title, description, dueAt) => {
      const created = todo({
        id: `bbbbbbbb-bbbb-4bbb-8bbb-${String(todos.length + 1).padStart(12, "0")}`,
        projectId,
        title,
        description,
        dueAt,
        links: [],
      })
      todos.push(created)
      return created
    }),
    update: vi.fn(async (todoId, title, description, dueAt) => {
      const current = find(todoId)
      const updated = { ...current, title, description, dueAt }
      todos = todos.map((entry) => (entry.id === todoId ? updated : entry))
      return updated
    }),
    setStatus: vi.fn(async (todoId, status) => {
      const current = find(todoId)
      const updated: TodoDetail = {
        ...current,
        status,
        completedAt: status === "done" ? (current.completedAt ?? "2026-11-30T12:00:00Z") : null,
      }
      todos = todos.map((entry) => (entry.id === todoId ? updated : entry))
      return updated
    }),
    linkDoc: vi.fn(async (todoId, projectId, relativePath) => {
      const current = find(todoId)
      if (
        current.links.some(
          (link) => link.projectId === projectId && link.relativePath === relativePath,
        )
      ) {
        return current
      }
      linkSequence += 1
      const files = manifests[projectId]?.files ?? []
      const available = files.some(
        (file) => file.relativePath === relativePath && file.status === "present",
      )
      const updated: TodoDetail = {
        ...current,
        links: [
          ...current.links,
          {
            id: `link-${linkSequence}`,
            projectId,
            projectName: projectNames[projectId] ?? "Project",
            relativePath,
            available,
          },
        ],
      }
      todos = todos.map((entry) => (entry.id === todoId ? updated : entry))
      return updated
    }),
    unlinkDoc: vi.fn(async (todoId, linkId) => {
      const current = find(todoId)
      const updated = {
        ...current,
        links: current.links.filter((link) => link.id !== linkId),
      }
      todos = todos.map((entry) => (entry.id === todoId ? updated : entry))
      return updated
    }),
  }
  return store
}

function renderPanel(
  store: TodoStore,
  options: {
    projectId?: string | null
    projects?: ProjectSummary[]
    docsStore?: DocsStore
    readOnly?: boolean
    onOpenDoc?: (projectId: string, relativePath: string) => void
  } = {},
) {
  return render(
    <TodosPanel
      store={store}
      projectId={options.projectId === undefined ? PROJECT_ID : options.projectId}
      projects={options.projects ?? [project()]}
      docsStore={options.docsStore ?? fakeDocsStore({})}
      readOnly={options.readOnly ?? false}
      readOnlyMessage={
        options.readOnly
          ? "This project is archived. Todos are read-only until it is restored."
          : undefined
      }
      onOpenDoc={options.onOpenDoc ?? vi.fn()}
    />,
  )
}

describe("todos panel", () => {
  it("shows an honest browser-unavailable state without browser storage", () => {
    renderPanel(createTodoStore())
    expect(
      screen.getByText(/Todos are only available in the Merlin desktop application/),
    ).toBeInTheDocument()
    expect(window.localStorage.length).toBe(0)
  })

  it("groups by state and sorts by due date then creation within each group", async () => {
    const store = createFakeTodoStore([
      todo({ id: "todo-a", title: "Due first", dueAt: "2026-12-01" }),
      todo({ id: "todo-b", title: "Due second", dueAt: "2026-12-02" }),
      todo({ id: "todo-c", title: "Undated", createdAt: "2026-11-20T00:00:00Z" }),
      todo({ id: "todo-d", title: "In progress", status: "in_progress" }),
      todo({
        id: "todo-e",
        title: "Finished",
        status: "done",
        completedAt: "2026-11-30T09:00:00Z",
      }),
    ])
    renderPanel(store)

    expect(await screen.findByRole("heading", { name: /To do/ })).toBeInTheDocument()
    const groups = screen.getAllByRole("heading", { level: 4 })
    expect(groups.map((group) => group.textContent)).toEqual([
      "To do · 3",
      "In progress · 1",
      "Done · 1",
    ])

    const list = screen.getByRole("list", { name: "To do todos" })
    const todoTitles = within(list)
      .getAllByRole("listitem")
      .map((item) => within(item).getAllByRole("button")[0]?.textContent)
    expect(todoTitles).toEqual(["Due first", "Due second", "Undated"])
    expect(screen.getByText("Completed 2026-11-30")).toBeInTheDocument()
  })

  it("shows honest loading, error, and empty states", async () => {
    const loadingStore: TodoStore = {
      ...createFakeTodoStore([]),
      list: vi.fn(() => new Promise<TodoSummary[]>(() => {})),
    }
    const loadingView = renderPanel(loadingStore)
    expect(screen.getByText("Loading todos")).toBeInTheDocument()
    loadingView.unmount()

    const errorStore = createFakeTodoStore([])
    vi.mocked(errorStore.list).mockRejectedValueOnce(new Error("unavailable"))
    const errorView = renderPanel(errorStore)
    expect(await screen.findByText("Todos could not be loaded.")).toBeInTheDocument()
    errorView.unmount()

    renderPanel(createFakeTodoStore([]))
    expect(await screen.findByText("No todos yet.")).toBeInTheDocument()
    expect(screen.queryByText(/^To do/)).toBeNull()
  })

  it("creates a standalone todo without fabricating a project association", async () => {
    const user = userEvent.setup()
    const store = createFakeTodoStore([])
    renderPanel(store, { projectId: null, projects: [project()] })

    await screen.findByText("No todos yet.")
    await user.click(screen.getByRole("button", { name: "New todo" }))
    const dialog = screen.getByRole("dialog", { name: "New todo" })
    expect(
      within(dialog).getByText("This standalone todo is not attached to any project."),
    ).toBeInTheDocument()
    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "Buy milk")
    await user.click(within(dialog).getByRole("button", { name: "Save todo" }))

    const detail = await screen.findByRole("dialog", { name: "Todo details" })
    expect(screen.getByText(/Standalone todos are not attached/)).toBeInTheDocument()
    expect(store.create).toHaveBeenCalledWith(null, "Buy milk", "", null)
    const projectSelect = within(detail).getByRole("combobox", { name: "Link project" })
    expect(projectSelect).toHaveValue("")
  })

  it("edits the scratchpad, completes, and reopens a todo", async () => {
    const user = userEvent.setup()
    const store = createFakeTodoStore([todo({ title: "Draft the plan", description: "Old" })])
    renderPanel(store)

    await user.click(await screen.findByRole("button", { name: "Draft the plan" }))
    let dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(within(dialog).getByText("Old")).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Edit todo" }))
    dialog = screen.getByRole("dialog", { name: "Edit todo" })
    const scratchpad = within(dialog).getByRole("textbox", { name: "Scratchpad" })
    await user.clear(scratchpad)
    await user.type(scratchpad, "New scratchpad")
    await user.click(within(dialog).getByRole("button", { name: "Save todo" }))

    dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(within(dialog).getByText("New scratchpad")).toBeInTheDocument()
    expect(store.update).toHaveBeenCalledWith(
      "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      "Draft the plan",
      "New scratchpad",
      null,
    )
    await user.click(within(dialog).getByRole("button", { name: "Close" }))

    await user.click(screen.getByRole("button", { name: "Complete Draft the plan" }))
    expect(await screen.findByRole("button", { name: "Reopen Draft the plan" })).toBeInTheDocument()
    expect(screen.getByText("Completed 2026-11-30")).toBeInTheDocument()
    expect(store.setStatus).toHaveBeenLastCalledWith("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", "done")

    await user.click(screen.getByRole("button", { name: "Reopen Draft the plan" }))
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Complete Draft the plan" })).toBeInTheDocument(),
    )
    expect(store.setStatus).toHaveBeenLastCalledWith("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", "todo")
  })

  it("adds, opens, removes, and visibly flags missing linked Docs", async () => {
    const user = userEvent.setup()
    const onOpenDoc = vi.fn()
    const manifests = {
      [PROJECT_ID]: manifest(PROJECT_ID, [
        doc("guide.md"),
        doc("notes.md"),
        doc("asset.bin", { kind: "file" }),
        doc("gone.md", { status: "missing" }),
      ]),
    }
    const store = createFakeTodoStore(
      [
        todo({
          title: "Link work",
          links: [
            {
              id: "link-existing",
              projectId: PROJECT_ID,
              projectName: "Merlin",
              relativePath: "guide.md",
              available: true,
            },
            {
              id: "link-missing",
              projectId: PROJECT_ID,
              projectName: "Merlin",
              relativePath: "gone.md",
              available: false,
            },
          ],
        }),
      ],
      manifests,
      { [PROJECT_ID]: "Merlin" },
    )
    renderPanel(store, { docsStore: fakeDocsStore(manifests), onOpenDoc })

    await user.click(await screen.findByRole("button", { name: "Link work" }))
    const dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(within(dialog).getByText("Not in the current Docs manifest")).toBeInTheDocument()
    expect(
      within(dialog).getByText(/Some linked Docs are no longer in the current Docs manifest/),
    ).toBeInTheDocument()
    expect(within(dialog).getByRole("button", { name: "Open gone.md in Merlin" })).toBeDisabled()

    const documentSelect = await within(dialog).findByRole("combobox", {
      name: "Document to link",
    })
    await waitFor(() =>
      expect(
        within(documentSelect)
          .getAllByRole("option")
          .map((option) => option.textContent),
      ).toEqual(["Choose a Doc", "notes.md"]),
    )
    await user.selectOptions(documentSelect, "notes.md")
    await user.click(within(dialog).getByRole("button", { name: "Add link" }))

    await waitFor(() =>
      expect(
        within(dialog).getByRole("button", { name: "Remove link to notes.md in Merlin" }),
      ).toBeInTheDocument(),
    )
    expect(store.linkDoc).toHaveBeenCalledWith(
      "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      PROJECT_ID,
      "notes.md",
    )
    await user.click(
      within(dialog).getByRole("button", { name: "Remove link to notes.md in Merlin" }),
    )
    await waitFor(() =>
      expect(
        within(dialog).queryByRole("button", { name: "Remove link to notes.md in Merlin" }),
      ).toBeNull(),
    )
    expect(store.unlinkDoc).toHaveBeenCalled()

    await user.click(within(dialog).getByRole("button", { name: "Open guide.md in Merlin" }))
    expect(onOpenDoc).toHaveBeenCalledWith(PROJECT_ID, "guide.md")
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Todo details" })).toBeNull())
  })

  it("links a standalone todo to an explicitly chosen project Doc", async () => {
    const user = userEvent.setup()
    const onOpenDoc = vi.fn()
    const manifests = {
      [PROJECT_ID]: manifest(PROJECT_ID, [doc("merlin.md")]),
      [OTHER_PROJECT_ID]: manifest(OTHER_PROJECT_ID, [doc("apollo.md")]),
    }
    const store = createFakeTodoStore(
      [todo({ projectId: null, title: "Standalone task" })],
      manifests,
      { [PROJECT_ID]: "Merlin", [OTHER_PROJECT_ID]: "Apollo" },
    )
    renderPanel(store, {
      projectId: null,
      projects: [project(), project({ id: OTHER_PROJECT_ID, name: "Apollo" })],
      docsStore: fakeDocsStore(manifests),
      onOpenDoc,
    })

    await user.click(await screen.findByRole("button", { name: "Standalone task" }))
    const dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(within(dialog).getByText(/Choose a project to list/)).toBeInTheDocument()
    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: "Link project" }),
      OTHER_PROJECT_ID,
    )
    const documentSelect = await within(dialog).findByRole("combobox", {
      name: "Document to link",
    })
    await waitFor(() =>
      expect(
        within(documentSelect)
          .getAllByRole("option")
          .map((option) => option.textContent),
      ).toEqual(["Choose a Doc", "apollo.md"]),
    )
    await user.selectOptions(documentSelect, "apollo.md")
    await user.click(within(dialog).getByRole("button", { name: "Add link" }))

    await user.click(
      await within(dialog).findByRole("button", { name: "Open apollo.md in Apollo" }),
    )
    expect(onOpenDoc).toHaveBeenCalledWith(OTHER_PROJECT_ID, "apollo.md")
    expect(store.linkDoc).toHaveBeenCalledWith(
      "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      OTHER_PROJECT_ID,
      "apollo.md",
    )
  })

  it("shows archived projects read-only without hiding their todos", async () => {
    const user = userEvent.setup()
    const store = createFakeTodoStore([todo({ title: "Preserved todo", dueAt: "2026-12-01" })])
    renderPanel(store, {
      readOnly: true,
      projects: [project({ status: "archived" })],
    })

    expect(
      await screen.findByText(
        "This project is archived. Todos are read-only until it is restored.",
      ),
    ).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Preserved todo" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New todo" })).toBeNull()
    expect(screen.queryByRole("button", { name: /Complete/ })).toBeNull()
    expect(screen.queryByRole("button", { name: /Edit/ })).toBeNull()
    expect(screen.getByRole("combobox", { name: "Status for Preserved todo" })).toBeDisabled()

    await user.click(screen.getByRole("button", { name: "Preserved todo" }))
    const dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(
      within(dialog).getByText(/This project is archived. Restore it to change linked Docs/),
    ).toBeInTheDocument()
    expect(within(dialog).queryByRole("button", { name: "Edit todo" })).toBeNull()
    expect(within(dialog).queryByRole("combobox", { name: "Link project" })).toBeNull()
  })

  it("supports keyboard activation and names every todo control", async () => {
    const user = userEvent.setup()
    const store = createFakeTodoStore([todo({ title: "Keyboard todo" })])
    renderPanel(store)

    const title = await screen.findByRole("button", { name: "Keyboard todo" })
    title.focus()
    expect(title).toHaveFocus()
    await user.keyboard("{Enter}")
    expect(await screen.findByRole("dialog", { name: "Todo details" })).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Close" }))

    expect(screen.getByRole("combobox", { name: "Status for Keyboard todo" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Complete Keyboard todo" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Edit Keyboard todo" })).toBeInTheDocument()
  })
})
