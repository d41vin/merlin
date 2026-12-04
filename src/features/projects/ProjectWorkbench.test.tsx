import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { beforeEach, describe, expect, it, vi } from "vitest"

import {
  DEFAULT_PANEL_LAYOUT,
  fromUiSdkLayout,
  LEGACY_PROOF_PANEL_LAYOUT,
  type PanelLayout,
} from "@/layout/model"
import type { LayoutStore } from "@/layout/store"
import { createDocsStore } from "@/docs/store"
import type { ActivityEvent, ActivityRefreshResult } from "@/activity/model"
import type { ActivityStore } from "@/activity/store"
import type { ProjectSummary } from "@/projects/model"
import {
  createResourceAllocationStore,
  type ResourceAllocationStore,
} from "@/resources/allocation-store"
import { createResourceStore, type ResourceStore } from "@/resources/store"
import type { TodoDetail, TodoSummary } from "@/todos/model"
import type { TodoStore } from "@/todos/store"

import { ProjectWorkbench } from "./ProjectWorkbench"

function project(overrides: Partial<ProjectSummary> = {}): ProjectSummary {
  const id = overrides.id ?? "11111111-1111-4111-8111-111111111111"
  return {
    id,
    name: "Merlin",
    description: "A project",
    status: "planned",
    createdAt: "2026-11-28T00:00:00Z",
    updatedAt: "2026-11-28T00:00:00Z",
    archivedAt: null,
    archiveReason: null,
    statusBeforeArchive: null,
    chatgptProjectUrl: null,
    repository: null,
    docsRoot: {
      kind: "repository",
      relativePath: "docs",
      path: "C:/dev/merlin/docs",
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

function fakeLayoutStore(initial: unknown = null) {
  const load = vi.fn(async () => initial as PanelLayout | null)
  const save = vi.fn(async () => {})
  const store: LayoutStore = { kind: "sqlite", load, save }
  return { store, load, save }
}

function fakeTodoStore(todos: TodoSummary[] = []): TodoStore {
  return {
    kind: "native",
    list: vi.fn(async () => todos),
    get: vi.fn(async (todoId) => {
      const summary = todos.find((todo) => todo.id === todoId)
      if (!summary) throw new Error("missing todo")
      return { ...summary, description: "", links: [] }
    }),
    create: vi.fn(),
    update: vi.fn(),
    setStatus: vi.fn(),
    linkDoc: vi.fn(),
    unlinkDoc: vi.fn(),
  }
}

function activityEvent(overrides: Partial<ActivityEvent> = {}): ActivityEvent {
  return {
    id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    projectId: "11111111-1111-4111-8111-111111111111",
    source: "merlin",
    eventType: "document_changed",
    summary: "Document saved: docs/guide.md",
    occurredAt: "2026-11-30T10:00:00Z",
    externalId: null,
    createdAt: "2026-11-30T10:00:00Z",
    metadata: { path: "docs/guide.md", action: "saved" },
    ...overrides,
  }
}

function fakeActivityStore(
  events: ActivityEvent[] = [],
  result: ActivityRefreshResult = {
    gitStatus: "available",
    importedCount: 0,
    firstCommitAt: null,
  },
): ActivityStore {
  return {
    kind: "native",
    list: vi.fn(async () => events),
    refresh: vi.fn(async () => result),
  }
}

function nativeResourceStore(): ResourceStore {
  return { ...createResourceStore(), kind: "native", list: vi.fn(async () => []) }
}

function nativeAllocationStore(): ResourceAllocationStore {
  return {
    ...createResourceAllocationStore(),
    kind: "native",
    listProject: vi.fn(async () => []),
    listResource: vi.fn(async () => []),
    allocate: vi.fn(),
    unallocate: vi.fn(),
  }
}

function workbench(
  store: LayoutStore,
  overrides: Partial<ProjectSummary> = {},
  handlers: Partial<{
    onToggleDetails: () => void
    onOpenDetails: () => void
    onRestore: () => void
    onOpenDoc: (projectId: string, relativePath: string) => void
    onOpenDocument: (relativePath: string) => void
    onOpenDocsWorkspace: () => void
  }> = {},
  todoStore: TodoStore = fakeTodoStore(),
  activityStore: ActivityStore = fakeActivityStore(),
  resourceStore: ResourceStore = nativeResourceStore(),
  allocationStore: ResourceAllocationStore = nativeAllocationStore(),
) {
  const summary = project(overrides)
  return (
    <ProjectWorkbench
      project={summary}
      layoutStore={store}
      todoStore={todoStore}
      activityStore={activityStore}
      docsStore={createDocsStore()}
      docsRevision={0}
      docsFocusRequest={null}
      projects={[summary]}
      resourceStore={resourceStore}
      allocationStore={allocationStore}
      detailsOpen={false}
      busy={false}
      onOpenResource={vi.fn()}
      onToggleDetails={handlers.onToggleDetails ?? vi.fn()}
      onOpenDetails={handlers.onOpenDetails ?? vi.fn()}
      onRestore={handlers.onRestore ?? vi.fn()}
      onOpenDoc={handlers.onOpenDoc ?? vi.fn()}
      onOpenDocument={handlers.onOpenDocument ?? vi.fn()}
      onOpenDocsWorkspace={handlers.onOpenDocsWorkspace ?? vi.fn()}
    />
  )
}

function panelSizes(group: HTMLElement) {
  return within(group)
    .getAllByRole("separator")
    .map((handle) => Number(handle.getAttribute("aria-valuenow")))
}

describe("project workbench panels", () => {
  beforeEach(() => {
    window.localStorage.clear()
  })

  it("renders the four fixed panels in order with named handles and the new default", async () => {
    const { store } = fakeLayoutStore()
    render(workbench(store))
    await screen.findByText("Panel layout is global across projects.")

    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    const panels = within(group)
      .getAllByRole("region")
      .filter((panel) => panel.hasAttribute("data-testid"))
    expect(panels.map((panel) => panel.getAttribute("aria-label"))).toEqual([
      "Docs",
      "Todos",
      "Activity",
      "Resources",
    ])
    for (const name of ["Docs", "Todos", "Activity", "Resources"]) {
      expect(within(group).getByRole("heading", { name })).toBeInTheDocument()
      expect(within(group).getByRole("button", { name: `Collapse ${name}` })).toBeInTheDocument()
    }

    const handles = within(group).getAllByRole("separator")
    expect(handles.map((handle) => handle.getAttribute("aria-label"))).toEqual([
      "Resize Docs and Todos",
      "Resize Todos and Activity",
      "Resize Activity and Resources",
    ])
    expect(panelSizes(group)).toEqual([35, 35, 15])
    expect(within(group).queryAllByRole("button", { name: /move|reorder|drag/i })).toHaveLength(0)
    expect(group.querySelectorAll("[draggable='true']")).toHaveLength(0)
    expect(screen.getByRole("button", { name: "Reset panel layout to default" })).toBeEnabled()
    expect(window.localStorage.length).toBe(0)
  }, 30_000)

  it("resizes by keyboard, collapses/restores with focus, and commits through the store", async () => {
    const user = userEvent.setup()
    const { store, save } = fakeLayoutStore()
    render(workbench(store))
    await screen.findByText("Panel layout is global across projects.")

    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    const handles = within(group).getAllByRole("separator")
    handles[0]!.focus()
    expect(handles[0]).toHaveFocus()
    await user.keyboard("{ArrowRight}")
    await waitFor(() => expect(save).toHaveBeenCalled())
    await waitFor(() => expect(panelSizes(group)[0]).toBeGreaterThan(35))

    const docsPanel = screen.getByTestId("workbench-panel-docs")
    await user.click(within(docsPanel).getByRole("button", { name: "Collapse Docs" }))
    await waitFor(() => expect(docsPanel).toHaveAttribute("data-collapsed"))
    const restore = screen.getByRole("button", { name: "Restore Docs" })
    await waitFor(() => expect(restore).toHaveFocus())
    expect(panelSizes(group)[0]).toBe(0)

    await user.click(restore)
    await waitFor(() => expect(docsPanel).not.toHaveAttribute("data-collapsed"))
    await waitFor(() =>
      expect(within(docsPanel).getByRole("button", { name: "Collapse Docs" })).toHaveFocus(),
    )
    expect(panelSizes(group)[0]).toBeGreaterThan(35)
    expect(save.mock.calls.length).toBeGreaterThanOrEqual(3)
    expect(window.localStorage.length).toBe(0)
  }, 30_000)

  it("preserves a custom global layout and restores the workbench default on reset", async () => {
    const user = userEvent.setup()
    const custom = fromUiSdkLayout([50, 0, 35, 15], DEFAULT_PANEL_LAYOUT)
    const { store, save } = fakeLayoutStore(custom)
    render(workbench(store))
    await screen.findByText("Panel layout is global across projects.")

    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    expect(panelSizes(group)).toEqual([50, 0, 35])
    expect(screen.getByTestId("workbench-panel-todos")).toHaveAttribute("data-collapsed")

    await user.click(screen.getByRole("button", { name: "Reset panel layout to default" }))
    await waitFor(() => expect(panelSizes(group)).toEqual([35, 35, 15]))
    expect(screen.getByTestId("workbench-panel-todos")).not.toHaveAttribute("data-collapsed")
    expect(save).toHaveBeenCalledWith(DEFAULT_PANEL_LAYOUT)
    expect(window.localStorage.length).toBe(0)
  }, 30_000)

  it("falls back safely from a malformed stored layout and lets reset repair it", async () => {
    const user = userEvent.setup()
    const { store, save } = fakeLayoutStore({ version: 1, panels: [] })
    render(workbench(store))
    await screen.findByText(
      "The saved panel layout is invalid. Using the default layout for this session; the stored value was not overwritten. Use Reset to repair it.",
    )
    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    expect(panelSizes(group)).toEqual([35, 35, 15])
    expect(save).not.toHaveBeenCalled()

    await user.click(screen.getByRole("button", { name: "Reset panel layout to default" }))
    await screen.findByText("Panel layout saved. The malformed stored layout was replaced.")
    expect(save).toHaveBeenCalledWith(DEFAULT_PANEL_LAYOUT)
  }, 30_000)

  it("falls back when the stored layout cannot be read and reset repairs it", async () => {
    const user = userEvent.setup()
    const { store, load, save } = fakeLayoutStore()
    load.mockRejectedValueOnce(new Error("stored JSON is invalid"))
    render(workbench(store))
    await screen.findByText(
      "Panel layout could not be loaded. Using the default layout for this session; the stored value was not changed.",
    )
    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    expect(panelSizes(group)).toEqual([35, 35, 15])
    expect(save).not.toHaveBeenCalled()

    await user.click(screen.getByRole("button", { name: "Reset panel layout to default" }))
    await screen.findByText("Panel layout saved. The unreadable stored layout was replaced.")
    expect(save).toHaveBeenCalledWith(DEFAULT_PANEL_LAYOUT)
  }, 30_000)

  it("migrates exactly the old even proof snapshot once", async () => {
    const { store, save } = fakeLayoutStore(LEGACY_PROOF_PANEL_LAYOUT)
    render(workbench(store))
    await screen.findByText(
      "Panel layout upgraded to the workbench default with Docs and Todos emphasized.",
    )
    await waitFor(() => expect(save).toHaveBeenCalled())
    expect(save).toHaveBeenCalledTimes(1)
    expect(save).toHaveBeenCalledWith(DEFAULT_PANEL_LAYOUT)
    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    expect(panelSizes(group)).toEqual([35, 35, 15])
  }, 30_000)

  it("keeps the in-memory layout and surfaces a save failure", async () => {
    const user = userEvent.setup()
    const { store, save } = fakeLayoutStore()
    save.mockRejectedValueOnce(new Error("disk unavailable"))
    render(workbench(store))
    await screen.findByText("Panel layout is global across projects.")

    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    const handles = within(group).getAllByRole("separator")
    handles[0]!.focus()
    await user.keyboard("{ArrowRight}")
    await screen.findByText(
      "Panel layout could not be saved. The current layout is kept for this session.",
    )
    expect(panelSizes(group)[0]).toBeGreaterThan(35)
    expect(within(group).getByRole("region", { name: "Docs" })).toBeInTheDocument()
  }, 30_000)

  it("keeps the panel layout loaded once when switching projects", async () => {
    const { store, load } = fakeLayoutStore()
    const { rerender } = render(workbench(store))
    await screen.findByText("Panel layout is global across projects.")
    const group = screen.getByRole("group", { name: "Merlin workbench panels" })
    const handles = within(group).getAllByRole("separator")
    handles[0]!.focus()
    await userEvent.setup().keyboard("{ArrowRight}")
    await waitFor(() => expect(panelSizes(group)[0]).toBeGreaterThan(35))
    const resized = panelSizes(group)[0]

    rerender(
      workbench(store, {
        id: "22222222-2222-4222-8222-222222222222",
        name: "Apollo",
        repository: {
          path: "C:/dev/apollo",
          remoteIdentity: null,
          defaultBranch: "main",
          connectionStatus: "connected",
          available: true,
        },
        docsRoot: {
          kind: "project_store",
          relativePath: "",
          path: "C:/data/project-store/apollo/docs",
          status: "active",
          available: true,
        },
      }),
    )

    expect(await screen.findByRole("heading", { name: "Apollo" })).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(1)
    expect(panelSizes(group)[0]).toBe(resized)
    expect(screen.queryByRole("button", { name: "Restore Docs" })).toBeNull()
  }, 30_000)

  it("shows honest not-yet-available panel states without fabricating Docs or resources", async () => {
    const { store } = fakeLayoutStore()
    render(
      workbench(store, {
        repository: {
          path: "C:/dev/missing",
          remoteIdentity: null,
          defaultBranch: null,
          connectionStatus: "unavailable",
          available: false,
        },
      }),
    )
    await screen.findByText("Panel layout is global across projects.")

    expect(screen.getByTestId("workbench-repository-state")).toHaveTextContent(
      "Repository unavailable",
    )
    expect(
      screen.getByText(/Docs browsing is only available in the Merlin desktop application/),
    ).toBeInTheDocument()
    expect(await screen.findByText("No todos yet.")).toBeInTheDocument()
    expect(await screen.findByText("No activity yet.")).toBeInTheDocument()
    expect(screen.getByText(/Earliest Git commit/)).toBeInTheDocument()
    expect(
      await screen.findByText(/No resources are allocated to this project/),
    ).toBeInTheDocument()
    expect(screen.queryByText(/\b0\b.*(todos?|resources?|accounts?|activity)/i)).toBeNull()
    expect(screen.getByRole("region", { name: "Docs" })).toBeInTheDocument()
  }, 30_000)

  it("keeps the Resources panel honestly empty without fabricated usage or balances", async () => {
    const { store } = fakeLayoutStore()
    render(workbench(store))
    await screen.findByText("Panel layout is global across projects.")

    const resources = screen.getByRole("region", { name: "Resources" })
    expect(
      await within(resources).findByText(/No resources are allocated to this project/),
    ).toBeInTheDocument()
    expect(
      within(resources).getByText(/records no usage, balance, or consumption/),
    ).toBeInTheDocument()
    expect(within(resources).queryByText(/\b0\b/)).toBeNull()
    expect(within(resources).queryByText(/[$%]/)).toBeNull()
    expect(within(resources).queryByRole("table")).toBeNull()
    expect(within(resources).queryByRole("list")).toBeNull()
    expect(within(resources).queryByRole("progressbar")).toBeNull()
  }, 30_000)

  it("creates, edits, completes, and reopens a project todo in the workbench", async () => {
    const user = userEvent.setup()
    const { store } = fakeLayoutStore()
    let todos: TodoDetail[] = []
    const todoStore: TodoStore = {
      kind: "native",
      list: vi.fn(async () => todos),
      get: vi.fn(async (todoId) => {
        const todo = todos.find((candidate) => candidate.id === todoId)
        if (!todo) throw new Error("missing todo")
        return todo
      }),
      create: vi.fn(async (projectId, title, description, dueAt) => {
        const created: TodoDetail = {
          id: "33333333-3333-4333-8333-333333333333",
          projectId,
          title,
          description,
          status: "todo",
          dueAt,
          createdAt: "2026-11-30T10:00:00Z",
          updatedAt: "2026-11-30T10:00:00Z",
          completedAt: null,
          links: [],
        }
        todos = [created]
        return created
      }),
      update: vi.fn(async (todoId, title, description, dueAt) => {
        const current = todos.find((candidate) => candidate.id === todoId)
        if (!current) throw new Error("missing todo")
        const updated = { ...current, title, description, dueAt }
        todos = [updated]
        return updated
      }),
      setStatus: vi.fn(async (todoId, status) => {
        const current = todos.find((candidate) => candidate.id === todoId)
        if (!current) throw new Error("missing todo")
        const updated: TodoDetail = {
          ...current,
          status,
          completedAt: status === "done" ? (current.completedAt ?? "2026-11-30T11:00:00Z") : null,
        }
        todos = [updated]
        return updated
      }),
      linkDoc: vi.fn(),
      unlinkDoc: vi.fn(),
    }
    render(workbench(store, {}, {}, todoStore))
    await screen.findByText("No todos yet.")

    await user.click(screen.getByRole("button", { name: "New todo" }))
    let dialog = screen.getByRole("dialog", { name: "New todo" })
    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "Ship the slice")
    await user.type(
      within(dialog).getByRole("textbox", { name: "Scratchpad" }),
      "Remember the linked Docs.",
    )
    await user.click(within(dialog).getByRole("button", { name: "Save todo" }))
    dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(within(dialog).getByText("Remember the linked Docs.")).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Close" }))

    expect(await screen.findByRole("button", { name: "Ship the slice" })).toBeInTheDocument()
    expect(screen.getByRole("heading", { name: /To do/ })).toBeInTheDocument()

    await user.click(screen.getByRole("button", { name: "Complete Ship the slice" }))
    expect(await screen.findByRole("button", { name: "Reopen Ship the slice" })).toBeInTheDocument()
    expect(screen.getByRole("heading", { name: /Done/ })).toBeInTheDocument()
    expect(screen.getByText("Completed 2026-11-30")).toBeInTheDocument()

    await user.click(screen.getByRole("button", { name: "Reopen Ship the slice" }))
    expect(
      await screen.findByRole("button", { name: "Complete Ship the slice" }),
    ).toBeInTheDocument()

    await user.click(screen.getByRole("button", { name: "Edit Ship the slice" }))
    dialog = screen.getByRole("dialog", { name: "Edit todo" })
    const title = within(dialog).getByRole("textbox", { name: "Title" })
    await user.clear(title)
    await user.type(title, "Ship the final slice")
    await user.click(within(dialog).getByRole("button", { name: "Save todo" }))
    dialog = await screen.findByRole("dialog", { name: "Todo details" })
    expect(
      within(dialog).getByRole("heading", { name: "Ship the final slice" }),
    ).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Close" }))
    expect(await screen.findByRole("button", { name: "Ship the final slice" })).toBeInTheDocument()
    expect(todoStore.create).toHaveBeenCalledWith(
      "11111111-1111-4111-8111-111111111111",
      "Ship the slice",
      "Remember the linked Docs.",
      null,
    )
    expect(todoStore.update).toHaveBeenCalledWith(
      "33333333-3333-4333-8333-333333333333",
      "Ship the final slice",
      "Remember the linked Docs.",
      null,
    )
  }, 30_000)

  it("renders source-labeled Git and Merlin activity without opening or polling", async () => {
    const { store } = fakeLayoutStore()
    const activityStore = fakeActivityStore(
      [
        activityEvent({
          id: "00000000-0000-4000-8000-000000000002",
          summary: "Document saved: docs/guide.md",
        }),
        activityEvent({
          id: "00000000-0000-4000-8000-000000000001",
          source: "git",
          eventType: "git_commit",
          summary: "Ship the activity panel",
          externalId: "0123456789abcdef0123456789abcdef01234567",
          createdAt: "2026-11-30T09:00:00Z",
          occurredAt: "2026-11-30T09:00:00Z",
          metadata: {},
        }),
      ],
      {
        gitStatus: "unavailable",
        importedCount: 0,
        firstCommitAt: null,
      },
    )
    render(workbench(store, {}, {}, fakeTodoStore(), activityStore))
    await screen.findByText("No todos yet.")

    expect(await screen.findByText("Document saved: docs/guide.md")).toBeInTheDocument()
    expect(screen.getByText("Ship the activity panel")).toBeInTheDocument()
    const activityList = screen.getByRole("list", { name: "Project activity events" })
    expect(within(activityList).getByText("Merlin")).toBeInTheDocument()
    expect(within(activityList).getByText("Git")).toBeInTheDocument()
    expect(screen.getByText(/Git activity is unavailable/)).toBeInTheDocument()
    expect(screen.getByText(/Earliest Git commit/)).toBeInTheDocument()
    expect(activityStore.refresh).toHaveBeenCalledTimes(1)
    expect(activityStore.refresh).toHaveBeenCalledWith("11111111-1111-4111-8111-111111111111")
  }, 30_000)

  it("keeps archived activity read-only and does not run an automatic Git import", async () => {
    const { store } = fakeLayoutStore()
    const activityStore = fakeActivityStore([activityEvent({ summary: "Previously imported" })])
    render(
      workbench(
        store,
        {
          status: "archived",
          archivedAt: "2026-11-20T12:00:00Z",
          archiveReason: "Paused",
          statusBeforeArchive: "passive",
        },
        {},
        fakeTodoStore(),
        activityStore,
      ),
    )
    await screen.findByText("Previously imported")

    expect(activityStore.refresh).not.toHaveBeenCalled()
    expect(screen.queryByRole("button", { name: "Refresh activity" })).toBeNull()
    expect(screen.getByText(/archived\. Activity stays visible and read-only/)).toBeInTheDocument()
  }, 30_000)

  it("offers details and restore actions in the project header", async () => {
    const user = userEvent.setup()
    const onToggleDetails = vi.fn()
    const onRestore = vi.fn()
    const { store } = fakeLayoutStore()
    render(
      workbench(
        store,
        {
          status: "archived",
          archivedAt: "2026-11-20T12:00:00Z",
          archiveReason: "Paused",
          statusBeforeArchive: "passive",
        },
        { onToggleDetails, onRestore },
      ),
    )
    await screen.findByText("Panel layout is global across projects.")

    expect(
      screen.getByText(
        "This project is archived. Todos are read-only until the project is restored; nothing is deleted.",
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New todo" })).toBeNull()

    const toggle = screen.getByRole("button", { name: "Project details" })
    expect(toggle).toHaveAttribute("aria-expanded", "false")
    await user.click(toggle)
    expect(onToggleDetails).toHaveBeenCalledTimes(1)

    await user.click(screen.getByRole("button", { name: "Restore project" }))
    expect(onRestore).toHaveBeenCalledTimes(1)
    expect(
      screen.getByText(
        "This project is archived and hidden from the default list. No data is deleted, and the workbench remains readable until it is restored.",
      ),
    ).toBeInTheDocument()
  }, 30_000)
})
