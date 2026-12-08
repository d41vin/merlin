import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type { LaunchActionInput, LaunchActionSummary, LaunchArgument } from "@/launch-actions/model"
import type { LaunchActionStore } from "@/launch-actions/store"

import { LaunchActionsSection } from "./LaunchActionsSection"

function launchAction(overrides: Partial<LaunchActionSummary> = {}): LaunchActionSummary {
  return {
    id: overrides.id ?? "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    ownerType: "project",
    ownerId: overrides.ownerId ?? "11111111-1111-4111-8111-111111111111",
    name: "Tool",
    actionKind: "application",
    enabled: true,
    executablePath: "C:\\Tools\\tool.exe",
    arguments: [],
    workingDirectory: null,
    url: null,
    folderPath: null,
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function fakeLaunchStore(initial: LaunchActionSummary[] = []) {
  let actions = [...initial]
  let sequence = initial.length
  const find = (actionId: string) => {
    const value = actions.find((candidate) => candidate.id === actionId)
    if (!value) throw new Error("missing launch action")
    return value
  }
  const store: LaunchActionStore = {
    kind: "native",
    list: vi.fn(async () => [...actions]),
    create: vi.fn(async (projectId, input: LaunchActionInput) => {
      sequence += 1
      const created: LaunchActionSummary = {
        id: `eeeeeeee-eeee-4eee-8eee-${String(sequence).padStart(12, "0")}`,
        ownerType: "project",
        ownerId: projectId,
        name: input.name,
        actionKind: input.actionKind,
        enabled: true,
        executablePath: input.executablePath,
        arguments: input.arguments,
        workingDirectory: input.workingDirectory,
        url: input.url,
        folderPath: input.folderPath,
        createdAt: "2026-12-01T00:00:00Z",
        updatedAt: "2026-12-01T00:00:00Z",
      }
      actions = [...actions, created]
      return created
    }),
    update: vi.fn(async (actionId, input) => {
      const updated: LaunchActionSummary = {
        ...find(actionId),
        name: input.name,
        actionKind: input.actionKind,
        executablePath: input.executablePath,
        arguments: input.arguments,
        workingDirectory: input.workingDirectory,
        url: input.url,
        folderPath: input.folderPath,
        updatedAt: "2026-12-01T00:00:01Z",
      }
      actions = actions.map((action) => (action.id === actionId ? updated : action))
      return updated
    }),
    delete: vi.fn(async (actionId) => {
      find(actionId)
      actions = actions.filter((action) => action.id !== actionId)
    }),
    execute: vi.fn(async (actionId) => ({
      actionId,
      actionKind: find(actionId).actionKind,
    })),
    openChatgptProject: vi.fn(async () => {}),
  }
  return { store, actions: () => actions }
}

function renderSection(
  store: LaunchActionStore,
  options: { repositoryAvailable?: boolean; readOnly?: boolean } = {},
) {
  return render(
    <LaunchActionsSection
      store={store}
      projectId="11111111-1111-4111-8111-111111111111"
      repositoryAvailable={options.repositoryAvailable ?? true}
      readOnly={options.readOnly ?? false}
    />,
  )
}

describe("launch actions section", () => {
  it("renders an honest unavailable state without a native store", () => {
    const store: LaunchActionStore = {
      kind: "browser-unavailable",
      list: vi.fn(),
      create: vi.fn(),
      update: vi.fn(),
      delete: vi.fn(),
      execute: vi.fn(),
      openChatgptProject: vi.fn(),
    }
    renderSection(store)

    expect(
      screen.getByText(
        "Launch actions are only available in the Merlin desktop application. No browser storage is used.",
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New launch action" })).toBeNull()
  })

  it("shows loading, empty, and load-error states honestly", async () => {
    let resolveList!: (value: LaunchActionSummary[]) => void
    const pendingList = new Promise<LaunchActionSummary[]>((resolve) => {
      resolveList = resolve
    })
    const pending = fakeLaunchStore([])
    vi.mocked(pending.store.list).mockImplementationOnce(() => pendingList)
    const { unmount } = renderSection(pending.store)
    expect(screen.getByText("Loading launch actions")).toBeInTheDocument()
    resolveList([])
    expect(await screen.findByText("No launch actions yet.")).toBeInTheDocument()
    unmount()

    const failing = fakeLaunchStore([])
    vi.mocked(failing.store.list).mockRejectedValueOnce(new Error("load failed"))
    renderSection(failing.store)
    expect(await screen.findByText("Launch actions could not be loaded.")).toBeInTheDocument()
  })

  it("creates an application action with literal and repository-path arguments", async () => {
    const user = userEvent.setup()
    const { store } = fakeLaunchStore([])
    renderSection(store)

    await screen.findByText("No launch actions yet.")
    await user.click(screen.getByRole("button", { name: "New launch action" }))
    const dialog = screen.getByRole("dialog", { name: "New launch action" })
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Build tool")
    await user.type(
      within(dialog).getByRole("textbox", { name: "Executable path" }),
      "C:\\Tools\\tool.exe",
    )
    await user.type(
      within(dialog).getByRole("textbox", { name: "Working directory (optional)" }),
      "C:\\Tools",
    )
    await user.click(within(dialog).getByRole("button", { name: "Add argument" }))
    await user.type(
      within(dialog).getByRole("textbox", { name: "Argument 1 literal" }),
      "repository_path",
    )
    await user.click(within(dialog).getByRole("button", { name: "Add argument" }))
    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: "Argument 2 type" }),
      "repository_path",
    )
    expect(
      within(dialog).getByText("Resolved to the canonical project repository path at launch."),
    ).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Save launch action" }))

    await waitFor(() =>
      expect(store.create).toHaveBeenCalledWith("11111111-1111-4111-8111-111111111111", {
        name: "Build tool",
        actionKind: "application",
        executablePath: "C:\\Tools\\tool.exe",
        arguments: [{ kind: "literal", value: "repository_path" }, { kind: "repository_path" }],
        workingDirectory: "C:\\Tools",
        url: null,
        folderPath: null,
      }),
    )
    expect(await screen.findByText("Launch action saved.")).toBeInTheDocument()
    expect(await screen.findByText("Build tool")).toBeInTheDocument()
    expect(screen.getByText("Application")).toBeInTheDocument()
    expect(
      screen.getByText("Uses repository path token", {
        selector: ".merlin-launch-action-summary > span",
      }),
    ).toBeInTheDocument()
  })

  it("switches kind-specific fields when editing an action", async () => {
    const user = userEvent.setup()
    const existing = launchAction({
      actionKind: "url",
      executablePath: null,
      url: "https://example.com",
    })
    const { store } = fakeLaunchStore([existing])
    renderSection(store)

    await screen.findByText("URL")
    await user.click(screen.getByRole("button", { name: "Edit Tool" }))
    const dialog = screen.getByRole("dialog", { name: "Edit launch action" })
    expect(within(dialog).getByRole("textbox", { name: "URL" })).toHaveValue("https://example.com")
    expect(within(dialog).queryByRole("textbox", { name: "Executable path" })).toBeNull()

    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: "Action kind" }),
      "folder",
    )
    expect(within(dialog).queryByRole("textbox", { name: "URL" })).toBeNull()
    await user.type(
      within(dialog).getByRole("textbox", { name: "Folder path" }),
      "C:\\Projects\\apollo",
    )
    await user.click(within(dialog).getByRole("button", { name: "Save launch action" }))

    await waitFor(() =>
      expect(store.update).toHaveBeenCalledWith(existing.id, {
        name: "Tool",
        actionKind: "folder",
        executablePath: null,
        arguments: [],
        workingDirectory: null,
        url: null,
        folderPath: "C:\\Projects\\apollo",
      }),
    )
  })

  it("confirms the executable, arguments, and working directory before execution", async () => {
    const user = userEvent.setup()
    const existing = launchAction({
      arguments: [
        { kind: "literal", value: "--mode=direct" },
        { kind: "repository_path" },
      ] as LaunchArgument[],
    })
    const { store } = fakeLaunchStore([existing])
    renderSection(store)

    await screen.findByText("Tool")
    await user.click(screen.getByRole("button", { name: "Launch Tool" }))
    const dialog = screen.getByRole("dialog", { name: 'Launch "Tool"?' })
    expect(within(dialog).getByText("C:\\Tools\\tool.exe")).toBeInTheDocument()
    expect(within(dialog).getByText("--mode=direct")).toBeInTheDocument()
    expect(within(dialog).getByText("Repository path token")).toBeInTheDocument()
    expect(within(dialog).getByText("Executable folder (default)")).toBeInTheDocument()

    await user.click(within(dialog).getByRole("button", { name: "Launch" }))
    await waitFor(() => expect(store.execute).toHaveBeenCalledWith(existing.id))
    expect(await screen.findByText("Launch requested.")).toBeInTheDocument()
  })

  it("reports launch failures without exposing configuration values", async () => {
    const user = userEvent.setup()
    const existing = launchAction()
    const { store } = fakeLaunchStore([existing])
    vi.mocked(store.execute).mockRejectedValueOnce(new Error("launch failed"))
    renderSection(store)

    await screen.findByText("Tool")
    await user.click(screen.getByRole("button", { name: "Launch Tool" }))
    await user.click(
      within(screen.getByRole("dialog", { name: 'Launch "Tool"?' })).getByRole("button", {
        name: "Launch",
      }),
    )
    expect(
      await screen.findByText(
        "The launch action could not be started. No configuration or output was exposed.",
      ),
    ).toBeInTheDocument()
    expect(screen.queryByText("launch failed")).toBeNull()
  })

  it("disables repository-dependent launch without a repository while URL and folder still launch", async () => {
    const user = userEvent.setup()
    const repositoryAction = launchAction({
      id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee1",
      name: "Repository tool",
      arguments: [{ kind: "repository_path" }],
    })
    const urlAction = launchAction({
      id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee2",
      name: "Project site",
      actionKind: "url",
      executablePath: null,
      url: "https://example.com",
    })
    const folderAction = launchAction({
      id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee3",
      name: "Project folder",
      actionKind: "folder",
      executablePath: null,
      folderPath: "C:\\Projects\\apollo",
    })
    const { store } = fakeLaunchStore([repositoryAction, urlAction, folderAction])
    renderSection(store, { repositoryAvailable: false })

    await screen.findByText("Repository tool")
    const repositoryLaunch = screen.getByRole("button", { name: "Launch Repository tool" })
    expect(repositoryLaunch).toBeDisabled()
    expect(
      screen.getAllByText(
        "This action needs the repository path token, but the project repository is not available. URL and folder actions still work without a repository.",
      ).length,
    ).toBe(1)

    await user.click(screen.getByRole("button", { name: "Launch Project site" }))
    const urlDialog = screen.getByRole("dialog", { name: 'Launch "Project site"?' })
    expect(within(urlDialog).getByText("https://example.com")).toBeInTheDocument()
    await user.click(within(urlDialog).getByRole("button", { name: "Launch" }))
    await waitFor(() => expect(store.execute).toHaveBeenCalledWith(urlAction.id))

    await user.click(screen.getByRole("button", { name: "Launch Project folder" }))
    const folderDialog = screen.getByRole("dialog", { name: 'Launch "Project folder"?' })
    await user.click(within(folderDialog).getByRole("button", { name: "Launch" }))
    await waitFor(() => expect(store.execute).toHaveBeenCalledWith(folderAction.id))
  })

  it("keeps archived projects read-only", async () => {
    const existing = launchAction()
    const { store } = fakeLaunchStore([existing])
    renderSection(store, { readOnly: true })

    expect(
      await screen.findByText(
        "This project is archived. Launch actions are read-only until the project is restored; nothing is deleted.",
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New launch action" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Edit Tool" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Delete Tool" })).toBeNull()
    expect(screen.getByRole("button", { name: "Launch Tool" })).toBeDisabled()
  })

  it("deletes only after confirmation", async () => {
    const user = userEvent.setup()
    const existing = launchAction()
    const { store, actions } = fakeLaunchStore([existing])
    renderSection(store)

    await screen.findByText("Tool")
    await user.click(screen.getByRole("button", { name: "Delete Tool" }))
    const dialog = screen.getByRole("dialog", { name: 'Delete "Tool"?' })
    expect(
      within(dialog).getByText(/No file, folder, URL, or external data is touched/),
    ).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Delete launch action" }))
    await waitFor(() => expect(store.delete).toHaveBeenCalledWith(existing.id))
    expect(
      await screen.findByText("Launch action deleted. Nothing outside Merlin was changed."),
    ).toBeInTheDocument()
    expect(actions()).toEqual([])
  })

  it("supports keyboard operation and accessible names", async () => {
    const user = userEvent.setup()
    const existing = launchAction()
    const { store } = fakeLaunchStore([existing])
    renderSection(store)

    const launch = await screen.findByRole("button", { name: "Launch Tool" })
    launch.focus()
    expect(launch).toHaveFocus()
    await user.keyboard("{Enter}")
    const dialog = screen.getByRole("dialog", { name: 'Launch "Tool"?' })
    expect(within(dialog).getByText("No arguments")).toBeInTheDocument()
    await user.keyboard("{Escape}")
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())

    const create = screen.getByRole("button", { name: "New launch action" })
    create.focus()
    await user.keyboard("{Enter}")
    expect(screen.getByRole("dialog", { name: "New launch action" })).toBeInTheDocument()
  })
})
