import { fireEvent, render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { afterEach, describe, expect, it, vi } from "vitest"

import { formatLocalDateLabel } from "@/overview/date"
import type { OverviewSnapshot } from "@/overview/model"
import type { OverviewStore } from "@/overview/store"
import type { TodoDetail } from "@/todos/model"
import type { TodoStore } from "@/todos/store"

import { OVERVIEW_BROWSER_UNAVAILABLE_DESCRIPTION } from "./copy"
import { OverviewPage } from "./OverviewPage"

function snapshot(overrides: Partial<OverviewSnapshot["summary"]> = {}): OverviewSnapshot {
  return {
    summary: {
      activeProjectCount: 3,
      resourceCount: 2,
      attentionCount: 1,
      ...overrides,
    },
  }
}

function todo(overrides: Partial<TodoDetail> = {}): TodoDetail {
  const timestamp = "2026-12-09T12:00:00Z"
  return {
    id: "todo-overview-1",
    projectId: null,
    title: "A todo",
    status: "todo",
    dueAt: null,
    createdAt: timestamp,
    updatedAt: timestamp,
    completedAt: null,
    description: "",
    links: [],
    ...overrides,
  }
}

function fakeTodoStore(create: TodoStore["create"]): TodoStore {
  const unsupported = async () => {
    throw new Error("not used by the Overview quick add")
  }
  return {
    kind: "native",
    list: vi.fn(async () => []),
    get: vi.fn(unsupported),
    create: vi.fn(create),
    update: vi.fn(unsupported),
    setStatus: vi.fn(unsupported),
    linkDoc: vi.fn(unsupported),
    unlinkDoc: vi.fn(unsupported),
  }
}

function renderPage({
  load = vi.fn(async () => snapshot()),
  create = vi.fn(async (_projectId, title, _description, dueAt) => todo({ title, dueAt })),
}: {
  load?: (today: string) => Promise<OverviewSnapshot>
  create?: TodoStore["create"]
} = {}) {
  const onCreateProject = vi.fn()
  const onCreateResource = vi.fn()
  render(
    <OverviewPage
      store={{ kind: "native", load }}
      todoStore={fakeTodoStore(create)}
      onCreateProject={onCreateProject}
      onCreateResource={onCreateResource}
    />,
  )
  return { load, create, onCreateProject, onCreateResource }
}

describe("overview page", () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it("renders the local date and the exact factual summary", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    vi.setSystemTime(new Date(2026, 11, 9, 9, 30))
    const { load } = renderPage()

    const summary = await screen.findByRole("region", { name: "Overview summary" })
    expect(within(summary).getByText("Active projects")).toBeInTheDocument()
    expect(within(summary).getByText("Non-archived resources")).toBeInTheDocument()
    expect(within(summary).getByText("Needs attention")).toBeInTheDocument()
    expect(within(summary).getByText("3")).toBeInTheDocument()
    expect(within(summary).getByText("2")).toBeInTheDocument()
    expect(within(summary).getByText("1")).toBeInTheDocument()

    const time = screen.getByText(formatLocalDateLabel("2026-12-09"))
    expect(time).toHaveAttribute("datetime", "2026-12-09")
    expect(screen.getByText(/Today is/)).toBeInTheDocument()
    expect(screen.queryByText(/not implemented/i)).toBeNull()
    expect(load).toHaveBeenCalledWith("2026-12-09")
    expect(screen.queryByRole("region", { name: "Start here" })).toBeNull()
  })

  it("shows a short loading status, a content-free error, and an explicit retry", async () => {
    const user = userEvent.setup()
    let rejectFirst: (error: Error) => void = () => {}
    const load = vi
      .fn<(today: string) => Promise<OverviewSnapshot>>()
      .mockImplementationOnce(
        () =>
          new Promise((_resolve, reject) => {
            rejectFirst = reject
          }),
      )
      .mockResolvedValueOnce(snapshot())

    renderPage({ load })

    expect(screen.getByRole("status").textContent).toBe("Loading overview")
    expect(screen.queryByText("Active projects")).toBeNull()

    rejectFirst(new Error("captured database canary"))
    const alert = await screen.findByRole("alert")
    expect(alert.textContent).toBe("Overview could not be loaded.")
    expect(document.body.textContent).not.toContain("captured database canary")
    expect(screen.queryByText("Active projects")).toBeNull()
    expect(screen.queryByText("0")).toBeNull()

    await user.click(screen.getByRole("button", { name: "Retry" }))
    expect(await screen.findByRole("region", { name: "Overview summary" })).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(2)
  })

  it("reloads once when a focus or visibility event reveals a new local date", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    vi.setSystemTime(new Date(2026, 11, 9, 23, 0))
    const { load } = renderPage()

    await screen.findByRole("region", { name: "Overview summary" })
    expect(load).toHaveBeenCalledTimes(1)
    expect(load).toHaveBeenLastCalledWith("2026-12-09")

    vi.setSystemTime(new Date(2026, 11, 10, 0, 1))
    fireEvent(window, new Event("focus"))
    await waitFor(() => expect(load).toHaveBeenCalledTimes(2))
    expect(load).toHaveBeenLastCalledWith("2026-12-10")
    expect(screen.getByText(formatLocalDateLabel("2026-12-10"))).toHaveAttribute(
      "datetime",
      "2026-12-10",
    )

    fireEvent(document, new Event("visibilitychange"))
    fireEvent(window, new Event("focus"))
    await Promise.resolve()
    expect(load).toHaveBeenCalledTimes(2)

    vi.advanceTimersByTime(60_000)
    await Promise.resolve()
    expect(load).toHaveBeenCalledTimes(2)
  })

  it("gives a browser preview an honest unavailable state instead of fabricated data", () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    vi.setSystemTime(new Date(2026, 11, 9, 9, 30))
    const load = vi.fn(async () => snapshot())
    const store: OverviewStore = { kind: "browser-unavailable", load }

    render(<OverviewPage store={store} />)

    expect(
      screen.getByText(OVERVIEW_BROWSER_UNAVAILABLE_DESCRIPTION, { exact: true }),
    ).toBeInTheDocument()
    expect(screen.getByText(formatLocalDateLabel("2026-12-09"))).toHaveAttribute(
      "datetime",
      "2026-12-09",
    )
    expect(screen.queryByText("Active projects")).toBeNull()
    expect(screen.queryByRole("button")).toBeNull()
    expect(screen.queryByText(/not implemented/i)).toBeNull()
    expect(load).not.toHaveBeenCalled()
  })

  it("keeps factual zeros and one compact start block when the database is empty", async () => {
    const user = userEvent.setup()
    const { onCreateProject, onCreateResource } = renderPage({
      load: vi.fn(async () =>
        snapshot({ activeProjectCount: 0, resourceCount: 0, attentionCount: 0 }),
      ),
    })

    const summary = await screen.findByRole("region", { name: "Overview summary" })
    expect(within(summary).getAllByText("0")).toHaveLength(3)
    const start = screen.getByRole("region", { name: "Start here" })
    expect(
      within(start).getByText(/No active projects or non-archived resources yet/),
    ).toBeInTheDocument()
    expect(within(start).getByRole("button", { name: "Add your first todo" })).toBeInTheDocument()
    expect(within(start).getByRole("button", { name: "Create a project" })).toBeInTheDocument()
    expect(within(start).getByRole("button", { name: "Add a resource" })).toBeInTheDocument()
    expect(screen.queryByRole("heading", { name: "Needs attention" })).toBeNull()
    expect(screen.queryByRole("heading", { name: "Active projects" })).toBeNull()
    expect(screen.queryByRole("heading", { name: "Ready to use" })).toBeNull()
    expect(screen.queryByRole("heading", { name: "Recent activity" })).toBeNull()
    expect(screen.queryByRole("heading", { name: "Coming up" })).toBeNull()
    expect(screen.getAllByRole("region")).toHaveLength(2)

    await user.click(within(start).getByRole("button", { name: "Create a project" }))
    expect(onCreateProject).toHaveBeenCalledTimes(1)
    await user.click(within(start).getByRole("button", { name: "Add a resource" }))
    expect(onCreateResource).toHaveBeenCalledTimes(1)
  })

  it("creates a standalone todo, reloads once, and returns focus to its trigger", async () => {
    const user = userEvent.setup()
    const { load, create } = renderPage()

    await screen.findByRole("region", { name: "Overview summary" })
    const trigger = screen.getByRole("button", { name: "Add todo" })
    expect(trigger).toHaveAttribute("aria-haspopup", "dialog")
    expect(trigger).toHaveAttribute("aria-expanded", "false")

    await user.click(trigger)
    const dialog = await screen.findByRole("dialog", { name: "Add todo" })
    expect(trigger).toHaveAttribute("aria-expanded", "true")
    await user.click(within(dialog).getByRole("button", { name: "Add todo" }))
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Enter a todo title.")
    expect(create).not.toHaveBeenCalled()

    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "Write the slice tests")
    await user.click(within(dialog).getByRole("button", { name: "Add todo" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(create).toHaveBeenCalledWith(null, "Write the slice tests", "", null)
    expect(await screen.findByText("Todo added.")).toBeInTheDocument()
    await waitFor(() => expect(load).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(trigger).toHaveFocus())
  })

  it("passes an optional due date through the existing todo command", async () => {
    const user = userEvent.setup()
    const create = vi.fn<TodoStore["create"]>(async () => {
      throw new Error("native date validation canary")
    })
    const { load } = renderPage({ create })

    await screen.findByRole("region", { name: "Overview summary" })
    await user.click(screen.getByRole("button", { name: "Add todo" }))
    const dialog = await screen.findByRole("dialog", { name: "Add todo" })
    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "Dated todo")
    fireEvent.change(within(dialog).getByLabelText("Due date (optional)"), {
      target: { value: "2026-12-15" },
    })
    await user.click(within(dialog).getByRole("button", { name: "Add todo" }))

    await waitFor(() => expect(create).toHaveBeenCalledWith(null, "Dated todo", "", "2026-12-15"))
    expect(within(dialog).getByRole("alert")).toHaveTextContent(
      "Todo could not be created. Check the title and due date.",
    )
    expect(document.body.textContent).not.toContain("native date validation canary")
    expect(dialog).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(1)

    await user.keyboard("{Escape}")
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
  })

  it("requests the canonical project and resource create surfaces without a second form", async () => {
    const user = userEvent.setup()
    const { onCreateProject, onCreateResource } = renderPage()

    await screen.findByRole("region", { name: "Overview summary" })
    await user.click(screen.getByRole("button", { name: "New project" }))
    expect(onCreateProject).toHaveBeenCalledTimes(1)
    await user.click(screen.getByRole("button", { name: "New resource" }))
    expect(onCreateResource).toHaveBeenCalledTimes(1)
    expect(screen.queryByRole("dialog")).toBeNull()
    expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull()
  })

  it("keeps quick-add controls in keyboard order with accessible names", async () => {
    const user = userEvent.setup()
    renderPage()

    await screen.findByRole("region", { name: "Overview summary" })
    const addTodo = screen.getByRole("button", { name: "Add todo" })
    const newProject = screen.getByRole("button", { name: "New project" })
    const newResource = screen.getByRole("button", { name: "New resource" })
    for (const button of [addTodo, newProject, newResource]) expect(button).toBeEnabled()

    await user.tab()
    expect(addTodo).toHaveFocus()
    await user.tab()
    expect(newProject).toHaveFocus()
    await user.tab()
    expect(newResource).toHaveFocus()
  })
})
