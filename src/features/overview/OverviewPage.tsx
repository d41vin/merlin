import { useEffect, useRef, useState, type ReactNode } from "react"

import { PAGE_HEADING_ID } from "@/components/shell/PageHeader"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { formatLocalDateLabel, localCalendarDate } from "@/overview/date"
import type { OverviewSnapshot, OverviewSummary } from "@/overview/model"
import { createOverviewStore, type OverviewStore } from "@/overview/store"
import { createTodoStore, type TodoStore } from "@/todos/store"

import { OVERVIEW_BROWSER_UNAVAILABLE_DESCRIPTION } from "./copy"

type LoadState = "loading" | "ready" | "error"

export function OverviewPage({
  store,
  todoStore,
  onCreateProject,
  onCreateResource,
}: {
  store?: OverviewStore
  todoStore?: TodoStore
  onCreateProject?: () => void
  onCreateResource?: () => void
} = {}) {
  const [overviewStore] = useState(() => store ?? createOverviewStore())
  if (overviewStore.kind === "browser-unavailable") {
    return <BrowserOverview />
  }
  return (
    <NativeOverviewPage
      overviewStore={overviewStore}
      todoStore={todoStore}
      onCreateProject={onCreateProject}
      onCreateResource={onCreateResource}
    />
  )
}

function BrowserOverview() {
  const today = localCalendarDate()
  return (
    <div className="merlin-shell-page merlin-overview-page">
      <OverviewHeader today={today} />
      <section className="merlin-surface" aria-label="Overview unavailable in the browser">
        <h2 className="merlin-section-title">Desktop only</h2>
        <p className="merlin-reading">{OVERVIEW_BROWSER_UNAVAILABLE_DESCRIPTION}</p>
      </section>
    </div>
  )
}

function OverviewHeader({ today, children }: { today: string; children?: ReactNode }) {
  return (
    <header className="merlin-overview-header">
      <div className="merlin-overview-heading">
        <h1 className="merlin-page-title" id={PAGE_HEADING_ID}>
          Overview
        </h1>
        <p className="merlin-overview-date">
          Today is <time dateTime={today}>{formatLocalDateLabel(today)}</time>
        </p>
      </div>
      {children}
    </header>
  )
}

function NativeOverviewPage({
  overviewStore,
  todoStore: providedTodoStore,
  onCreateProject,
  onCreateResource,
}: {
  overviewStore: OverviewStore
  todoStore?: TodoStore
  onCreateProject?: () => void
  onCreateResource?: () => void
}) {
  const [todoStore] = useState(() => providedTodoStore ?? createTodoStore())
  const [today, setToday] = useState(() => localCalendarDate())
  const todayRef = useRef(today)
  const [snapshot, setSnapshot] = useState<OverviewSnapshot | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [reloadToken, setReloadToken] = useState(0)
  const [statusMessage, setStatusMessage] = useState<string | null>(null)
  const [todoOpen, setTodoOpen] = useState(false)
  const todoTriggerRef = useRef<HTMLButtonElement | null>(null)

  useEffect(() => {
    function syncLocalDate() {
      if (document.visibilityState === "hidden") return
      const next = localCalendarDate()
      if (next === todayRef.current) return
      todayRef.current = next
      setToday(next)
    }

    window.addEventListener("focus", syncLocalDate)
    document.addEventListener("visibilitychange", syncLocalDate)
    return () => {
      window.removeEventListener("focus", syncLocalDate)
      document.removeEventListener("visibilitychange", syncLocalDate)
    }
  }, [])

  useEffect(() => {
    let active = true
    setLoadState("loading")
    overviewStore
      .load(today)
      .then((next) => {
        if (!active) return
        setSnapshot(next)
        setLoadState("ready")
      })
      .catch(() => {
        if (!active) return
        setSnapshot(null)
        setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [overviewStore, today, reloadToken])

  function reload() {
    setReloadToken((token) => token + 1)
  }

  function openTodoDialog(trigger: HTMLButtonElement) {
    todoTriggerRef.current = trigger
    setTodoOpen(true)
  }

  function handleTodoOpenChange(open: boolean) {
    setTodoOpen(open)
    if (!open) {
      window.requestAnimationFrame(() => todoTriggerRef.current?.focus())
    }
  }

  function handleTodoCreated() {
    setStatusMessage("Todo added.")
    reload()
  }

  const summary = snapshot?.summary ?? null
  const isEmpty =
    summary !== null && summary.activeProjectCount === 0 && summary.resourceCount === 0

  return (
    <div className="merlin-shell-page merlin-overview-page">
      <OverviewHeader today={today}>
        <QuickAddControls
          todoOpen={todoOpen}
          variant="header"
          onAddTodo={openTodoDialog}
          onCreateProject={onCreateProject}
          onCreateResource={onCreateResource}
        />
      </OverviewHeader>

      {statusMessage ? (
        <p className="merlin-status" data-kind="success" role="status">
          {statusMessage}
        </p>
      ) : null}

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading overview
        </p>
      ) : loadState === "error" ? (
        <section className="merlin-surface" aria-label="Overview load error">
          <p className="merlin-status" data-kind="error" role="alert">
            Overview could not be loaded.
          </p>
          <Button type="button" onClick={reload}>
            Retry
          </Button>
        </section>
      ) : summary ? (
        <>
          <OverviewFacts summary={summary} />
          {isEmpty ? (
            <OverviewStart
              todoOpen={todoOpen}
              onAddTodo={openTodoDialog}
              onCreateProject={onCreateProject}
              onCreateResource={onCreateResource}
            />
          ) : null}
        </>
      ) : null}

      <AddTodoDialog
        open={todoOpen}
        store={todoStore}
        onOpenChange={handleTodoOpenChange}
        onCreated={handleTodoCreated}
      />
    </div>
  )
}

function QuickAddControls({
  todoOpen,
  variant,
  onAddTodo,
  onCreateProject,
  onCreateResource,
}: {
  todoOpen: boolean
  variant: "header" | "start"
  onAddTodo: (trigger: HTMLButtonElement) => void
  onCreateProject?: () => void
  onCreateResource?: () => void
}) {
  const header = variant === "header"
  return (
    <div
      className="merlin-toolbar"
      role="group"
      aria-label={header ? "Quick add" : "Start actions"}
    >
      <Button
        type="button"
        variant={header ? "default" : "outline"}
        aria-haspopup="dialog"
        aria-expanded={todoOpen}
        onClick={(event) => onAddTodo(event.currentTarget)}
      >
        {header ? "Add todo" : "Add your first todo"}
      </Button>
      <Button type="button" variant="outline" onClick={() => onCreateProject?.()}>
        {header ? "New project" : "Create a project"}
      </Button>
      <Button type="button" variant="outline" onClick={() => onCreateResource?.()}>
        {header ? "New resource" : "Add a resource"}
      </Button>
    </div>
  )
}

function OverviewFacts({ summary }: { summary: OverviewSummary }) {
  return (
    <section className="merlin-overview-summary" aria-label="Overview summary">
      <dl className="merlin-overview-facts">
        <div className="merlin-overview-fact">
          <dt className="merlin-label">Active projects</dt>
          <dd className="merlin-overview-count">{summary.activeProjectCount}</dd>
        </div>
        <div className="merlin-overview-fact">
          <dt className="merlin-label">Non-archived resources</dt>
          <dd className="merlin-overview-count">{summary.resourceCount}</dd>
        </div>
        <div className="merlin-overview-fact">
          <dt className="merlin-label">Needs attention</dt>
          <dd className="merlin-overview-count">{summary.attentionCount}</dd>
        </div>
      </dl>
    </section>
  )
}

function OverviewStart({
  todoOpen,
  onAddTodo,
  onCreateProject,
  onCreateResource,
}: {
  todoOpen: boolean
  onAddTodo: (trigger: HTMLButtonElement) => void
  onCreateProject?: () => void
  onCreateResource?: () => void
}) {
  return (
    <section
      className="merlin-surface merlin-overview-start"
      aria-labelledby="overview-start-title"
    >
      <h2 className="merlin-section-title" id="overview-start-title">
        Start here
      </h2>
      <p className="merlin-reading">
        No active projects or non-archived resources yet. Add a standalone todo, or create your
        first project or resource.
      </p>
      <QuickAddControls
        todoOpen={todoOpen}
        variant="start"
        onAddTodo={onAddTodo}
        onCreateProject={onCreateProject}
        onCreateResource={onCreateResource}
      />
    </section>
  )
}

const TODO_FORM_ID = "overview-todo-form"

function AddTodoDialog({
  open,
  store,
  onOpenChange,
  onCreated,
}: {
  open: boolean
  store: TodoStore
  onOpenChange: (open: boolean) => void
  onCreated: () => void
}) {
  const [title, setTitle] = useState("")
  const [due, setDue] = useState("")
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const titleRef = useRef<HTMLInputElement | null>(null)

  function reset() {
    setTitle("")
    setDue("")
    setError(null)
    setBusy(false)
  }

  function handleOpenChange(next: boolean) {
    if (!next) reset()
    onOpenChange(next)
  }

  async function handleSubmit() {
    const trimmedTitle = title.trim()
    if (!trimmedTitle) {
      setError("Enter a todo title.")
      titleRef.current?.focus()
      return
    }
    setBusy(true)
    setError(null)
    try {
      await store.create(null, trimmedTitle, "", due.trim() || null)
      handleOpenChange(false)
      onCreated()
    } catch {
      setError("Todo could not be created. Check the title and due date.")
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={handleOpenChange}
      title="Add todo"
      description="Create a standalone todo. A title is required; a due date is optional."
      footer={
        <Button type="submit" form={TODO_FORM_ID} disabled={busy}>
          Add todo
        </Button>
      }
    >
      <form
        id={TODO_FORM_ID}
        className="merlin-control-stack"
        onSubmit={(event) => {
          event.preventDefault()
          void handleSubmit()
        }}
      >
        <div>
          <Label htmlFor="overview-todo-title">Title</Label>
          <Input
            id="overview-todo-title"
            ref={titleRef}
            value={title}
            autoComplete="off"
            onChange={(event) => {
              setTitle(event.target.value)
              setError(null)
            }}
          />
        </div>
        <div>
          <Label htmlFor="overview-todo-due">Due date (optional)</Label>
          <Input
            id="overview-todo-due"
            type="date"
            value={due}
            onChange={(event) => setDue(event.target.value)}
          />
        </div>
        {error ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {error}
          </p>
        ) : null}
      </form>
    </Dialog>
  )
}
