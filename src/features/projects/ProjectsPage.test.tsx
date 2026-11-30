import { fireEvent, render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type { DocsEditorDocument, DocsManifest } from "@/docs/model"
import type { DocsStore } from "@/docs/store"
import type { PanelLayout } from "@/layout/model"
import type { LayoutStore } from "@/layout/store"
import type { MilestoneSummary } from "@/milestones/model"
import type { MilestoneStore } from "@/milestones/store"
import type { LaunchActionStore } from "@/launch-actions/store"
import { PROJECTS_UNAVAILABLE_DESCRIPTION } from "@/projects/copy"
import type { ProjectSummary } from "@/projects/model"
import type { ProjectStore } from "@/projects/store"
import type { TodoDetail, TodoSummary } from "@/todos/model"
import type { TodoStore } from "@/todos/store"

import { ProjectsPage } from "./ProjectsPage"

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
      kind: "project_store",
      relativePath: "",
      path: `C:/data/project-store/${id}/docs`,
      status: "active",
      available: true,
    },
    nextMilestone: null,
    projectStorePath: `C:/data/project-store/${id}`,
    projectStoreReady: true,
    ...overrides,
  }
}

function replaceProject(projects: ProjectSummary[], updated: ProjectSummary) {
  projects.splice(
    projects.findIndex((candidate) => candidate.id === updated.id),
    1,
    updated,
  )
}

function createFakeStore(initial: ProjectSummary[]) {
  const projects = [...initial]
  const find = (id: string) => {
    const value = projects.find((candidate) => candidate.id === id)
    if (!value) throw new Error("missing project")
    return value
  }
  const store: ProjectStore = {
    kind: "native",
    list: vi.fn(async () => [...projects]),
    create: vi.fn(async (name, description) => {
      const created = project({
        id: "22222222-2222-4222-8222-222222222222",
        name,
        description,
      })
      projects.push(created)
      return created
    }),
    update: vi.fn(async (projectId, name, description, status) => {
      const updated = {
        ...find(projectId),
        name,
        description,
        status,
        updatedAt: "2026-12-01T00:00:00Z",
      }
      replaceProject(projects, updated)
      return updated
    }),
    archive: vi.fn(async (projectId, reason) => {
      const current = find(projectId)
      const updated: ProjectSummary = {
        ...current,
        status: "archived",
        archivedAt: "2026-12-01T00:00:00Z",
        archiveReason: reason,
        statusBeforeArchive: current.status,
        updatedAt: "2026-12-01T00:00:00Z",
      }
      replaceProject(projects, updated)
      return updated
    }),
    restore: vi.fn(async (projectId) => {
      const current = find(projectId)
      const updated: ProjectSummary = {
        ...current,
        status:
          current.statusBeforeArchive && current.statusBeforeArchive !== "archived"
            ? current.statusBeforeArchive
            : "planned",
        archivedAt: null,
        archiveReason: null,
        statusBeforeArchive: null,
        updatedAt: "2026-12-01T00:00:00Z",
      }
      replaceProject(projects, updated)
      return updated
    }),
    setChatgptUrl: vi.fn(async (projectId, url) => {
      const updated = {
        ...find(projectId),
        chatgptProjectUrl: url,
        updatedAt: "2026-12-01T00:00:00Z",
      }
      replaceProject(projects, updated)
      return updated
    }),
    connectRepository: vi.fn(async (projectId, path) => {
      const current = find(projectId)
      const updated = {
        ...current,
        repository: {
          path,
          remoteIdentity: null,
          defaultBranch: null,
          connectionStatus: "connected" as const,
          available: true,
        },
        docsRoot: {
          kind: "project_store" as const,
          relativePath: "",
          path: `C:/data/project-store/${projectId}/docs`,
          status: "skipped" as const,
          available: true,
        },
      }
      replaceProject(projects, updated)
      return { status: "connected" as const, project: updated }
    }),
    detectDocsRoot: vi.fn(async (projectId) => ({
      repositoryConnected: true,
      repositoryAvailable: true,
      candidateRelativePath: "docs",
      configured: find(projectId).docsRoot,
    })),
    confirmDocsRoot: vi.fn(async (projectId, relativePath) => {
      const updated = {
        ...find(projectId),
        docsRoot: {
          kind: "repository" as const,
          relativePath,
          path: `C:/repo/${relativePath}`,
          status: "active" as const,
          available: true,
        },
      }
      replaceProject(projects, updated)
      return updated
    }),
    createDocsRoot: vi.fn(async (projectId) => find(projectId)),
    skipDocsRoot: vi.fn(async (projectId) => find(projectId)),
  }
  return { store, projects }
}

function fakeLayoutStore(initial: PanelLayout | null = null) {
  const load = vi.fn(async () => initial)
  const save = vi.fn(async () => {})
  const store: LayoutStore = { kind: "sqlite", load, save }
  return { store, load, save }
}

function fakeMilestoneStore(initial: MilestoneSummary[] = []) {
  let milestones = [...initial]
  let sequence = initial.length
  const find = (milestoneId: string) => {
    const value = milestones.find((candidate) => candidate.id === milestoneId)
    if (!value) throw new Error("missing milestone")
    return value
  }
  const store: MilestoneStore = {
    kind: "native",
    list: vi.fn(async () => [...milestones]),
    create: vi.fn(async (projectId, title, description, targetDate) => {
      sequence += 1
      const created: MilestoneSummary = {
        id: `cccccccc-cccc-4ccc-8ccc-${String(sequence).padStart(12, "0")}`,
        projectId,
        title,
        description,
        targetDate,
        status: "upcoming",
        createdAt: "2026-11-30T00:00:00Z",
        updatedAt: "2026-11-30T00:00:00Z",
      }
      milestones = [...milestones, created]
      return created
    }),
    update: vi.fn(async (milestoneId, title, description, targetDate) => {
      const updated = { ...find(milestoneId), title, description, targetDate }
      milestones = milestones.map((entry) => (entry.id === milestoneId ? updated : entry))
      return updated
    }),
    setStatus: vi.fn(async (milestoneId, status) => {
      const updated = { ...find(milestoneId), status }
      milestones = milestones.map((entry) => (entry.id === milestoneId ? updated : entry))
      return updated
    }),
  }
  return { store, milestones: () => milestones }
}

function summaryOf(todo: TodoDetail): TodoSummary {
  return {
    id: todo.id,
    projectId: todo.projectId,
    title: todo.title,
    status: todo.status,
    dueAt: todo.dueAt,
    createdAt: todo.createdAt,
    updatedAt: todo.updatedAt,
    completedAt: todo.completedAt,
  }
}

function todoDetail(overrides: Partial<TodoDetail> = {}): TodoDetail {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    projectId: null,
    title: "Standalone task",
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

function fakeTodoStore(initial: TodoDetail[]) {
  const store: TodoStore = {
    kind: "native",
    list: vi.fn(async (projectId) =>
      initial.filter((todo) => todo.projectId === projectId).map(summaryOf),
    ),
    get: vi.fn(async (todoId) => {
      const todo = initial.find((candidate) => candidate.id === todoId)
      if (!todo) throw new Error("missing todo")
      return todo
    }),
    create: vi.fn(async (projectId, title, description, dueAt) =>
      todoDetail({ projectId, title, description, dueAt }),
    ),
    update: vi.fn(async (todoId, title, description, dueAt) => {
      const current = initial.find((candidate) => candidate.id === todoId)
      if (!current) throw new Error("missing todo")
      return { ...current, title, description, dueAt }
    }),
    setStatus: vi.fn(),
    linkDoc: vi.fn(),
    unlinkDoc: vi.fn(),
  }
  return store
}

function fakeLaunchActionStore(): LaunchActionStore {
  return {
    kind: "native",
    list: vi.fn(async () => []),
    create: vi.fn(),
    update: vi.fn(),
    delete: vi.fn(),
    execute: vi.fn(),
    openChatgptProject: vi.fn(async () => {}),
  }
}

function editorDocument(projectId: string, relativePath: string): DocsEditorDocument {
  const source = `# ${relativePath}\n`
  return {
    projectId,
    relativePath,
    activeSide: "project_store",
    source,
    contentHash: "a".repeat(64),
    sizeBytes: source.length,
    encoding: "utf-8",
    features: [],
    baselineHash: "a".repeat(64),
    backupPending: false,
    blockedSaveCount: 0,
    lastSavedAt: null,
  }
}

function fakeDocsStoreForOpen(manifests: Record<string, DocsManifest>): DocsStore {
  return {
    kind: "native",
    getManifest: vi.fn(async (projectId: string) => {
      const manifest = manifests[projectId]
      if (!manifest) throw new Error("no manifest")
      return manifest
    }),
    openDocument: vi.fn(async (projectId: string, relativePath: string) =>
      editorDocument(projectId, relativePath),
    ),
    startWatcher: vi.fn(async () => {}),
    stopWatcher: vi.fn(async () => {}),
  } as unknown as DocsStore
}

function docsManifest(projectId: string, relativePaths: string[]): DocsManifest {
  return {
    projectId,
    docsRootKind: "project_store",
    docsRootRelativePath: "",
    files: relativePaths.map((relativePath) => ({
      relativePath,
      kind: "markdown" as const,
      sizeBytes: 10,
      modifiedAt: null,
      fileIdentity: null,
      contentHash: null,
      encoding: "utf-8" as const,
      features: [],
      status: "present" as const,
      lastSeenAt: "2026-11-28T00:00:00Z",
    })),
    folders: [],
    scannedAt: "2026-11-28T00:00:00Z",
  }
}

describe("projects page", () => {
  it("renders an honest unavailable state without a native project store", () => {
    const store: ProjectStore = {
      kind: "browser-unavailable",
      list: vi.fn(),
      create: vi.fn(),
      update: vi.fn(),
      archive: vi.fn(),
      restore: vi.fn(),
      setChatgptUrl: vi.fn(),
      connectRepository: vi.fn(),
      detectDocsRoot: vi.fn(),
      confirmDocsRoot: vi.fn(),
      createDocsRoot: vi.fn(),
      skipDocsRoot: vi.fn(),
    }
    render(<ProjectsPage store={store} />)

    expect(screen.getByText(PROJECTS_UNAVAILABLE_DESCRIPTION, { exact: true })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New project" })).toBeNull()
  })

  it("exposes named search, status filters, and table columns", async () => {
    const { store } = createFakeStore([project({ name: "Apollo" })])
    render(<ProjectsPage store={store} />)

    expect(await screen.findByRole("table", { name: "Projects" })).toBeInTheDocument()
    expect(screen.getByRole("searchbox", { name: "Search projects" })).toBeInTheDocument()
    expect(screen.getByRole("combobox", { name: "Filter by status" })).toBeInTheDocument()
    expect(screen.getByRole("columnheader", { name: "Project" })).toBeInTheDocument()
    expect(screen.getByRole("columnheader", { name: "Status" })).toBeInTheDocument()
    expect(screen.getByRole("columnheader", { name: "Next milestone" })).toBeInTheDocument()
    expect(screen.getByRole("columnheader", { name: "Repository state" })).toBeInTheDocument()
    expect(screen.getByRole("columnheader", { name: "Docs state" })).toBeInTheDocument()
    expect(screen.getByRole("rowheader", { name: "Apollo" })).toBeInTheDocument()
  })

  it("shows the derived next milestone or an honest empty state for every row", async () => {
    const { store } = createFakeStore([
      project({
        name: "Dated project",
        nextMilestone: {
          id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          title: "Launch",
          targetDate: "2026-12-15",
        },
      }),
      project({
        id: "22222222-2222-4222-8222-222222222222",
        name: "Untitled project",
        nextMilestone: {
          id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
          title: "",
          targetDate: null,
        },
      }),
      project({
        id: "33333333-3333-4333-8333-333333333333",
        name: "Quiet project",
        nextMilestone: null,
      }),
    ])
    render(<ProjectsPage store={store} />)

    const dated = await screen.findByRole("row", { name: /Dated project/ })
    expect(within(dated).getByText("Launch · 2026-12-15")).toBeInTheDocument()
    expect(
      within(screen.getByRole("row", { name: /Untitled project/ })).getByText("Untitled milestone"),
    ).toBeInTheDocument()
    expect(
      within(screen.getByRole("row", { name: /Quiet project/ })).getByText("None upcoming"),
    ).toBeInTheDocument()
  })

  it("refreshes the project list after a milestone change", async () => {
    const user = userEvent.setup()
    const existing = project({ name: "Apollo" })
    const projectStore = createFakeStore([existing])
    const milestoneStore = fakeMilestoneStore([])
    vi.mocked(projectStore.store.list).mockImplementation(async () => {
      const next = milestoneStore.milestones().find((milestone) => milestone.status === "upcoming")
      return projectStore.projects.map((candidate) => ({
        ...candidate,
        nextMilestone: next
          ? { id: next.id, title: next.title, targetDate: next.targetDate }
          : null,
      }))
    })
    render(<ProjectsPage store={projectStore.store} milestoneStore={milestoneStore.store} />)

    const row = await screen.findByRole("row", { name: /Apollo/ })
    expect(within(row).getByText("None upcoming")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "New milestone" }))
    const dialog = screen.getByRole("dialog", { name: "New milestone" })
    await user.type(within(dialog).getByRole("textbox", { name: "Title (optional)" }), "Launch")
    fireEvent.change(within(dialog).getByLabelText("Target date (optional)"), {
      target: { value: "2026-12-15" },
    })
    await user.click(within(dialog).getByRole("button", { name: "Save milestone" }))

    await waitFor(() => expect(within(row).getByText("Launch · 2026-12-15")).toBeInTheDocument())
    expect(milestoneStore.store.create).toHaveBeenCalledWith(
      existing.id,
      "Launch",
      "",
      "2026-12-15",
    )
    expect(projectStore.store.list).toHaveBeenCalledTimes(2)
  })

  it("keeps a repository-unavailable project accessible", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([
      project({
        name: "Offline project",
        repository: {
          path: "C:/dev/missing",
          remoteIdentity: null,
          defaultBranch: null,
          connectionStatus: "unavailable",
          available: false,
        },
        docsRoot: null,
      }),
    ])
    render(<ProjectsPage store={store} />)

    const row = await screen.findByRole("row", { name: /Offline project/ })
    expect(within(row).getByText("Unavailable")).toBeInTheDocument()
    await user.click(row)
    const detail = screen.getByRole("region", { name: "Project registration" })
    expect(within(detail).getByText("C:/dev/missing")).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Connect repository" })).toBeNull()
  })

  it("creates and selects a project without a repository", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([])
    render(<ProjectsPage store={store} />)

    expect(await screen.findByText(/No projects yet/)).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "New project" }))
    const dialog = screen.getByRole("dialog", { name: "New project" })
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Apollo")
    await user.type(within(dialog).getByRole("textbox", { name: "Description" }), "Docs and tasks")
    await user.click(within(dialog).getByRole("button", { name: "Create project" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(await screen.findByRole("rowheader", { name: "Apollo" })).toBeInTheDocument()
    expect(screen.getByText("Project created.")).toBeInTheDocument()
    const detail = screen.getByRole("region", { name: "Project registration" })
    expect(within(detail).getByText(/Merlin Project Store/)).toBeInTheDocument()
    expect(within(detail).getByText(/Ready/)).toBeInTheDocument()
    expect(store.create).toHaveBeenCalledWith("Apollo", "Docs and tasks")
  })

  it("connects a repository and confirms the detected docs folder", async () => {
    const user = userEvent.setup()
    const existing = project()
    const { store } = createFakeStore([existing])
    render(<ProjectsPage store={store} />)

    await screen.findByRole("table", { name: "Projects" })
    await user.click(screen.getByRole("button", { name: "Connect repository" }))
    let dialog = screen.getByRole("dialog", { name: "Connect repository" })
    await user.type(
      within(dialog).getByRole("textbox", { name: "Repository folder" }),
      "C:/dev/apollo",
    )
    await user.click(within(dialog).getByRole("button", { name: "Connect repository" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(await screen.findByText("C:/dev/apollo")).toBeInTheDocument()
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Confirm docs folder" })).toBeInTheDocument(),
    )

    await user.click(screen.getByRole("button", { name: "Confirm docs folder" }))
    dialog = screen.getByRole("dialog", { name: "Use docs as the Docs root?" })
    await user.click(within(dialog).getByRole("button", { name: "Confirm docs root" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(await screen.findByText("Docs root confirmed.")).toBeInTheDocument()
    expect(store.confirmDocsRoot).toHaveBeenCalledWith(existing.id, "docs")
    expect(
      screen.getByText(
        "Select a document to preview it, then choose Edit. Merlin saves to the active copy and shows when the other copy is pending reconciliation.",
      ),
    ).toBeInTheDocument()
    expect(screen.getByRole("region", { name: "Docs browser" })).toBeInTheDocument()
  })

  it("shows the existing project comparison before opening a duplicate reconnect", async () => {
    const user = userEvent.setup()
    const current = project({
      id: "11111111-1111-4111-8111-111111111111",
      name: "Current",
      repository: null,
    })
    const existing = project({
      id: "22222222-2222-4222-8222-222222222222",
      name: "Existing",
      repository: {
        path: "C:/dev/shared",
        remoteIdentity: "https://example.com/team/repo.git",
        defaultBranch: "main",
        connectionStatus: "connected",
        available: true,
      },
      docsRoot: {
        kind: "repository",
        relativePath: "docs",
        path: "C:/dev/shared/docs",
        status: "active",
        available: true,
      },
    })
    const { store } = createFakeStore([current])
    vi.mocked(store.connectRepository).mockResolvedValueOnce({
      status: "alreadyConnected",
      existingProjectId: existing.id,
      existingProjectName: existing.name,
      comparison: {
        localPath: "C:/dev/shared",
        remoteIdentity: "https://example.com/team/repo.git",
        docsRootKind: "repository",
        docsRootStatus: "active",
        docsRootRelativePath: "docs",
        docsRootAvailable: true,
        manifestFileCount: 12,
        lastObservedHead: "abcdef1234567890abcdef1234567890abcdef12",
        lastObservedBranch: "main",
        backupState: "current",
      },
    })
    render(<ProjectsPage store={store} />)

    await user.click(await screen.findByRole("button", { name: "Connect repository" }))
    let dialog = screen.getByRole("dialog", { name: "Connect repository" })
    await user.type(
      within(dialog).getByRole("textbox", { name: "Repository folder" }),
      "C:/dev/shared",
    )
    await user.click(within(dialog).getByRole("button", { name: "Connect repository" }))

    dialog = await screen.findByRole("dialog", { name: "Connect repository" })
    expect(await within(dialog).findByText(/already registered to/)).toBeInTheDocument()
    expect(within(dialog).getByText("Existing")).toBeInTheDocument()
    expect(within(dialog).getByText("docs · available")).toBeInTheDocument()
    expect(within(dialog).getByText("12")).toBeInTheDocument()
    expect(within(dialog).getByText("main at abcdef12")).toBeInTheDocument()
    expect(within(dialog).getByText("current")).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Open Existing" }))
    expect(await screen.findByText("Opened Existing.")).toBeInTheDocument()
    expect(store.connectRepository).toHaveBeenCalledTimes(1)
  })

  it("excludes archived projects by default and finds and restores them through the archived filter", async () => {
    const user = userEvent.setup()
    const current = project({ name: "Current project" })
    const archived = project({
      id: "33333333-3333-4333-8333-333333333333",
      name: "Old Apollo",
      status: "archived",
      archivedAt: "2026-11-20T12:00:00Z",
      archiveReason: "Paused",
      statusBeforeArchive: "passive",
    })
    const { store } = createFakeStore([current, archived])
    render(<ProjectsPage store={store} />)

    expect(await screen.findByRole("rowheader", { name: "Current project" })).toBeInTheDocument()
    expect(screen.queryByRole("rowheader", { name: "Old Apollo" })).toBeNull()

    await user.selectOptions(screen.getByRole("combobox", { name: "Filter by status" }), "archived")
    expect(await screen.findByRole("rowheader", { name: "Old Apollo" })).toBeInTheDocument()
    await user.type(screen.getByRole("searchbox", { name: "Search projects" }), "apollo")
    expect(screen.getByRole("rowheader", { name: "Old Apollo" })).toBeInTheDocument()

    await user.click(screen.getByRole("row", { name: /Old Apollo/ }))
    const detail = screen.getByRole("region", { name: "Project registration" })
    expect(within(detail).getByText("Archived", { selector: "dd" })).toBeInTheDocument()
    expect(within(detail).getByText("Paused")).toBeInTheDocument()
    expect(within(detail).getByText("2026-11-20T12:00:00Z")).toBeInTheDocument()

    await user.click(within(detail).getByRole("button", { name: "Restore project" }))
    expect(await screen.findByText("Project restored to Passive.")).toBeInTheDocument()
    expect(store.restore).toHaveBeenCalledWith(archived.id)
    await waitFor(() => expect(screen.queryByRole("rowheader", { name: "Old Apollo" })).toBeNull())
    expect(within(detail).getByRole("textbox", { name: "Project name" })).toHaveValue("Old Apollo")
  })

  it("shows loading, empty-search, and load-error states honestly", async () => {
    let resolveList!: (value: ProjectSummary[]) => void
    const listPromise = new Promise<ProjectSummary[]>((resolve) => {
      resolveList = resolve
    })
    const pending = createFakeStore([])
    vi.mocked(pending.store.list).mockImplementationOnce(() => listPromise)
    const { unmount } = render(<ProjectsPage store={pending.store} />)
    expect(screen.getByText("Loading projects")).toBeInTheDocument()
    resolveList([project({ name: "Loaded later" })])
    expect(await screen.findByRole("table", { name: "Projects" })).toBeInTheDocument()
    unmount()

    const { store } = createFakeStore([project({ name: "No match" })])
    render(<ProjectsPage store={store} />)
    await screen.findByRole("table", { name: "Projects" })
    await userEvent.type(screen.getByRole("searchbox", { name: "Search projects" }), "unfindable")
    expect(
      await screen.findByText("No projects match the current search and status filter."),
    ).toBeInTheDocument()

    const failing = createFakeStore([])
    vi.mocked(failing.store.list).mockRejectedValueOnce(new Error("load failed"))
    render(<ProjectsPage store={failing.store} />)
    expect(await screen.findByText("Projects could not be loaded.")).toBeInTheDocument()
  })

  it("supports roving row focus and Enter/Space selection", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([
      project({ id: "11111111-1111-4111-8111-111111111111", name: "Alpha" }),
      project({ id: "22222222-2222-4222-8222-222222222222", name: "Beta" }),
    ])
    render(<ProjectsPage store={store} />)

    const alpha = await screen.findByRole("row", { name: /Alpha/ })
    const beta = screen.getByRole("row", { name: /Beta/ })
    expect(alpha).toHaveAttribute("tabindex", "0")
    expect(beta).toHaveAttribute("tabindex", "-1")

    alpha.focus()
    await user.keyboard("{ArrowDown}")
    expect(beta).toHaveFocus()
    expect(beta).toHaveAttribute("tabindex", "0")

    await user.keyboard("{Enter}")
    expect(beta).toHaveAttribute("aria-current", "true")
    expect(alpha).not.toHaveAttribute("aria-current")

    alpha.focus()
    await user.keyboard(" ")
    expect(alpha).toHaveAttribute("aria-current", "true")
    expect(beta).not.toHaveAttribute("aria-current")
  })

  it("saves project details and reports validation failures", async () => {
    const user = userEvent.setup()
    const existing = project({ name: "Apollo", description: "Original" })
    const { store } = createFakeStore([existing])
    render(<ProjectsPage store={store} />)

    const detail = await screen.findByRole("region", { name: "Project registration" })
    const name = within(detail).getByRole("textbox", { name: "Project name" })
    await user.click(name)
    await user.keyboard("{Control>}a{/Control}{Backspace}")
    await user.type(name, "Apollo II")
    await user.selectOptions(within(detail).getByRole("combobox", { name: "Status" }), "active")
    await user.click(within(detail).getByRole("button", { name: "Save changes" }))

    await waitFor(() =>
      expect(store.update).toHaveBeenCalledWith(existing.id, "Apollo II", "Original", "active"),
    )
    expect(await screen.findByText("Project updated.")).toBeInTheDocument()
    expect(await screen.findByRole("rowheader", { name: "Apollo II" })).toBeInTheDocument()

    await user.click(name)
    await user.keyboard("{Control>}a{/Control}{Backspace}")
    await user.click(within(detail).getByRole("button", { name: "Save changes" }))
    expect(await within(detail).findByText("Enter a project name.")).toBeInTheDocument()
    expect(store.update).toHaveBeenCalledTimes(1)

    vi.mocked(store.update).mockRejectedValueOnce(new Error("update failed"))
    await user.type(name, "Rejected")
    await user.click(within(detail).getByRole("button", { name: "Save changes" }))
    expect(
      await within(detail).findByText(
        "Project could not be updated. Check the name, status, and try again.",
      ),
    ).toBeInTheDocument()
  })

  it("archives with an optional reason and removes the project from the default view", async () => {
    const user = userEvent.setup()
    const existing = project({ name: "Apollo" })
    const { store } = createFakeStore([existing])
    render(<ProjectsPage store={store} />)

    await screen.findByRole("table", { name: "Projects" })
    await user.click(screen.getByRole("button", { name: "Archive project" }))
    const dialog = screen.getByRole("dialog", { name: "Archive project?" })
    await user.type(
      within(dialog).getByRole("textbox", { name: "Archive reason (optional)" }),
      "Waiting for review",
    )
    await user.click(within(dialog).getByRole("button", { name: "Archive" }))

    await waitFor(() =>
      expect(store.archive).toHaveBeenCalledWith(existing.id, "Waiting for review"),
    )
    expect(await screen.findByText("Project archived.")).toBeInTheDocument()
    expect(screen.queryByRole("rowheader", { name: "Apollo" })).toBeNull()
    const detail = screen.getByRole("region", { name: "Project registration" })
    expect(within(detail).getByRole("button", { name: "Restore project" })).toBeInTheDocument()

    await user.selectOptions(screen.getByRole("combobox", { name: "Filter by status" }), "archived")
    expect(await screen.findByRole("rowheader", { name: "Apollo" })).toBeInTheDocument()
  })

  it("validates and clears the ChatGPT project URL", async () => {
    const user = userEvent.setup()
    const existing = project({ name: "Apollo" })
    const { store } = createFakeStore([existing])
    render(<ProjectsPage store={store} />)

    const detail = await screen.findByRole("region", { name: "Project registration" })
    const url = within(detail).getByRole("textbox", { name: "ChatGPT project URL" })
    await user.type(url, "http://example.com")
    await user.click(within(detail).getByRole("button", { name: "Save URL" }))
    expect(await within(detail).findByText("Enter an HTTPS URL.")).toBeInTheDocument()
    expect(store.setChatgptUrl).not.toHaveBeenCalled()

    await user.clear(url)
    await user.type(url, "https://chatgpt.com/g/apollo")
    await user.click(within(detail).getByRole("button", { name: "Save URL" }))
    await waitFor(() =>
      expect(store.setChatgptUrl).toHaveBeenCalledWith(existing.id, "https://chatgpt.com/g/apollo"),
    )
    expect(await screen.findByText("ChatGPT project URL saved.")).toBeInTheDocument()

    await user.clear(url)
    await user.click(within(detail).getByRole("button", { name: "Save URL" }))
    await waitFor(() => expect(store.setChatgptUrl).toHaveBeenLastCalledWith(existing.id, null))
    expect(await screen.findByText("ChatGPT project URL cleared.")).toBeInTheDocument()

    vi.mocked(store.setChatgptUrl).mockRejectedValueOnce(new Error("rejected"))
    await user.type(url, "https://example.com/rejected")
    await user.click(within(detail).getByRole("button", { name: "Save URL" }))
    expect(
      await within(detail).findByText("ChatGPT project URL must be a valid HTTPS URL."),
    ).toBeInTheDocument()
  }, 30_000)

  it("opens the stored ChatGPT project URL externally", async () => {
    const user = userEvent.setup()
    const existing = project({
      name: "Apollo",
      chatgptProjectUrl: "https://chatgpt.com/g/apollo",
    })
    const { store } = createFakeStore([existing])
    const launchStore = fakeLaunchActionStore()
    render(<ProjectsPage store={store} launchStore={launchStore} />)

    const detail = await screen.findByRole("region", { name: "Project registration" })
    await user.click(within(detail).getByRole("button", { name: "Open ChatGPT project" }))
    await waitFor(() => expect(launchStore.openChatgptProject).toHaveBeenCalledWith(existing.id))
    expect(
      await screen.findByText("ChatGPT project opened in the system browser."),
    ).toBeInTheDocument()
    expect(store.setChatgptUrl).not.toHaveBeenCalled()
  })

  it("keeps the ChatGPT URL form and open action read-only for archived projects", async () => {
    const archived = project({
      name: "Old Apollo",
      status: "archived",
      archivedAt: "2026-11-20T12:00:00Z",
      archiveReason: "Paused",
      statusBeforeArchive: "passive",
      chatgptProjectUrl: "https://chatgpt.com/g/old-apollo",
    })
    const { store } = createFakeStore([archived])
    const launchStore = fakeLaunchActionStore()
    render(<ProjectsPage store={store} launchStore={launchStore} />)

    await screen.findByRole("combobox", { name: "Filter by status" })
    await userEvent.selectOptions(
      screen.getByRole("combobox", { name: "Filter by status" }),
      "archived",
    )
    await userEvent.click(await screen.findByRole("row", { name: /Old Apollo/ }))
    const detail = screen.getByRole("region", { name: "Project registration" })
    expect(within(detail).getByRole("textbox", { name: "ChatGPT project URL" })).toBeDisabled()
    expect(within(detail).getByRole("button", { name: "Save URL" })).toBeDisabled()
    expect(within(detail).getByRole("button", { name: "Open ChatGPT project" })).toBeDisabled()
    expect(
      within(detail).getByText(
        "This project is archived. Restore it to change or open the ChatGPT project URL.",
      ),
    ).toBeInTheDocument()
  })

  it("opens the four-panel workbench and keeps project registration reachable", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([project({ name: "Apollo" })])
    const layout = fakeLayoutStore()
    render(<ProjectsPage store={store} layoutStore={layout.store} />)

    const workbench = await screen.findByTestId("project-workbench")
    expect(await screen.findByRole("table", { name: "Projects" })).toBeInTheDocument()

    const panels = within(workbench).getByRole("group", { name: "Apollo workbench panels" })
    expect(
      within(panels)
        .getAllByRole("region")
        .map((panel) => panel.getAttribute("aria-label")),
    ).toEqual(["Docs", "Todos", "Activity", "Resources"])
    expect(within(workbench).getByRole("heading", { name: "Apollo" })).toBeInTheDocument()
    expect(within(workbench).getByText("Status: Planned")).toBeInTheDocument()
    expect(within(workbench).getByTestId("workbench-repository-state")).toHaveTextContent(
      "No repository connected",
    )

    const details = screen.getByRole("region", { name: "Project registration" })
    expect(within(details).getByRole("textbox", { name: "Project name" })).toHaveValue("Apollo")

    const toggle = within(workbench).getByRole("button", { name: "Project details" })
    expect(toggle).toHaveAttribute("aria-expanded", "true")
    await user.click(toggle)
    expect(screen.queryByRole("region", { name: "Project registration" })).toBeNull()
    expect(toggle).toHaveAttribute("aria-expanded", "false")
    await user.click(toggle)
    expect(await screen.findByRole("region", { name: "Project registration" })).toBeInTheDocument()
    expect(layout.load).toHaveBeenCalledTimes(1)
  }, 30_000)

  it("keeps the global panel layout across project switches", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([
      project({ id: "11111111-1111-4111-8111-111111111111", name: "Apollo" }),
      project({ id: "22222222-2222-4222-8222-222222222222", name: "Beta" }),
    ])
    const layout = fakeLayoutStore()
    render(<ProjectsPage store={store} layoutStore={layout.store} />)

    const workbench = await screen.findByTestId("project-workbench")
    const panels = within(workbench).getByRole("group", { name: "Apollo workbench panels" })
    const firstHandle = within(panels).getAllByRole("separator")[0]!
    expect(firstHandle).toHaveAttribute("aria-valuenow", "35")
    firstHandle.focus()
    await user.keyboard("{ArrowRight}")
    await waitFor(() => expect(layout.save).toHaveBeenCalled())
    await waitFor(() => expect(firstHandle.getAttribute("aria-valuenow")).not.toBe("35"))
    const resized = firstHandle.getAttribute("aria-valuenow")

    await user.click(screen.getByRole("row", { name: /Beta/ }))
    expect(await within(workbench).findByRole("heading", { name: "Beta" })).toBeInTheDocument()
    expect(layout.load).toHaveBeenCalledTimes(1)
    expect(firstHandle.getAttribute("aria-valuenow")).toBe(resized)
    expect(within(workbench).queryByRole("button", { name: "Restore Docs" })).toBeNull()
  }, 30_000)

  it("opens the existing Docs surface in project details from the Docs panel", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([project({ name: "Apollo" })])
    const layout = fakeLayoutStore()
    render(<ProjectsPage store={store} layoutStore={layout.store} />)

    const workbench = await screen.findByTestId("project-workbench")
    await user.click(within(workbench).getByRole("button", { name: "Project details" }))
    expect(screen.queryByRole("region", { name: "Project registration" })).toBeNull()

    await user.click(
      within(workbench).getByRole("button", { name: "Open Docs in project details" }),
    )
    const details = await screen.findByRole("region", { name: "Project registration" })
    expect(details).toHaveFocus()
    expect(within(details).getByRole("region", { name: "Docs browser" })).toBeInTheDocument()
    expect(
      within(details).getByText(
        "Select a document to preview it, then choose Edit. Merlin saves to the active copy and shows when the other copy is pending reconciliation.",
      ),
    ).toBeInTheDocument()
  }, 30_000)

  it("lists only standalone todos in its own section without fabricating a project", async () => {
    const user = userEvent.setup()
    const { store } = createFakeStore([project({ name: "Apollo" })])
    const todoStore = fakeTodoStore([
      todoDetail({ title: "Buy milk", description: "Two litres" }),
      todoDetail({
        id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        projectId: "11111111-1111-4111-8111-111111111111",
        title: "Project task",
      }),
    ])
    render(<ProjectsPage store={store} todoStore={todoStore} />)

    const section = await screen.findByRole("region", { name: "Standalone todos" })
    expect(await within(section).findByRole("button", { name: "Buy milk" })).toBeInTheDocument()
    expect(within(section).queryByRole("button", { name: "Project task" })).toBeNull()
    expect(todoStore.list).toHaveBeenCalledWith(null)
    expect(section).toHaveTextContent("Standalone todos are not attached to any project.")

    await user.click(within(section).getByRole("button", { name: "New todo" }))
    const dialog = screen.getByRole("dialog", { name: "New todo" })
    expect(
      within(dialog).getByText("This standalone todo is not attached to any project."),
    ).toBeInTheDocument()
    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "New standalone")
    await user.click(within(dialog).getByRole("button", { name: "Save todo" }))
    await waitFor(() =>
      expect(todoStore.create).toHaveBeenCalledWith(null, "New standalone", "", null),
    )
  }, 30_000)

  it("switches to the linked project workbench and opens its existing editor", async () => {
    const user = userEvent.setup()
    const plain = project({
      id: "44444444-4444-4444-8444-444444444444",
      name: "Plain",
      docsRoot: null,
    })
    const apollo = project({
      id: "55555555-5555-4555-8555-555555555555",
      name: "Apollo",
    })
    const { store } = createFakeStore([plain, apollo])
    const todoStore = fakeTodoStore([
      todoDetail({
        title: "Review Apollo docs",
        links: [
          {
            id: "link-1",
            projectId: apollo.id,
            projectName: "Apollo",
            relativePath: "apollo.md",
            available: true,
          },
        ],
      }),
    ])
    const docsStore = fakeDocsStoreForOpen({
      [apollo.id]: docsManifest(apollo.id, ["apollo.md"]),
    })
    const layout = fakeLayoutStore()
    render(
      <ProjectsPage
        store={store}
        todoStore={todoStore}
        docsStore={docsStore}
        layoutStore={layout.store}
      />,
    )

    const section = await screen.findByRole("region", { name: "Standalone todos" })
    await user.click(await within(section).findByRole("button", { name: "Review Apollo docs" }))
    const dialog = await screen.findByRole("dialog", { name: "Todo details" })
    await user.click(within(dialog).getByRole("button", { name: "Open apollo.md in Apollo" }))

    await waitFor(() => expect(docsStore.openDocument).toHaveBeenCalledWith(apollo.id, "apollo.md"))
    expect(
      await screen.findByRole("region", { name: "Document editor: apollo.md" }),
    ).toBeInTheDocument()
    const workbench = screen.getByTestId("project-workbench")
    expect(within(workbench).getByRole("heading", { name: "Apollo" })).toBeInTheDocument()
    expect(screen.queryByRole("dialog", { name: "Todo details" })).toBeNull()
  }, 30_000)
})
