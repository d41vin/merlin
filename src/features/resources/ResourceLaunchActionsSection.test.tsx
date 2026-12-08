import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { ResourceLaunchActionsSection } from "@/features/resources/ResourceLaunchActionsSection"
import type { LaunchActionSummary } from "@/launch-actions/model"

function launchAction(overrides: Partial<LaunchActionSummary> = {}): LaunchActionSummary {
  return {
    id: "launch-application",
    ownerType: "resource",
    ownerId: "resource-copilot",
    name: "Copilot CLI",
    actionKind: "application",
    enabled: true,
    executablePath: "C:\\Tools\\copilot.exe",
    arguments: [{ kind: "literal", value: "--interactive" }],
    workingDirectory: null,
    url: null,
    folderPath: null,
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function actions() {
  return {
    onCreate: vi.fn(async () => {}),
    onUpdate: vi.fn(async () => {}),
    onSetEnabled: vi.fn(async () => {}),
    onDelete: vi.fn(async () => {}),
    onExecute: vi.fn(async () => {}),
  }
}

function renderSection(
  list: LaunchActionSummary[],
  handlers = actions(),
  options: { busy?: boolean; editable?: boolean } = {},
) {
  return render(
    <ResourceLaunchActionsSection
      resourceName="GitHub Copilot"
      actions={list}
      busy={options.busy ?? false}
      editable={options.editable ?? true}
      onCreate={handlers.onCreate}
      onUpdate={handlers.onUpdate}
      onSetEnabled={handlers.onSetEnabled}
      onDelete={handlers.onDelete}
      onExecute={handlers.onExecute}
    />,
  )
}

describe("resource launch actions section", () => {
  it("shows an honest empty state and creates a typed URL action", async () => {
    const user = userEvent.setup()
    const handlers = actions()
    renderSection([], handlers)

    expect(screen.getByText(/No launch actions yet/)).toBeInTheDocument()
    expect(screen.getByText(/No enabled access route/)).toBeInTheDocument()

    await user.click(screen.getByRole("button", { name: "New launch action" }))
    const dialog = await screen.findByRole("dialog")
    await user.type(within(dialog).getByLabelText("Name"), "Docs")
    await user.selectOptions(within(dialog).getByLabelText("Action kind"), "url")
    await user.type(within(dialog).getByLabelText("URL"), "http://example.com")
    await user.click(within(dialog).getByRole("button", { name: "Save launch action" }))
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Enter an HTTPS URL")

    const url = within(dialog).getByLabelText("URL")
    await user.clear(url)
    await user.type(url, "https://example.com/docs")
    await user.click(within(dialog).getByRole("button", { name: "Save launch action" }))

    expect(handlers.onCreate).toHaveBeenCalledWith({
      name: "Docs",
      actionKind: "url",
      executablePath: null,
      arguments: [],
      workingDirectory: null,
      url: "https://example.com/docs",
      folderPath: null,
    })
    expect(await screen.findByText(/Launch action saved. It is enabled/)).toBeInTheDocument()
  })

  it("keeps the repository path token out of the resource argument editor", async () => {
    const user = userEvent.setup()
    renderSection([])

    await user.click(screen.getByRole("button", { name: "New launch action" }))
    const dialog = await screen.findByRole("dialog")
    expect(within(dialog).queryByText(/Repository path token/)).toBeNull()
    expect(within(dialog).getByText(/has no repository context/)).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Add argument" }))
    expect(within(dialog).getByLabelText("Argument 1")).toBeInTheDocument()
    expect(within(dialog).getByRole("button", { name: "Remove argument 1" })).toBeInTheDocument()
  })

  it("previews the executable and ordered arguments before executing", async () => {
    const user = userEvent.setup()
    const handlers = actions()
    renderSection([launchAction()], handlers)

    expect(screen.getByText("Enabled")).toBeInTheDocument()
    expect(screen.getByText("1 enabled access route of 1.")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Preview and launch Copilot CLI" }))

    const dialog = await screen.findByRole("dialog")
    expect(within(dialog).getByText("C:\\Tools\\copilot.exe")).toBeInTheDocument()
    expect(
      within(dialog).getByRole("list", { name: "Configured launch arguments" }),
    ).toHaveTextContent("--interactive")
    expect(within(dialog).getByText("Executable folder (default)")).toBeInTheDocument()

    await user.click(within(dialog).getByRole("button", { name: "Launch" }))
    expect(handlers.onExecute).toHaveBeenCalledWith("launch-application")
    expect(
      await screen.findByText(/Merlin did not record usage, activity, or a balance change/),
    ).toBeInTheDocument()
  })

  it("opens the launch preview from the keyboard and announces the route count", async () => {
    const user = userEvent.setup()
    const handlers = actions()
    renderSection([launchAction()], handlers)

    const launch = screen.getByRole("button", { name: "Preview and launch Copilot CLI" })
    launch.focus()
    expect(launch).toHaveFocus()
    await user.keyboard("{Enter}")

    const dialog = await screen.findByRole("dialog")
    expect(within(dialog).getByRole("button", { name: "Launch" })).toBeInTheDocument()
    await user.keyboard("{Escape}")
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(screen.getByTestId("resource-launch-route-count")).toHaveTextContent(
      "1 enabled access route of 1.",
    )
  })

  it("announces a content-free launch failure without exposing configuration", async () => {
    const user = userEvent.setup()
    const handlers = actions()
    handlers.onExecute.mockRejectedValueOnce(new Error("C:\\Tools\\secret.exe sk-live-value"))
    renderSection([launchAction()], handlers)

    await user.click(screen.getByRole("button", { name: "Preview and launch Copilot CLI" }))
    const dialog = await screen.findByRole("dialog")
    await user.click(within(dialog).getByRole("button", { name: "Launch" }))

    const alert = await screen.findByText(
      "The launch action could not be started. No configuration or output was exposed.",
    )
    expect(alert).toHaveClass("merlin-status")
    expect(alert.textContent).not.toContain("C:\\Tools")
    expect(alert.textContent).not.toContain("sk-live-value")
  })

  it("edits an existing action and preserves its enabled state", async () => {
    const user = userEvent.setup()
    const handlers = actions()
    renderSection([launchAction()], handlers)

    await user.click(screen.getByRole("button", { name: "Edit Copilot CLI" }))
    const dialog = await screen.findByRole("dialog")
    expect(within(dialog).getByLabelText("Name")).toHaveValue("Copilot CLI")
    expect(within(dialog).getByLabelText("Executable path")).toHaveValue("C:\\Tools\\copilot.exe")
    expect(within(dialog).getByLabelText("Argument 1")).toHaveValue("--interactive")

    const name = within(dialog).getByLabelText("Name")
    await user.clear(name)
    await user.type(name, "Copilot CLI updated")
    await user.click(within(dialog).getByRole("button", { name: "Save launch action" }))

    expect(handlers.onUpdate).toHaveBeenCalledWith(
      "launch-application",
      expect.objectContaining({ name: "Copilot CLI updated", actionKind: "application" }),
    )
    expect(await screen.findByText("Launch action saved.")).toBeInTheDocument()
  })

  it("toggles and deletes a configured route through labelled controls", async () => {
    const user = userEvent.setup()
    const handlers = actions()
    renderSection([launchAction()], handlers)

    await user.click(screen.getByRole("button", { name: "Disable Copilot CLI" }))
    expect(handlers.onSetEnabled).toHaveBeenCalledWith("launch-application", false)
    expect(
      await screen.findByText(/no longer supplies a declared access route/),
    ).toBeInTheDocument()

    await user.click(screen.getByRole("button", { name: "Delete Copilot CLI" }))
    const dialog = await screen.findByRole("dialog")
    await user.click(within(dialog).getByRole("button", { name: "Delete launch action" }))
    expect(handlers.onDelete).toHaveBeenCalledWith("launch-application")
    expect(await screen.findByText(/Launch action deleted/)).toBeInTheDocument()
  })

  it("is read-only for an archived resource and never executes a disabled action", () => {
    renderSection(
      [launchAction({ enabled: false }), launchAction({ id: "other", name: "Other" })],
      actions(),
      { editable: false },
    )

    expect(screen.getByText(/archived. Launch actions are read-only/)).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New launch action" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Edit Other" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Delete Other" })).toBeNull()
    expect(screen.getByRole("button", { name: "Preview and launch Other" })).toBeDisabled()
  })
})
