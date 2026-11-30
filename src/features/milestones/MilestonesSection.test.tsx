import { fireEvent, render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { createMilestoneStore } from "@/milestones/store"
import type { MilestoneStatus, MilestoneSummary } from "@/milestones/model"
import type { MilestoneStore } from "@/milestones/store"

import { MilestonesSection } from "./MilestonesSection"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"

function milestone(overrides: Partial<MilestoneSummary> = {}): MilestoneSummary {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    projectId: PROJECT_ID,
    title: "Launch",
    description: "",
    targetDate: "2026-12-15",
    status: "upcoming",
    createdAt: "2026-11-28T00:00:00Z",
    updatedAt: "2026-11-28T00:00:00Z",
    ...overrides,
  }
}

function fakeMilestoneStore(initial: MilestoneSummary[]) {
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
      const created = milestone({
        id: `bbbbbbbb-bbbb-4bbb-8bbb-${String(sequence).padStart(12, "0")}`,
        projectId,
        title,
        description,
        targetDate,
        status: "upcoming",
      })
      milestones = [...milestones, created]
      return created
    }),
    update: vi.fn(async (milestoneId, title, description, targetDate) => {
      const updated = { ...find(milestoneId), title, description, targetDate }
      milestones = milestones.map((entry) => (entry.id === milestoneId ? updated : entry))
      return updated
    }),
    setStatus: vi.fn(async (milestoneId, status: MilestoneStatus) => {
      const updated = { ...find(milestoneId), status }
      milestones = milestones.map((entry) => (entry.id === milestoneId ? updated : entry))
      return updated
    }),
  }
  return { store, milestones: () => milestones }
}

function renderPanel(
  store: MilestoneStore,
  overrides: Partial<{ readOnly: boolean; onChanged: () => void }> = {},
) {
  const onChanged = overrides.onChanged ?? vi.fn()
  render(
    <MilestonesSection
      store={store}
      projectId={PROJECT_ID}
      readOnly={overrides.readOnly ?? false}
      onChanged={onChanged}
    />,
  )
  return { onChanged }
}

describe("milestones section", () => {
  it("stays honestly unavailable in a browser without native storage", () => {
    renderPanel(createMilestoneStore())

    expect(
      screen.getByText(
        "Milestones are only available in the Merlin desktop application. No browser storage is used.",
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New milestone" })).toBeNull()
  })

  it("lists every status with distinct text labels and honest optional fields", async () => {
    const upcoming = milestone({
      id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      title: "Upcoming work",
      targetDate: "2026-12-15",
    })
    const completed = milestone({
      id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
      title: "Finished work",
      status: "completed",
      targetDate: null,
    })
    const cancelled = milestone({
      id: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
      title: "",
      status: "cancelled",
      targetDate: null,
    })
    const { store } = fakeMilestoneStore([upcoming, completed, cancelled])
    renderPanel(store)

    const upcomingList = await screen.findByRole("list", { name: "Upcoming milestones" })
    const completedList = screen.getByRole("list", { name: "Completed milestones" })
    const cancelledList = screen.getByRole("list", { name: "Cancelled milestones" })

    expect(
      within(upcomingList).getByText("Upcoming", { selector: ".merlin-milestone-status" }),
    ).toBeInTheDocument()
    expect(
      within(completedList).getByText("Completed", { selector: ".merlin-milestone-status" }),
    ).toBeInTheDocument()
    expect(
      within(cancelledList).getByText("Cancelled", { selector: ".merlin-milestone-status" }),
    ).toBeInTheDocument()
    expect(within(upcomingList).getByText("Target 2026-12-15")).toBeInTheDocument()
    expect(within(completedList).getByText("No target date")).toBeInTheDocument()
    expect(within(cancelledList).getByText("Untitled milestone")).toBeInTheDocument()
    expect(
      within(upcomingList).getByRole("combobox", { name: "Status for Upcoming work" }),
    ).toBeInTheDocument()
  })

  it("creates a milestone with optional title and target date and refreshes the list", async () => {
    const user = userEvent.setup()
    const { store } = fakeMilestoneStore([])
    const { onChanged } = renderPanel(store)

    expect(await screen.findByText("No milestones yet.")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "New milestone" }))
    const dialog = screen.getByRole("dialog", { name: "New milestone" })
    await user.type(
      within(dialog).getByRole("textbox", { name: "Description" }),
      "No title or date needed",
    )
    fireEvent.change(within(dialog).getByLabelText("Target date (optional)"), {
      target: { value: "2026-12-20" },
    })
    await user.click(within(dialog).getByRole("button", { name: "Save milestone" }))

    await waitFor(() =>
      expect(store.create).toHaveBeenCalledWith(
        PROJECT_ID,
        "",
        "No title or date needed",
        "2026-12-20",
      ),
    )
    expect(await screen.findByText("Untitled milestone")).toBeInTheDocument()
    expect(screen.getByText("Target 2026-12-20")).toBeInTheDocument()
    expect(onChanged).toHaveBeenCalledTimes(1)
    expect(store.list).toHaveBeenCalledTimes(2)
  })

  it("edits fields without changing the milestone status", async () => {
    const user = userEvent.setup()
    const existing = milestone({
      id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      title: "Launch",
      description: "Original",
      targetDate: "2026-12-15",
      status: "completed",
    })
    const { store } = fakeMilestoneStore([existing])
    const { onChanged } = renderPanel(store)

    await user.click(await screen.findByRole("button", { name: "Edit Launch" }))
    const dialog = screen.getByRole("dialog", { name: "Edit milestone" })
    const title = within(dialog).getByRole("textbox", { name: "Title (optional)" })
    await user.clear(title)
    const description = within(dialog).getByRole("textbox", { name: "Description" })
    await user.clear(description)
    await user.type(description, "Updated")
    fireEvent.change(within(dialog).getByLabelText("Target date (optional)"), {
      target: { value: "" },
    })
    await user.click(within(dialog).getByRole("button", { name: "Save milestone" }))

    await waitFor(() => expect(store.update).toHaveBeenCalledWith(existing.id, "", "Updated", null))
    expect(await screen.findByText("Untitled milestone")).toBeInTheDocument()
    expect(
      screen.getByText("Completed", { selector: ".merlin-milestone-status" }),
    ).toBeInTheDocument()
    expect(onChanged).toHaveBeenCalledTimes(1)
  })

  it("persists any status transition from the named status control", async () => {
    const user = userEvent.setup()
    const existing = milestone({ status: "upcoming" })
    const { store } = fakeMilestoneStore([existing])
    const { onChanged } = renderPanel(store)

    const status = await screen.findByRole("combobox", { name: "Status for Launch" })
    await user.selectOptions(status, "completed")
    await waitFor(() => expect(store.setStatus).toHaveBeenCalledWith(existing.id, "completed"))
    expect(
      await screen.findByText("Completed", { selector: ".merlin-milestone-status" }),
    ).toBeInTheDocument()

    const completedStatus = await screen.findByRole("combobox", { name: "Status for Launch" })
    await user.selectOptions(completedStatus, "cancelled")
    await waitFor(() => expect(store.setStatus).toHaveBeenLastCalledWith(existing.id, "cancelled"))
    expect(
      await screen.findByText("Cancelled", { selector: ".merlin-milestone-status" }),
    ).toBeInTheDocument()
    const cancelledStatus = await screen.findByRole("combobox", { name: "Status for Launch" })
    await user.selectOptions(cancelledStatus, "upcoming")
    await waitFor(() => expect(store.setStatus).toHaveBeenLastCalledWith(existing.id, "upcoming"))
    expect(onChanged).toHaveBeenCalledTimes(3)
  })

  it("keeps archived project milestones visible but read-only until restore", async () => {
    const store = fakeMilestoneStore([milestone({ title: "Preserved milestone" })])
    renderPanel(store.store, { readOnly: true })

    expect(await screen.findByText("Preserved milestone")).toBeInTheDocument()
    expect(
      screen.getByText(
        "This project is archived. Milestones are read-only until the project is restored; nothing is deleted.",
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New milestone" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Edit Preserved milestone" })).toBeNull()
    expect(screen.getByRole("combobox", { name: "Status for Preserved milestone" })).toBeDisabled()
  })

  it("shows honest loading, empty, and error states", async () => {
    let resolveList!: (value: MilestoneSummary[]) => void
    const pending = new Promise<MilestoneSummary[]>((resolve) => {
      resolveList = resolve
    })
    const loading = fakeMilestoneStore([])
    vi.mocked(loading.store.list).mockImplementationOnce(() => pending)
    const { unmount } = render(
      <MilestonesSection
        store={loading.store}
        projectId={PROJECT_ID}
        readOnly={false}
        onChanged={vi.fn()}
      />,
    )
    expect(screen.getByText("Loading milestones")).toBeInTheDocument()
    resolveList([milestone({ title: "Loaded later" })])
    expect(await screen.findByText("Loaded later")).toBeInTheDocument()
    unmount()

    const empty = fakeMilestoneStore([])
    renderPanel(empty.store)
    expect(await screen.findByText("No milestones yet.")).toBeInTheDocument()

    const failing = fakeMilestoneStore([])
    vi.mocked(failing.store.list).mockRejectedValueOnce(new Error("load failed"))
    renderPanel(failing.store)
    expect(await screen.findByText("Milestones could not be loaded.")).toBeInTheDocument()
  })

  it("opens the create form with the keyboard and exposes named controls", async () => {
    const user = userEvent.setup()
    const { store } = fakeMilestoneStore([])
    renderPanel(store)

    const button = await screen.findByRole("button", { name: "New milestone" })
    button.focus()
    expect(button).toHaveFocus()
    await user.keyboard("{Enter}")
    const dialog = await screen.findByRole("dialog", { name: "New milestone" })
    expect(within(dialog).getByRole("textbox", { name: "Title (optional)" })).toBeInTheDocument()
    expect(within(dialog).getByRole("textbox", { name: "Description" })).toBeInTheDocument()
    expect(within(dialog).getByLabelText("Target date (optional)")).toBeInTheDocument()
    expect(within(dialog).getByRole("button", { name: "Save milestone" })).toBeInTheDocument()
  })
})
