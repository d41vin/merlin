import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { afterEach, describe, expect, it, vi } from "vitest"

import type { ActivityEvent, ActivityRefreshResult } from "@/activity/model"
import type { ActivityStore } from "@/activity/store"

import { ActivityPanel } from "./ActivityPanel"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"

function activityEvent(overrides: Partial<ActivityEvent> = {}): ActivityEvent {
  return {
    id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    projectId: PROJECT_ID,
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

function result(overrides: Partial<ActivityRefreshResult> = {}): ActivityRefreshResult {
  return {
    gitStatus: "available",
    importedCount: 0,
    firstCommitAt: null,
    ...overrides,
  }
}

function fakeStore(
  events: ActivityEvent[] = [],
  refreshResult: ActivityRefreshResult = result(),
): ActivityStore {
  return {
    kind: "native",
    list: vi.fn(async () => events),
    refresh: vi.fn(async () => refreshResult),
  }
}

function panel(store: ActivityStore, projectId = PROJECT_ID, readOnly = false) {
  return <ActivityPanel store={store} projectId={projectId} readOnly={readOnly} />
}

afterEach(() => {
  vi.restoreAllMocks()
})

describe("activity panel", () => {
  it("labels Git and Merlin events as distinct text sources with chronological order", async () => {
    const store = fakeStore([
      activityEvent({
        id: "00000000-0000-4000-8000-000000000001",
        source: "git",
        eventType: "git_commit",
        summary: "Older commit",
        externalId: "0123456789abcdef0123456789abcdef01234567",
        occurredAt: "2026-11-28T09:00:00Z",
        createdAt: "2026-11-28T09:00:00Z",
        metadata: {},
      }),
      activityEvent({
        id: "00000000-0000-4000-8000-000000000003",
        source: "merlin",
        eventType: "todo_completed",
        summary: "Completed todo: Ship it",
        occurredAt: "2026-11-30T12:00:00Z",
        createdAt: "2026-11-30T12:00:00Z",
        metadata: { todoId: "33333333-3333-4333-8333-333333333333" },
      }),
      activityEvent({
        id: "00000000-0000-4000-8000-000000000002",
        summary: "Newer document change",
        occurredAt: "2026-11-30T11:00:00Z",
        createdAt: "2026-11-30T11:00:00Z",
      }),
    ])
    render(panel(store))

    const list = await screen.findByRole("list", { name: "Project activity events" })
    const items = within(list).getAllByRole("listitem")
    expect(items.map((item) => item.textContent)).toEqual([
      expect.stringContaining("Completed todo: Ship it"),
      expect.stringContaining("Newer document change"),
      expect.stringContaining("Older commit"),
    ])
    expect(within(list).getAllByText("Merlin")).toHaveLength(2)
    expect(within(list).getByText("Git")).toBeInTheDocument()
    expect(within(list).getByText("Todo completed")).toBeInTheDocument()
    expect(within(list).getByText("Commit")).toBeInTheDocument()
    expect(within(list).getByText("0123456")).toBeInTheDocument()

    const times = list.querySelectorAll("time")
    expect(times).toHaveLength(3)
    expect(times[0]).toHaveAttribute("datetime", "2026-11-30T12:00:00Z")
    expect(store.refresh).toHaveBeenCalledTimes(1)
  }, 30_000)

  it("refreshes once per non-archived project open and never polls", async () => {
    const setInterval = vi.spyOn(window, "setInterval")
    const store = fakeStore()
    const { rerender } = render(panel(store))
    await screen.findByText("No activity yet.")
    expect(store.refresh).toHaveBeenCalledTimes(1)

    rerender(panel(store))
    await Promise.resolve()
    expect(store.refresh).toHaveBeenCalledTimes(1)

    setInterval.mockClear()
    const otherProject = "22222222-2222-4222-8222-222222222222"
    rerender(panel(store, otherProject))
    await Promise.resolve()
    await Promise.resolve()
    expect(store.refresh).toHaveBeenCalledTimes(2)
    expect(store.refresh).toHaveBeenLastCalledWith(otherProject)
    expect(setInterval).not.toHaveBeenCalled()
  }, 30_000)

  it("supports an explicit keyboard-accessible refresh", async () => {
    const user = userEvent.setup()
    const store = fakeStore([], result({ importedCount: 2 }))
    render(panel(store))
    await screen.findByText("No activity yet.")

    const refresh = screen.getByRole("button", { name: "Refresh activity" })
    refresh.focus()
    expect(refresh).toHaveFocus()
    await user.keyboard("{Enter}")
    await waitFor(() => expect(store.refresh).toHaveBeenCalledTimes(2))
    await screen.findByText("Imported 2 new Git commits.")
  }, 30_000)

  it("shows the earliest Git commit without presenting it as project creation", async () => {
    const store = fakeStore([], result({ firstCommitAt: "2026-01-02T03:04:05Z" }))
    render(panel(store))

    expect(await screen.findByText("Earliest Git commit")).toBeInTheDocument()
    const firstCommit = screen.getByText("Earliest Git commit").parentElement
    expect(firstCommit?.querySelector("time")).toHaveAttribute("datetime", "2026-01-02T03:04:05Z")
    expect(screen.queryByText(/project creation/i)).toBeNull()
  }, 30_000)

  it("keeps prior events visible with an honest missing-Git warning", async () => {
    const store = fakeStore(
      [activityEvent({ summary: "Previously imported commit" })],
      result({ gitStatus: "unavailable" }),
    )
    render(panel(store))

    expect(await screen.findByText("Previously imported commit")).toBeInTheDocument()
    expect(screen.getByText(/Git activity is unavailable/)).toBeInTheDocument()
    expect(screen.getByText(/no new commits were fabricated/)).toBeInTheDocument()
    expect(screen.getByText(/Earliest Git commit/).parentElement).toHaveTextContent("unavailable")
  }, 30_000)

  it("keeps archived projects read-only without an automatic import", async () => {
    const store = fakeStore([activityEvent({ summary: "Previously imported event" })])
    render(panel(store, PROJECT_ID, true))

    expect(await screen.findByText("Previously imported event")).toBeInTheDocument()
    expect(store.refresh).not.toHaveBeenCalled()
    expect(screen.queryByRole("button", { name: "Refresh activity" })).toBeNull()
    expect(screen.getByText(/Activity stays visible and read-only/)).toBeInTheDocument()
    expect(screen.getByText(/archived read-only view/)).toBeInTheDocument()
  }, 30_000)

  it("shows loading, empty, and error states honestly", async () => {
    const pending = fakeStore()
    vi.mocked(pending.list).mockReturnValue(new Promise(() => {}))
    const { unmount } = render(panel(pending))
    expect(await screen.findByText("Loading activity")).toBeInTheDocument()
    unmount()

    const empty = fakeStore()
    render(panel(empty))
    expect(await screen.findByText("No activity yet.")).toBeInTheDocument()
  }, 30_000)

  it("surfaces a list failure without inventing events", async () => {
    const store = fakeStore()
    vi.mocked(store.list).mockRejectedValue(new Error("unavailable"))
    render(panel(store))
    expect(await screen.findByRole("alert")).toHaveTextContent("Activity could not be loaded.")
  }, 30_000)

  it("states that activity is unavailable outside the desktop application", () => {
    const store: ActivityStore = {
      kind: "browser-unavailable",
      list: vi.fn(),
      refresh: vi.fn(),
    }
    render(panel(store))
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Activity is only available in the Merlin desktop application.",
    )
    expect(store.list).not.toHaveBeenCalled()
  })
})
