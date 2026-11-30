import { useEffect, useMemo, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import { isMarkdownFamily, type DocsFileSummary } from "@/docs/model"
import type { DocsStore } from "@/docs/store"
import type { ProjectSummary } from "@/projects/model"
import {
  TODO_STATUS_LABELS,
  TODO_STATUS_ORDER,
  groupTodos,
  type TodoDetail,
  type TodoStatus,
  type TodoSummary,
} from "@/todos/model"
import type { TodoStore } from "@/todos/store"

interface TodosPanelProps {
  store: TodoStore
  projectId: string | null
  projects: ProjectSummary[]
  docsStore: DocsStore
  readOnly: boolean
  readOnlyMessage?: string
  onOpenDoc(projectId: string, relativePath: string): void
}

type LoadState = "loading" | "ready" | "error"
type DetailState = "idle" | "loading" | "ready" | "error"
type LinkDocsState = "idle" | "loading" | "ready" | "error"
type FormMode = "create" | "edit" | null

function dueLabel(dueAt: string | null): string {
  return dueAt ? `Due ${dueAt}` : "No due date"
}

function completedLabel(completedAt: string | null): string | null {
  return completedAt ? `Completed ${completedAt.slice(0, 10)}` : null
}

export function TodosPanel(props: TodosPanelProps) {
  if (props.store.kind === "browser-unavailable") {
    return (
      <div className="merlin-todos" data-testid="todos-panel">
        <p className="merlin-status" data-kind="warning" role="status">
          Todos are only available in the Merlin desktop application. No browser storage is used.
        </p>
      </div>
    )
  }
  return <NativeTodosPanel {...props} />
}

function NativeTodosPanel({
  store,
  projectId,
  projects,
  docsStore,
  readOnly,
  readOnlyMessage,
  onOpenDoc,
}: TodosPanelProps) {
  const [todos, setTodos] = useState<TodoSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [reloadKey, setReloadKey] = useState(0)
  const [detailId, setDetailId] = useState<string | null>(null)
  const [detail, setDetail] = useState<TodoDetail | null>(null)
  const [detailState, setDetailState] = useState<DetailState>("idle")
  const [formMode, setFormMode] = useState<FormMode>(null)
  const [formTodo, setFormTodo] = useState<TodoDetail | null>(null)
  const [formTitle, setFormTitle] = useState("")
  const [formDue, setFormDue] = useState("")
  const [formScratchpad, setFormScratchpad] = useState("")
  const [formError, setFormError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [actionError, setActionError] = useState<string | null>(null)
  const [linkProjectId, setLinkProjectId] = useState("")
  const [linkDocs, setLinkDocs] = useState<DocsFileSummary[] | null>(null)
  const [linkDocsState, setLinkDocsState] = useState<LinkDocsState>("idle")
  const [linkPath, setLinkPath] = useState("")

  const effectiveLinkProjectId = projectId ?? (linkProjectId || null)
  const groups = useMemo(() => groupTodos(todos ?? []), [todos])
  const linkableProjects = useMemo(
    () =>
      projects.filter(
        (project) => project.docsRoot?.status === "active" && project.docsRoot.available === true,
      ),
    [projects],
  )

  useEffect(() => {
    let active = true
    setLoadState("loading")
    setTodos(null)
    store
      .list(projectId)
      .then((list) => {
        if (!active) return
        setTodos(list)
        setLoadState("ready")
      })
      .catch(() => {
        if (active) setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [store, projectId, reloadKey])

  useEffect(() => {
    setDetailId(null)
    setFormMode(null)
    setLinkProjectId("")
  }, [projectId])

  useEffect(() => {
    if (!detailId) {
      setDetail(null)
      setDetailState("idle")
      return
    }
    let active = true
    setDetailState("loading")
    setDetail(null)
    store
      .get(detailId)
      .then((next) => {
        if (!active) return
        setDetail(next)
        setDetailState("ready")
      })
      .catch(() => {
        if (active) setDetailState("error")
      })
    return () => {
      active = false
    }
  }, [store, detailId])

  useEffect(() => {
    if (!detailId || readOnly || !effectiveLinkProjectId) {
      setLinkDocs(null)
      setLinkDocsState("idle")
      setLinkPath("")
      return
    }
    let active = true
    setLinkDocsState("loading")
    setLinkDocs(null)
    setLinkPath("")
    docsStore
      .getManifest(effectiveLinkProjectId)
      .then((manifest) => {
        if (!active) return
        setLinkDocs(manifest.files.filter(isMarkdownFamily))
        setLinkDocsState("ready")
      })
      .catch(() => {
        if (active) setLinkDocsState("error")
      })
    return () => {
      active = false
    }
  }, [docsStore, detailId, readOnly, effectiveLinkProjectId])

  function refreshList() {
    setReloadKey((key) => key + 1)
  }

  function openCreateForm() {
    setFormMode("create")
    setFormTodo(null)
    setFormTitle("")
    setFormDue("")
    setFormScratchpad("")
    setFormError(null)
  }

  function openEditForm(todo: TodoDetail) {
    setDetailId(null)
    setFormMode("edit")
    setFormTodo(todo)
    setFormTitle(todo.title)
    setFormDue(todo.dueAt ?? "")
    setFormScratchpad(todo.description)
    setFormError(null)
  }

  async function startEdit(todoId: string) {
    if (detail?.id === todoId) {
      setDetailId(null)
      openEditForm(detail)
      return
    }
    setBusy(true)
    setActionError(null)
    try {
      const loaded = await store.get(todoId)
      setDetailId(null)
      openEditForm(loaded)
    } catch {
      setActionError("Todo could not be loaded for editing.")
    } finally {
      setBusy(false)
    }
  }

  async function handleSaveForm() {
    if (!formTitle.trim()) {
      setFormError("Enter a todo title.")
      return
    }
    setBusy(true)
    setFormError(null)
    setActionError(null)
    try {
      const dueAt = formDue.trim() ? formDue.trim() : null
      const saved =
        formMode === "create"
          ? await store.create(projectId, formTitle, formScratchpad, dueAt)
          : await store.update(formTodo?.id ?? "", formTitle, formScratchpad, dueAt)
      setFormMode(null)
      setDetailId(saved.id)
      setDetail(saved)
      setDetailState("ready")
      refreshList()
    } catch {
      setFormError("Todo could not be saved. Check the title and due date.")
    } finally {
      setBusy(false)
    }
  }

  async function changeStatus(todo: TodoSummary, status: TodoStatus) {
    if (todo.status === status) return
    setBusy(true)
    setActionError(null)
    try {
      const updated = await store.setStatus(todo.id, status)
      if (detail?.id === todo.id) setDetail(updated)
      refreshList()
    } catch {
      setActionError("Todo status could not be updated.")
    } finally {
      setBusy(false)
    }
  }

  function toggleDone(todo: TodoSummary) {
    void changeStatus(todo, todo.status === "done" ? "todo" : "done")
  }

  function openLinkedDoc(projectId: string, relativePath: string) {
    setDetailId(null)
    onOpenDoc(projectId, relativePath)
  }

  async function handleUnlink(linkId: string) {
    if (!detail) return
    setBusy(true)
    setActionError(null)
    try {
      const updated = await store.unlinkDoc(detail.id, linkId)
      setDetail(updated)
      refreshList()
    } catch {
      setActionError("The linked Doc could not be removed. The link was kept.")
    } finally {
      setBusy(false)
    }
  }

  async function handleAddLink() {
    if (!detail || !effectiveLinkProjectId || !linkPath) return
    setBusy(true)
    setActionError(null)
    try {
      const updated = await store.linkDoc(detail.id, effectiveLinkProjectId, linkPath)
      setDetail(updated)
      setLinkPath("")
      refreshList()
    } catch {
      setActionError("The Doc could not be linked. It must be present in the project manifest.")
    } finally {
      setBusy(false)
    }
  }

  const availableLinkDocs = (linkDocs ?? []).filter(
    (file) =>
      file.status === "present" &&
      !detail?.links.some(
        (link) =>
          link.projectId === effectiveLinkProjectId && link.relativePath === file.relativePath,
      ),
  )
  const archivedLinkProjectIds = new Set(
    projects.filter((project) => project.status === "archived").map((project) => project.id),
  )
  const hasMissingLinks = detail?.links.some((link) => !link.available) ?? false

  return (
    <div className="merlin-todos" data-testid="todos-panel">
      {readOnly && readOnlyMessage ? (
        <p className="merlin-status" data-kind="warning" role="status">
          {readOnlyMessage}
        </p>
      ) : null}
      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}

      <div className="merlin-todos-toolbar">
        <p className="merlin-metadata">
          {projectId
            ? "Todos belong to this project. Groups are ordered To do, In progress, Done."
            : "Standalone todos are not attached to any project."}
        </p>
        {!readOnly ? (
          <Button type="button" size="sm" onClick={openCreateForm}>
            New todo
          </Button>
        ) : null}
      </div>

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading todos
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Todos could not be loaded.
        </p>
      ) : todos && todos.length === 0 ? (
        <p className="merlin-metadata">
          {readOnly ? "No todos are recorded for this project." : "No todos yet."}
        </p>
      ) : (
        <div className="merlin-todo-groups">
          {groups.map((group) => (
            <div className="merlin-todo-group" key={group.status} data-status={group.status}>
              <h4 className="merlin-todo-group-title">
                {group.label}
                <span className="merlin-todo-count"> · {group.todos.length}</span>
              </h4>
              {group.todos.length === 0 ? (
                <p className="merlin-metadata">No {group.label.toLowerCase()} todos.</p>
              ) : (
                <ul className="merlin-todo-list" aria-label={`${group.label} todos`}>
                  {group.todos.map((todo) => {
                    const completed = completedLabel(todo.completedAt)
                    return (
                      <li className="merlin-todo-row" key={todo.id} data-status={todo.status}>
                        <Button
                          type="button"
                          variant="link"
                          className="merlin-todo-title"
                          onClick={() => setDetailId(todo.id)}
                        >
                          {todo.title}
                        </Button>
                        <span className="merlin-todo-due">{dueLabel(todo.dueAt)}</span>
                        {completed ? (
                          <span className="merlin-todo-completed">{completed}</span>
                        ) : null}
                        <div className="merlin-todo-actions">
                          <select
                            className="merlin-select merlin-todo-status"
                            aria-label={`Status for ${todo.title}`}
                            value={todo.status}
                            disabled={readOnly || busy}
                            onChange={(event) =>
                              void changeStatus(todo, event.target.value as TodoStatus)
                            }
                          >
                            {TODO_STATUS_ORDER.map((status) => (
                              <option key={status} value={status}>
                                {TODO_STATUS_LABELS[status]}
                              </option>
                            ))}
                          </select>
                          {!readOnly ? (
                            <>
                              <Button
                                type="button"
                                size="sm"
                                variant="outline"
                                onClick={() => toggleDone(todo)}
                                disabled={busy}
                                aria-label={
                                  todo.status === "done"
                                    ? `Reopen ${todo.title}`
                                    : `Complete ${todo.title}`
                                }
                              >
                                {todo.status === "done" ? "Reopen" : "Complete"}
                              </Button>
                              <Button
                                type="button"
                                size="sm"
                                variant="ghost"
                                onClick={() => void startEdit(todo.id)}
                                disabled={busy}
                                aria-label={`Edit ${todo.title}`}
                              >
                                Edit
                              </Button>
                            </>
                          ) : null}
                        </div>
                      </li>
                    )
                  })}
                </ul>
              )}
            </div>
          ))}
        </div>
      )}

      <Dialog
        open={formMode !== null}
        onOpenChange={(open) => {
          if (!open) {
            setFormMode(null)
            setFormError(null)
          }
        }}
        title={formMode === "edit" ? "Edit todo" : "New todo"}
        description={
          projectId
            ? "This todo belongs to the selected project."
            : "This standalone todo is not attached to any project."
        }
        footer={
          <Button type="button" onClick={() => void handleSaveForm()} disabled={busy}>
            Save todo
          </Button>
        }
      >
        <div>
          <Label htmlFor="todo-form-title">Title</Label>
          <Input
            id="todo-form-title"
            value={formTitle}
            onChange={(event) => setFormTitle(event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor="todo-form-due">Due date (optional)</Label>
          <Input
            id="todo-form-due"
            type="date"
            value={formDue}
            onChange={(event) => setFormDue(event.target.value)}
          />
        </div>
        <div>
          <Label htmlFor="todo-form-scratchpad">Scratchpad</Label>
          <Textarea
            id="todo-form-scratchpad"
            rows={6}
            value={formScratchpad}
            onChange={(event) => setFormScratchpad(event.target.value)}
          />
        </div>
        {formError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {formError}
          </p>
        ) : null}
      </Dialog>

      <Dialog
        open={detailId !== null}
        onOpenChange={(open) => {
          if (!open) {
            setDetailId(null)
            setActionError(null)
          }
        }}
        title="Todo details"
        description="Scratchpad notes and linked project Docs for this todo."
      >
        {detailState === "loading" ? (
          <p className="merlin-status" data-kind="pending" role="status">
            Loading todo details
          </p>
        ) : detailState === "error" ? (
          <p className="merlin-status" data-kind="error" role="alert">
            Todo details could not be loaded.
          </p>
        ) : detail ? (
          <>
            <h3 className="merlin-section-title">{detail.title}</h3>
            <dl className="merlin-todo-facts">
              <div>
                <dt>Status</dt>
                <dd>{TODO_STATUS_LABELS[detail.status]}</dd>
              </div>
              <div>
                <dt>Due</dt>
                <dd>{dueLabel(detail.dueAt)}</dd>
              </div>
              <div>
                <dt>Created</dt>
                <dd>{detail.createdAt}</dd>
              </div>
              {detail.completedAt ? (
                <div>
                  <dt>Completed</dt>
                  <dd>{detail.completedAt}</dd>
                </div>
              ) : null}
            </dl>

            <div>
              <h4 className="merlin-label">Scratchpad</h4>
              <p className="merlin-todo-scratchpad" aria-label={`Scratchpad for ${detail.title}`}>
                {detail.description || "No scratchpad notes."}
              </p>
              {!readOnly ? (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => openEditForm(detail)}
                >
                  Edit todo
                </Button>
              ) : null}
            </div>

            <div>
              <h4 className="merlin-label">Linked Docs</h4>
              {detail.links.length === 0 ? (
                <p className="merlin-metadata">No linked Docs.</p>
              ) : (
                <ul className="merlin-todo-links" aria-label="Linked Docs">
                  {detail.links.map((link) => {
                    const archivedTarget = archivedLinkProjectIds.has(link.projectId)
                    return (
                      <li
                        className="merlin-todo-link"
                        key={link.id}
                        data-state={link.available ? "available" : "unavailable"}
                      >
                        <div className="merlin-todo-link-copy">
                          <span className="merlin-todo-link-project">{link.projectName}</span>
                          <span className="merlin-todo-link-path">{link.relativePath}</span>
                          {!link.available ? (
                            <span className="merlin-status" data-kind="warning" role="status">
                              Not in the current Docs manifest
                            </span>
                          ) : null}
                          {link.available && archivedTarget ? (
                            <span className="merlin-status" data-kind="warning" role="status">
                              The project is archived. Restore it to open this Doc.
                            </span>
                          ) : null}
                        </div>
                        <div className="merlin-todo-actions">
                          <Button
                            type="button"
                            size="sm"
                            variant="outline"
                            disabled={!link.available || readOnly || archivedTarget || busy}
                            onClick={() => openLinkedDoc(link.projectId, link.relativePath)}
                            aria-label={`Open ${link.relativePath} in ${link.projectName}`}
                          >
                            Open
                          </Button>
                          {!readOnly ? (
                            <Button
                              type="button"
                              size="sm"
                              variant="ghost"
                              onClick={() => void handleUnlink(link.id)}
                              disabled={busy}
                              aria-label={`Remove link to ${link.relativePath} in ${link.projectName}`}
                            >
                              Remove
                            </Button>
                          ) : null}
                        </div>
                      </li>
                    )
                  })}
                </ul>
              )}
              {hasMissingLinks ? (
                <p className="merlin-status" data-kind="warning" role="status">
                  Some linked Docs are no longer in the current Docs manifest. The links are kept
                  and can be removed; missing does not mean deleted.
                </p>
              ) : null}

              {!readOnly ? (
                <div className="merlin-todo-link-add">
                  {projectId === null ? (
                    <div>
                      <Label htmlFor="todo-link-project">Link a project Doc</Label>
                      <select
                        id="todo-link-project"
                        className="merlin-select"
                        aria-label="Link project"
                        value={linkProjectId}
                        onChange={(event) => setLinkProjectId(event.target.value)}
                      >
                        <option value="">Choose a project</option>
                        {linkableProjects.map((project) => (
                          <option key={project.id} value={project.id}>
                            {project.name}
                            {project.status === "archived" ? " (archived)" : ""}
                          </option>
                        ))}
                      </select>
                      {linkableProjects.length === 0 ? (
                        <p className="merlin-metadata">
                          No project has an available Docs manifest to link.
                        </p>
                      ) : null}
                    </div>
                  ) : null}

                  {effectiveLinkProjectId ? (
                    linkDocsState === "loading" ? (
                      <p className="merlin-status" data-kind="pending" role="status">
                        Loading project Docs
                      </p>
                    ) : linkDocsState === "error" ? (
                      <p className="merlin-status" data-kind="error" role="alert">
                        Project Docs could not be loaded for linking.
                      </p>
                    ) : linkDocsState === "ready" && availableLinkDocs.length === 0 ? (
                      <p className="merlin-metadata">
                        No unlinked Markdown Docs are available in this project manifest.
                      </p>
                    ) : linkDocsState === "ready" ? (
                      <>
                        <div>
                          <Label htmlFor="todo-link-document">Document to link</Label>
                          <select
                            id="todo-link-document"
                            className="merlin-select"
                            aria-label="Document to link"
                            value={linkPath}
                            onChange={(event) => setLinkPath(event.target.value)}
                          >
                            <option value="">Choose a Doc</option>
                            {availableLinkDocs.map((file) => (
                              <option key={file.relativePath} value={file.relativePath}>
                                {file.relativePath}
                              </option>
                            ))}
                          </select>
                        </div>
                        <Button
                          type="button"
                          size="sm"
                          onClick={() => void handleAddLink()}
                          disabled={busy || !linkPath}
                        >
                          Add link
                        </Button>
                      </>
                    ) : null
                  ) : projectId === null ? (
                    <p className="merlin-metadata">
                      Choose a project to list its available Markdown Docs.
                    </p>
                  ) : null}
                </div>
              ) : (
                <p className="merlin-metadata">
                  This project is archived. Restore it to change linked Docs.
                </p>
              )}
            </div>
          </>
        ) : null}
      </Dialog>
    </div>
  )
}
