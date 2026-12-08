import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react"

import { UnavailableState } from "@/components/common/UnavailableState"
import { PageHeader } from "@/components/shell/PageHeader"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import { DocsWorkspace } from "@/features/docs/DocsWorkspace"
import { DocsEditor } from "@/features/docs/DocsEditor"
import { MilestonesSection } from "@/features/milestones/MilestonesSection"
import { LaunchActionsSection } from "@/features/launch-actions/LaunchActionsSection"
import { createActivityStore, type ActivityStore } from "@/activity/store"
import { createLaunchActionStore, type LaunchActionStore } from "@/launch-actions/store"
import {
  docsRootLabel,
  EDITABLE_PROJECT_STATUSES,
  PROJECT_STATUS_LABELS,
  type DocsRootDetection,
  type EditableProjectStatus,
  type ProjectSummary,
  type RepositoryReconnectComparison,
} from "@/projects/model"
import { PROJECTS_UNAVAILABLE_DESCRIPTION } from "@/projects/copy"
import {
  filterProjects,
  nextMilestoneLabel,
  PROJECT_LIST_FILTERS,
  PROJECT_LIST_FILTER_LABELS,
  repositoryStateLabel,
  type ProjectListFilter,
} from "@/projects/list"
import { createProjectStore, type ProjectStore } from "@/projects/store"
import { createDocsStore, type DocsStore } from "@/docs/store"
import { createLayoutStore, type LayoutStore } from "@/layout/store"
import { createMilestoneStore, type MilestoneStore } from "@/milestones/store"
import { ProjectWorkbench } from "@/features/projects/ProjectWorkbench"
import { TodosPanel } from "@/features/todos/TodosPanel"
import {
  createResourceAllocationStore,
  type ResourceAllocationStore,
} from "@/resources/allocation-store"
import { createResourceStore, type ResourceStore } from "@/resources/store"
import { createTodoStore, type TodoStore } from "@/todos/store"

type DocsDialog = "confirm" | "create" | "choose" | null

type DocsView =
  | { kind: "workbench" }
  | { kind: "workspace"; projectId: string }
  | { kind: "editor"; projectId: string; relativePath: string }

type DocsEditorOrigin = "workbench" | "workspace"

const NOOP_OPEN_RESOURCE = () => {}

export function ProjectsPage({
  store,
  docsStore,
  layoutStore,
  todoStore,
  milestoneStore,
  activityStore,
  launchStore,
  resourceStore,
  allocationStore,
  onOpenResource,
  requestedCreateIntent = false,
  onCreateIntentHandled,
}: {
  store?: ProjectStore
  docsStore?: DocsStore
  layoutStore?: LayoutStore
  todoStore?: TodoStore
  milestoneStore?: MilestoneStore
  activityStore?: ActivityStore
  launchStore?: LaunchActionStore
  resourceStore?: ResourceStore
  allocationStore?: ResourceAllocationStore
  onOpenResource?: (resourceId: string) => void
  requestedCreateIntent?: boolean
  onCreateIntentHandled?: () => void
} = {}) {
  const [projectStore] = useState(() => store ?? createProjectStore())
  if (projectStore.kind === "browser-unavailable") {
    return (
      <div className="merlin-shell-page">
        <PageHeader title="Projects" />
        <UnavailableState description={PROJECTS_UNAVAILABLE_DESCRIPTION} />
      </div>
    )
  }
  return (
    <NativeProjectsPage
      store={projectStore}
      docsStore={docsStore}
      layoutStore={layoutStore}
      todoStore={todoStore}
      milestoneStore={milestoneStore}
      activityStore={activityStore}
      launchStore={launchStore}
      resourceStore={resourceStore}
      allocationStore={allocationStore}
      onOpenResource={onOpenResource}
      requestedCreateIntent={requestedCreateIntent}
      onCreateIntentHandled={onCreateIntentHandled}
    />
  )
}

function NativeProjectsPage({
  store,
  docsStore,
  layoutStore: providedLayoutStore,
  todoStore: providedTodoStore,
  milestoneStore: providedMilestoneStore,
  activityStore: providedActivityStore,
  launchStore: providedLaunchStore,
  resourceStore: providedResourceStore,
  allocationStore: providedAllocationStore,
  onOpenResource,
  requestedCreateIntent,
  onCreateIntentHandled,
}: {
  store: ProjectStore
  docsStore?: DocsStore
  layoutStore?: LayoutStore
  todoStore?: TodoStore
  milestoneStore?: MilestoneStore
  activityStore?: ActivityStore
  launchStore?: LaunchActionStore
  resourceStore?: ResourceStore
  allocationStore?: ResourceAllocationStore
  onOpenResource?: (resourceId: string) => void
  requestedCreateIntent: boolean
  onCreateIntentHandled?: () => void
}) {
  const [docs] = useState(() => docsStore ?? createDocsStore())
  const [layoutStore] = useState(() => providedLayoutStore ?? createLayoutStore())
  const [todosStore] = useState(() => providedTodoStore ?? createTodoStore())
  const [milestonesStore] = useState(() => providedMilestoneStore ?? createMilestoneStore())
  const [activityStore] = useState(() => providedActivityStore ?? createActivityStore())
  const [launchStore] = useState(() => providedLaunchStore ?? createLaunchActionStore())
  const [resourceStore] = useState(() => providedResourceStore ?? createResourceStore())
  const [allocationStore] = useState(
    () => providedAllocationStore ?? createResourceAllocationStore(),
  )
  const [projects, setProjects] = useState<ProjectSummary[] | null>(null)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [query, setQuery] = useState("")
  const [statusFilter, setStatusFilter] = useState<ProjectListFilter>("current")
  const [focusedRowId, setFocusedRowId] = useState<string | null>(null)
  const rowRefs = useRef(new Map<string, HTMLTableRowElement>())
  const [detection, setDetection] = useState<DocsRootDetection | null>(null)
  const [loadFailed, setLoadFailed] = useState(false)
  const [busy, setBusy] = useState(false)
  const [statusMessage, setStatusMessage] = useState<string | null>(null)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [createOpen, setCreateOpen] = useState(false)
  const [newName, setNewName] = useState("")
  const [newDescription, setNewDescription] = useState("")
  const [createError, setCreateError] = useState<string | null>(null)
  const [editName, setEditName] = useState("")
  const [editDescription, setEditDescription] = useState("")
  const [editStatus, setEditStatus] = useState<EditableProjectStatus>("planned")
  const [editError, setEditError] = useState<string | null>(null)
  const [urlValue, setUrlValue] = useState("")
  const [urlError, setUrlError] = useState<string | null>(null)
  const [archiveOpen, setArchiveOpen] = useState(false)
  const [archiveReason, setArchiveReason] = useState("")
  const [archiveError, setArchiveError] = useState<string | null>(null)
  const draftProjectId = useRef<string | null>(null)
  const [connectOpen, setConnectOpen] = useState(false)
  const [repositoryPath, setRepositoryPath] = useState("")
  const [remoteIdentity, setRemoteIdentity] = useState("")
  const [connectError, setConnectError] = useState<string | null>(null)
  const [reconnect, setReconnect] = useState<{
    id: string
    name: string
    comparison: RepositoryReconnectComparison
  } | null>(null)
  const [docsDialog, setDocsDialog] = useState<DocsDialog>(null)
  const [choosePath, setChoosePath] = useState("")
  const [docsError, setDocsError] = useState<string | null>(null)
  const [docsRevision, setDocsRevision] = useState(0)
  const [docsView, setDocsView] = useState<DocsView>({ kind: "workbench" })
  const [docsFocusRequest, setDocsFocusRequest] = useState<{
    path: string | null
    nonce: number
  } | null>(null)
  const docsFocusNonce = useRef(0)
  const docsEditorOrigin = useRef<DocsEditorOrigin>("workbench")
  const [workspaceFocusNonce, setWorkspaceFocusNonce] = useState(0)
  const [detailsOpen, setDetailsOpen] = useState(true)
  const detailsRef = useRef<HTMLElement | null>(null)

  useEffect(() => {
    if (!requestedCreateIntent) return
    setCreateOpen(true)
    onCreateIntentHandled?.()
  }, [requestedCreateIntent, onCreateIntentHandled])

  const selected = projects?.find((project) => project.id === selectedId) ?? null
  const docsViewProjectId = docsView.kind === "workbench" ? null : docsView.projectId
  const docsViewProject = projects?.find((project) => project.id === docsViewProjectId) ?? null
  const visibleProjects = useMemo(
    () => filterProjects(projects ?? [], query, statusFilter),
    [projects, query, statusFilter],
  )
  const activeRowId = visibleProjects.some((project) => project.id === focusedRowId)
    ? focusedRowId
    : visibleProjects.some((project) => project.id === selectedId)
      ? selectedId
      : (visibleProjects[0]?.id ?? null)
  const selectedRepositoryPath = selected?.repository?.path ?? null
  const activeDocsRoot =
    selected?.docsRoot?.status === "active" && selected.docsRoot.available === true

  function toggleDetails() {
    setDetailsOpen((open) => !open)
  }

  function openDetails() {
    setDetailsOpen(true)
    window.requestAnimationFrame(() => {
      const element = detailsRef.current
      if (!element) return
      element.scrollIntoView({ block: "start" })
      element.focus()
    })
  }

  function requestDocsFocus(path: string | null) {
    docsFocusNonce.current += 1
    setDocsFocusRequest({ path, nonce: docsFocusNonce.current })
  }

  function openDocFromWorkbench(projectId: string, relativePath: string, origin: DocsEditorOrigin) {
    docsEditorOrigin.current = origin
    setDocsView({ kind: "editor", projectId, relativePath })
  }

  function openDocsWorkspace(projectId: string) {
    setDocsView({ kind: "workspace", projectId })
    setWorkspaceFocusNonce((nonce) => nonce + 1)
  }

  function closeDocsEditor() {
    const origin = docsEditorOrigin.current
    if (docsView.kind !== "editor") return
    const { projectId, relativePath } = docsView
    setDocsRevision((revision) => revision + 1)
    if (origin === "workspace") {
      setDocsView({ kind: "workspace", projectId })
      setWorkspaceFocusNonce((nonce) => nonce + 1)
      return
    }
    setDocsView({ kind: "workbench" })
    setSelectedId(projectId)
    requestDocsFocus(relativePath)
  }

  function backToWorkbench() {
    setDocsView({ kind: "workbench" })
    requestDocsFocus(null)
  }

  function openLinkedDoc(projectId: string, relativePath: string) {
    const target = projects?.find((project) => project.id === projectId)
    setStatusMessage(null)
    setErrorMessage(null)
    if (!target) {
      setErrorMessage("The linked project is no longer available.")
      return
    }
    if (target.status === "archived") {
      setStatusMessage("Restore the archived project to open its linked Docs.")
      return
    }
    const root = target.docsRoot
    if (!root || root.status !== "active" || !root.available) {
      setErrorMessage(
        "The linked Doc's Docs root is unavailable. Merlin did not open or change anything.",
      )
      return
    }
    setSelectedId(projectId)
    setDetailsOpen(false)
    openDocFromWorkbench(projectId, relativePath, "workbench")
  }

  useEffect(() => {
    if (!selected) {
      draftProjectId.current = null
      return
    }
    if (draftProjectId.current === selected.id) {
      return
    }
    draftProjectId.current = selected.id
    setEditName(selected.name)
    setEditDescription(selected.description)
    setEditStatus(selected.status === "archived" ? "planned" : selected.status)
    setEditError(null)
    setUrlValue(selected.chatgptProjectUrl ?? "")
    setUrlError(null)
    setArchiveReason("")
    setArchiveError(null)
  }, [selected])

  useEffect(() => {
    if (docs.kind !== "native" || !selectedId || !activeDocsRoot) {
      void docs.stopWatcher()
      return
    }
    void docs.startWatcher(selectedId).catch(() => {})
    return () => {
      void docs.stopWatcher()
    }
  }, [docs, selectedId, activeDocsRoot])

  useEffect(() => {
    let active = true
    store
      .list()
      .then((list) => {
        if (!active) return
        setProjects(list)
        setSelectedId(
          (current) => current ?? list.find((project) => project.status !== "archived")?.id ?? null,
        )
      })
      .catch(() => {
        if (active) setLoadFailed(true)
      })
    return () => {
      active = false
    }
  }, [store])

  useEffect(() => {
    if (!selectedId || !selectedRepositoryPath) {
      setDetection(null)
      return
    }
    let active = true
    store
      .detectDocsRoot(selectedId)
      .then((next) => {
        if (active) setDetection(next)
      })
      .catch(() => {
        if (active) setDetection(null)
      })
    return () => {
      active = false
    }
  }, [store, selectedId, selectedRepositoryPath])

  async function reloadProjects(preferredId?: string) {
    const list = await store.list()
    setProjects(list)
    setSelectedId((current) => preferredId ?? current ?? list[0]?.id ?? null)
    return list
  }
  async function loadDetection(project: ProjectSummary) {
    if (!project.repository) {
      setDetection(null)
      return
    }
    try {
      setDetection(await store.detectDocsRoot(project.id))
    } catch {
      setDetection(null)
    }
  }

  function applyProjectToDrafts(project: ProjectSummary) {
    setEditName(project.name)
    setEditDescription(project.description)
    setEditStatus(project.status === "archived" ? "planned" : project.status)
    setUrlValue(project.chatgptProjectUrl ?? "")
  }

  async function handleUpdateProject() {
    if (!selected) return
    if (!editName.trim()) {
      setEditError("Enter a project name.")
      return
    }
    setBusy(true)
    setEditError(null)
    setStatusMessage(null)
    setErrorMessage(null)
    try {
      const updated = await store.update(selected.id, editName, editDescription, editStatus)
      const list = await reloadProjects(updated.id)
      applyProjectToDrafts(list.find((project) => project.id === updated.id) ?? updated)
      setStatusMessage("Project updated.")
    } catch {
      setEditError("Project could not be updated. Check the name, status, and try again.")
    } finally {
      setBusy(false)
    }
  }

  async function handleSaveChatgptUrl() {
    if (!selected) return
    const trimmed = urlValue.trim()
    if (trimmed && !/^https:\/\//i.test(trimmed)) {
      setUrlError("Enter an HTTPS URL.")
      return
    }
    setBusy(true)
    setUrlError(null)
    setStatusMessage(null)
    setErrorMessage(null)
    try {
      const updated = await store.setChatgptUrl(selected.id, trimmed || null)
      const list = await reloadProjects(updated.id)
      const refreshed = list.find((project) => project.id === updated.id) ?? updated
      setUrlValue(refreshed.chatgptProjectUrl ?? "")
      setStatusMessage(
        refreshed.chatgptProjectUrl ? "ChatGPT project URL saved." : "ChatGPT project URL cleared.",
      )
    } catch {
      setUrlError("ChatGPT project URL must be a valid HTTPS URL.")
    } finally {
      setBusy(false)
    }
  }

  async function handleOpenChatgptProject() {
    if (!selected) return
    setBusy(true)
    setUrlError(null)
    setErrorMessage(null)
    setStatusMessage(null)
    try {
      await launchStore.openChatgptProject(selected.id)
      setStatusMessage("ChatGPT project opened in the system browser.")
    } catch {
      setUrlError(
        "The ChatGPT project URL could not be opened. Merlin did not expose the stored value.",
      )
    } finally {
      setBusy(false)
    }
  }

  async function handleArchiveProject() {
    if (!selected) return
    setBusy(true)
    setArchiveError(null)
    setErrorMessage(null)
    setStatusMessage(null)
    try {
      const updated = await store.archive(selected.id, archiveReason.trim() || null)
      const list = await reloadProjects(updated.id)
      applyProjectToDrafts(list.find((project) => project.id === updated.id) ?? updated)
      setArchiveOpen(false)
      setArchiveReason("")
      setStatusMessage("Project archived.")
    } catch {
      setArchiveError("Project could not be archived. Try again.")
    } finally {
      setBusy(false)
    }
  }

  async function handleRestoreProject() {
    if (!selected) return
    setBusy(true)
    setEditError(null)
    setErrorMessage(null)
    setStatusMessage(null)
    try {
      const updated = await store.restore(selected.id)
      const list = await reloadProjects(updated.id)
      applyProjectToDrafts(list.find((project) => project.id === updated.id) ?? updated)
      setStatusMessage(`Project restored to ${PROJECT_STATUS_LABELS[updated.status]}.`)
    } catch {
      setEditError("Project could not be restored. Try again.")
    } finally {
      setBusy(false)
    }
  }

  function handleProjectRowKeyDown(event: KeyboardEvent<HTMLTableRowElement>, index: number) {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault()
      setSelectedId(visibleProjects[index].id)
      return
    }

    let nextIndex: number | null = null
    if (event.key === "ArrowDown") {
      nextIndex = Math.min(index + 1, visibleProjects.length - 1)
    } else if (event.key === "ArrowUp") {
      nextIndex = Math.max(index - 1, 0)
    } else if (event.key === "Home") {
      nextIndex = 0
    } else if (event.key === "End") {
      nextIndex = visibleProjects.length - 1
    }
    if (nextIndex === null) return
    event.preventDefault()
    const next = visibleProjects[nextIndex]
    if (!next) return
    setFocusedRowId(next.id)
    rowRefs.current.get(next.id)?.focus()
  }

  async function handleCreateProject() {
    if (!newName.trim()) {
      setCreateError("Enter a project name.")
      return
    }
    setBusy(true)
    setCreateError(null)
    setStatusMessage(null)
    setErrorMessage(null)
    try {
      const created = await store.create(newName, newDescription)
      await reloadProjects(created.id)
      setCreateOpen(false)
      setNewName("")
      setNewDescription("")
      setStatusMessage("Project created.")
      await loadDetection(created)
    } catch {
      setCreateError("Project could not be created. Check the name and try again.")
    } finally {
      setBusy(false)
    }
  }

  async function handleConnectRepository() {
    if (!selected) return
    if (!repositoryPath.trim()) {
      setConnectError("Enter the repository folder path.")
      return
    }
    setBusy(true)
    setConnectError(null)
    setReconnect(null)
    setStatusMessage(null)
    setErrorMessage(null)
    try {
      const outcome = await store.connectRepository(
        selected.id,
        repositoryPath,
        remoteIdentity.trim() || null,
      )
      if (outcome.status === "alreadyConnected") {
        setReconnect({
          id: outcome.existingProjectId,
          name: outcome.existingProjectName,
          comparison: outcome.comparison,
        })
        return
      }
      const list = await reloadProjects(outcome.project.id)
      setConnectOpen(false)
      setRepositoryPath("")
      setRemoteIdentity("")
      setStatusMessage("Repository connected.")
      const updated = list.find((project) => project.id === outcome.project.id)
      if (updated) await loadDetection(updated)
    } catch {
      setConnectError("Repository could not be connected. Use an existing local folder path.")
    } finally {
      setBusy(false)
    }
  }

  function handleOpenExistingProject() {
    if (!reconnect) return
    setSelectedId(reconnect.id)
    setConnectOpen(false)
    setReconnect(null)
    setStatusMessage(`Opened ${reconnect.name}.`)
  }

  async function runDocsAction(
    action: (projectId: string) => Promise<ProjectSummary>,
    successMessage: string,
    failureMessage: string,
  ) {
    if (!selected) return
    setBusy(true)
    setDocsError(null)
    setErrorMessage(null)
    setStatusMessage(null)
    try {
      const updated = await action(selected.id)
      const list = await reloadProjects(updated.id)
      setDocsDialog(null)
      setChoosePath("")
      setStatusMessage(successMessage)
      const refreshed = list.find((project) => project.id === updated.id)
      if (refreshed) await loadDetection(refreshed)
    } catch {
      setDocsError(failureMessage)
      setErrorMessage(failureMessage)
    } finally {
      setBusy(false)
    }
  }

  function handleChooseDocsRoot() {
    if (!choosePath.trim()) {
      setDocsError("Enter a folder path relative to the repository.")
      return
    }
    void runDocsAction(
      (projectId) => store.confirmDocsRoot(projectId, choosePath),
      "Docs root confirmed.",
      "Docs root could not be confirmed. It must be an existing folder inside the repository.",
    )
  }

  const docsRoot = selected?.docsRoot ?? null
  const repository = selected?.repository ?? null
  const repositoryDocsConfigured =
    docsRoot?.kind === "repository" && docsRoot.status === "active" && docsRoot.available
  const canConfigureDocs = repository?.available && !repositoryDocsConfigured
  const projectsHeader = (
    <PageHeader
      title="Projects"
      description="Search and manage projects, their status, archive state, and the Docs root Merlin uses for each project."
    />
  )

  if (docsView.kind === "editor") {
    return (
      <div className="merlin-shell-page merlin-projects-page">
        {projectsHeader}
        <div className="merlin-docs-fullview" data-testid="docs-editor-view">
          <DocsEditor
            key={`${docsView.projectId}:${docsView.relativePath}`}
            projectId={docsView.projectId}
            relativePath={docsView.relativePath}
            store={docs}
            onClose={closeDocsEditor}
            closeLabel="Back to workbench"
          />
        </div>
      </div>
    )
  }

  if (docsView.kind === "workspace") {
    return (
      <div className="merlin-shell-page merlin-projects-page">
        {projectsHeader}
        {docsViewProject ? (
          <DocsWorkspace
            project={docsViewProject}
            store={docs}
            revision={docsRevision}
            focusNonce={workspaceFocusNonce}
            onBack={backToWorkbench}
            onEdit={(relativePath) =>
              openDocFromWorkbench(docsViewProject.id, relativePath, "workspace")
            }
            onSynced={() => setDocsRevision((revision) => revision + 1)}
          />
        ) : (
          <section className="merlin-surface" aria-label="Docs view unavailable">
            <p className="merlin-status" data-kind="warning" role="status">
              The selected project is no longer available. Merlin did not open or change any file.
            </p>
            <Button type="button" variant="outline" onClick={backToWorkbench}>
              Back to workbench
            </Button>
          </section>
        )}
      </div>
    )
  }

  return (
    <div className="merlin-shell-page merlin-projects-page">
      {projectsHeader}

      <div className="merlin-projects-toolbar">
        <Dialog
          open={createOpen}
          onOpenChange={(open) => {
            setCreateOpen(open)
            if (!open) {
              setCreateError(null)
              onCreateIntentHandled?.()
            }
          }}
          trigger={<Button type="button">New project</Button>}
          title="New project"
          description="Register a project in Merlin. A repository is optional and can be connected later."
          footer={
            <Button type="button" onClick={() => void handleCreateProject()} disabled={busy}>
              Create project
            </Button>
          }
        >
          <div>
            <Label htmlFor="new-project-name">Name</Label>
            <Input
              id="new-project-name"
              value={newName}
              onChange={(event) => setNewName(event.target.value)}
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor="new-project-description">Description</Label>
            <Textarea
              id="new-project-description"
              rows={3}
              value={newDescription}
              onChange={(event) => setNewDescription(event.target.value)}
            />
          </div>
          {createError ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {createError}
            </p>
          ) : null}
        </Dialog>
      </div>

      {statusMessage ? (
        <p className="merlin-status" data-kind="success" role="status">
          {statusMessage}
        </p>
      ) : null}
      {errorMessage ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {errorMessage}
        </p>
      ) : null}

      {loadFailed ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Projects could not be loaded.
        </p>
      ) : projects === null ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading projects
        </p>
      ) : (
        <div className="merlin-projects-layout">
          <section className="merlin-surface" aria-label="Project list">
            {projects.length === 0 ? (
              <p className="merlin-reading">
                No projects yet. Create a project to register its Docs root.
              </p>
            ) : (
              <>
                <div className="merlin-project-filters">
                  <div>
                    <Label htmlFor="project-search">Search projects</Label>
                    <Input
                      id="project-search"
                      type="search"
                      value={query}
                      onChange={(event) => setQuery(event.target.value)}
                      placeholder="Search by name, description, or repository"
                      autoComplete="off"
                    />
                  </div>
                  <div>
                    <Label htmlFor="project-status-filter">Filter by status</Label>
                    <select
                      id="project-status-filter"
                      className="merlin-select"
                      value={statusFilter}
                      onChange={(event) => setStatusFilter(event.target.value as ProjectListFilter)}
                    >
                      {PROJECT_LIST_FILTERS.map((filter) => (
                        <option key={filter} value={filter}>
                          {PROJECT_LIST_FILTER_LABELS[filter]}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                {visibleProjects.length === 0 ? (
                  <p className="merlin-reading">
                    No projects match the current search and status filter.
                  </p>
                ) : (
                  <table className="merlin-projects-table" aria-label="Projects">
                    <caption className="merlin-visually-hidden">Projects</caption>
                    <thead>
                      <tr>
                        <th scope="col">Project</th>
                        <th scope="col">Status</th>
                        <th scope="col">Next milestone</th>
                        <th scope="col">Resources allocated</th>
                        <th scope="col">Repository state</th>
                        <th scope="col">Docs state</th>
                      </tr>
                    </thead>
                    <tbody>
                      {visibleProjects.map((project, index) => (
                        <tr
                          key={project.id}
                          tabIndex={project.id === activeRowId ? 0 : -1}
                          aria-current={project.id === selectedId ? "true" : undefined}
                          ref={(element) => {
                            if (element) rowRefs.current.set(project.id, element)
                            else rowRefs.current.delete(project.id)
                          }}
                          onClick={() => setSelectedId(project.id)}
                          onFocus={() => setFocusedRowId(project.id)}
                          onKeyDown={(event) => handleProjectRowKeyDown(event, index)}
                        >
                          <th scope="row">{project.name}</th>
                          <td>{PROJECT_STATUS_LABELS[project.status]}</td>
                          <td>{nextMilestoneLabel(project)}</td>
                          <td>{project.resourcesAllocated}</td>
                          <td>{repositoryStateLabel(project)}</td>
                          <td>{docsRootLabel(project)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </>
            )}
          </section>

          <section
            className="merlin-surface merlin-standalone-todos"
            aria-labelledby="standalone-todos-title"
          >
            <h2 className="merlin-section-title" id="standalone-todos-title">
              Standalone todos
            </h2>
            <p className="merlin-metadata">
              Standalone todos are not attached to any project. Linked Docs keep an explicit project
              reference.
            </p>
            <TodosPanel
              store={todosStore}
              projectId={null}
              projects={projects ?? []}
              docsStore={docs}
              readOnly={false}
              onOpenDoc={openLinkedDoc}
            />
          </section>

          <div className="merlin-project-workspace-stack">
            {selected ? (
              <>
                <ProjectWorkbench
                  project={selected}
                  layoutStore={layoutStore}
                  todoStore={todosStore}
                  activityStore={activityStore}
                  docsStore={docs}
                  docsRevision={docsRevision}
                  docsFocusRequest={docsFocusRequest}
                  projects={projects ?? []}
                  detailsOpen={detailsOpen}
                  busy={busy}
                  resourceStore={resourceStore}
                  allocationStore={allocationStore}
                  onOpenResource={onOpenResource ?? NOOP_OPEN_RESOURCE}
                  onToggleDetails={toggleDetails}
                  onOpenDetails={openDetails}
                  onRestore={handleRestoreProject}
                  onOpenDoc={openLinkedDoc}
                  onOpenDocument={(relativePath) =>
                    openDocFromWorkbench(selected.id, relativePath, "workbench")
                  }
                  onOpenDocsWorkspace={() => openDocsWorkspace(selected.id)}
                />
                {detailsOpen ? (
                  <section
                    id="project-details"
                    ref={detailsRef}
                    tabIndex={-1}
                    className="merlin-surface merlin-project-detail"
                    aria-label="Project registration"
                  >
                    <div>
                      <h2 className="merlin-section-title">{selected.name}</h2>
                      {selected.description ? (
                        <p className="merlin-reading">{selected.description}</p>
                      ) : (
                        <p className="merlin-metadata">No description</p>
                      )}
                    </div>

                    <dl className="merlin-project-facts">
                      <div>
                        <dt>Status</dt>
                        <dd>{PROJECT_STATUS_LABELS[selected.status]}</dd>
                      </div>
                      {selected.status === "archived" ? (
                        <>
                          <div>
                            <dt>Archived</dt>
                            <dd>{selected.archivedAt ?? "Not recorded"}</dd>
                          </div>
                          <div>
                            <dt>Archive reason</dt>
                            <dd>{selected.archiveReason ?? "No reason recorded"}</dd>
                          </div>
                        </>
                      ) : null}
                      <div>
                        <dt>Repository</dt>
                        <dd>
                          {repository ? (
                            <span className="merlin-project-path">{repository.path}</span>
                          ) : (
                            "Not connected"
                          )}
                        </dd>
                      </div>
                      {repository ? (
                        <div>
                          <dt>Repository state</dt>
                          <dd>{repository.available ? "Available" : "Unavailable"}</dd>
                        </div>
                      ) : null}
                      {repository?.remoteIdentity ? (
                        <div>
                          <dt>Remote identity</dt>
                          <dd className="merlin-project-path">{repository.remoteIdentity}</dd>
                        </div>
                      ) : null}
                      <div>
                        <dt>Docs root</dt>
                        <dd>
                          {docsRoot ? (
                            docsRoot.status === "skipped" ? (
                              "Not configured (skipped)"
                            ) : (
                              <>
                                {docsRoot.kind === "repository"
                                  ? docsRoot.relativePath
                                  : "Merlin Project Store"}
                                {" · "}
                                {docsRoot.available ? "Available" : "Missing"}
                              </>
                            )
                          ) : (
                            "Not configured"
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>Project Store</dt>
                        <dd>
                          {selected.projectStoreReady ? "Ready" : "Unavailable"}
                          <span className="merlin-project-path merlin-project-store-path">
                            {selected.projectStorePath}
                          </span>
                        </dd>
                      </div>
                    </dl>

                    {selected.status === "archived" ? (
                      <div className="merlin-project-archive">
                        <p className="merlin-status" data-kind="warning" role="status">
                          This project is archived. It is hidden from the default list and no data
                          is deleted. Restore it to edit its details.
                        </p>
                        <Button
                          type="button"
                          onClick={() => void handleRestoreProject()}
                          disabled={busy}
                        >
                          Restore project
                        </Button>
                        {editError ? (
                          <p className="merlin-status" data-kind="error" role="alert">
                            {editError}
                          </p>
                        ) : null}
                      </div>
                    ) : (
                      <form
                        className="merlin-project-edit"
                        onSubmit={(event) => {
                          event.preventDefault()
                          void handleUpdateProject()
                        }}
                      >
                        <h3 className="merlin-label">Project details</h3>
                        <div>
                          <Label htmlFor="project-edit-name">Project name</Label>
                          <Input
                            id="project-edit-name"
                            value={editName}
                            onChange={(event) => setEditName(event.target.value)}
                            autoComplete="off"
                          />
                        </div>
                        <div>
                          <Label htmlFor="project-edit-description">Description</Label>
                          <Textarea
                            id="project-edit-description"
                            rows={3}
                            value={editDescription}
                            onChange={(event) => setEditDescription(event.target.value)}
                          />
                        </div>
                        <div>
                          <Label htmlFor="project-edit-status">Status</Label>
                          <select
                            id="project-edit-status"
                            className="merlin-select"
                            value={editStatus}
                            onChange={(event) =>
                              setEditStatus(event.target.value as EditableProjectStatus)
                            }
                          >
                            {EDITABLE_PROJECT_STATUSES.map((status) => (
                              <option key={status} value={status}>
                                {PROJECT_STATUS_LABELS[status]}
                              </option>
                            ))}
                          </select>
                        </div>
                        <div>
                          <Button type="submit" disabled={busy}>
                            Save changes
                          </Button>
                        </div>
                        {editError ? (
                          <p className="merlin-status" data-kind="error" role="alert">
                            {editError}
                          </p>
                        ) : null}
                      </form>
                    )}

                    <form
                      className="merlin-project-edit"
                      onSubmit={(event) => {
                        event.preventDefault()
                        void handleSaveChatgptUrl()
                      }}
                    >
                      <h3 className="merlin-label">ChatGPT project link</h3>
                      <div>
                        <Label htmlFor="project-chatgpt-url">ChatGPT project URL</Label>
                        <Input
                          id="project-chatgpt-url"
                          value={urlValue}
                          onChange={(event) => setUrlValue(event.target.value)}
                          placeholder="https://chatgpt.com/g/..."
                          autoComplete="off"
                          disabled={selected.status === "archived" || busy}
                          aria-describedby="project-chatgpt-url-help"
                        />
                        <p className="merlin-metadata" id="project-chatgpt-url-help">
                          {selected.status === "archived"
                            ? "This project is archived. Restore it to change or open the ChatGPT project URL."
                            : "HTTPS only. Merlin opens this link in the system browser, never an embedded WebView. Leave the field empty and save to clear it."}
                        </p>
                      </div>
                      <div>
                        <Button type="submit" disabled={selected.status === "archived" || busy}>
                          Save URL
                        </Button>
                        {selected.chatgptProjectUrl ? (
                          <Button
                            type="button"
                            variant="outline"
                            onClick={() => void handleOpenChatgptProject()}
                            disabled={selected.status === "archived" || busy}
                          >
                            Open ChatGPT project
                          </Button>
                        ) : null}
                      </div>
                      {urlError ? (
                        <p className="merlin-status" data-kind="error" role="alert">
                          {urlError}
                        </p>
                      ) : null}
                    </form>

                    <LaunchActionsSection
                      store={launchStore}
                      projectId={selected.id}
                      repositoryAvailable={selected.repository?.available === true}
                      readOnly={selected.status === "archived"}
                    />

                    <MilestonesSection
                      store={milestonesStore}
                      projectId={selected.id}
                      readOnly={selected.status === "archived"}
                      onChanged={() => {
                        void reloadProjects(selected.id).catch(() =>
                          setErrorMessage(
                            "The project list could not be refreshed after the milestone change.",
                          ),
                        )
                      }}
                    />

                    <div className="merlin-project-actions">
                      {selected.status !== "archived" ? (
                        <Dialog
                          open={archiveOpen}
                          onOpenChange={(open) => {
                            setArchiveOpen(open)
                            if (!open) {
                              setArchiveReason("")
                              setArchiveError(null)
                            }
                          }}
                          trigger={
                            <Button type="button" variant="outline">
                              Archive project
                            </Button>
                          }
                          title="Archive project?"
                          description="Archived projects are hidden from the default list but remain searchable and restorable. No project data is deleted."
                          footer={
                            <Button
                              type="button"
                              onClick={() => void handleArchiveProject()}
                              disabled={busy}
                            >
                              Archive
                            </Button>
                          }
                        >
                          <div>
                            <Label htmlFor="archive-reason">Archive reason (optional)</Label>
                            <Textarea
                              id="archive-reason"
                              rows={3}
                              value={archiveReason}
                              onChange={(event) => setArchiveReason(event.target.value)}
                            />
                          </div>
                          <p className="merlin-metadata">
                            The reason is stored with the project and cleared when it is restored.
                          </p>
                          {archiveError ? (
                            <p className="merlin-status" data-kind="error" role="alert">
                              {archiveError}
                            </p>
                          ) : null}
                        </Dialog>
                      ) : null}

                      {!repository ? (
                        <Dialog
                          open={connectOpen}
                          onOpenChange={(open) => {
                            setConnectOpen(open)
                            if (!open) {
                              setConnectError(null)
                              setReconnect(null)
                            }
                          }}
                          trigger={<Button type="button">Connect repository</Button>}
                          title="Connect repository"
                          description="Use an existing local folder as the repository for this project. Merlin stores the canonical path and optional remote identity."
                          footer={
                            reconnect ? (
                              <Button type="button" onClick={handleOpenExistingProject}>
                                Open {reconnect.name}
                              </Button>
                            ) : (
                              <Button
                                type="button"
                                onClick={() => void handleConnectRepository()}
                                disabled={busy}
                              >
                                Connect repository
                              </Button>
                            )
                          }
                        >
                          {reconnect ? (
                            <>
                              <p className="merlin-reading" role="status">
                                This repository is already registered to{" "}
                                <strong>{reconnect.name}</strong>. Open that project instead of
                                creating a duplicate. Merlin does not attach the same repository to
                                a second project.
                              </p>
                              <dl className="merlin-project-facts">
                                <div>
                                  <dt>Repository path</dt>
                                  <dd className="merlin-project-path">
                                    {reconnect.comparison.localPath}
                                  </dd>
                                </div>
                                <div>
                                  <dt>Remote identity</dt>
                                  <dd className="merlin-project-path">
                                    {reconnect.comparison.remoteIdentity ?? "Not recorded"}
                                  </dd>
                                </div>
                                <div>
                                  <dt>Docs configuration</dt>
                                  <dd>
                                    {reconnect.comparison.docsRootKind === "project_store"
                                      ? "Merlin Project Store"
                                      : (reconnect.comparison.docsRootRelativePath ??
                                        "Not configured")}
                                    {" · "}
                                    {reconnect.comparison.docsRootAvailable
                                      ? "available"
                                      : "unavailable"}
                                  </dd>
                                </div>
                                <div>
                                  <dt>Manifest entries</dt>
                                  <dd>{reconnect.comparison.manifestFileCount}</dd>
                                </div>
                                <div>
                                  <dt>Last observed context</dt>
                                  <dd>
                                    {reconnect.comparison.lastObservedBranch ??
                                      "detached or unknown"}
                                    {" at "}
                                    {reconnect.comparison.lastObservedHead?.slice(0, 8) ??
                                      "unknown"}
                                  </dd>
                                </div>
                                <div>
                                  <dt>Backup state</dt>
                                  <dd>{reconnect.comparison.backupState ?? "Not enrolled"}</dd>
                                </div>
                              </dl>
                            </>
                          ) : (
                            <>
                              <div>
                                <Label htmlFor="repository-path">Repository folder</Label>
                                <Input
                                  id="repository-path"
                                  value={repositoryPath}
                                  onChange={(event) => setRepositoryPath(event.target.value)}
                                  placeholder="C:/dev/project"
                                  autoComplete="off"
                                />
                              </div>
                              <div>
                                <Label htmlFor="repository-remote">
                                  Remote identity (optional)
                                </Label>
                                <Input
                                  id="repository-remote"
                                  value={remoteIdentity}
                                  onChange={(event) => setRemoteIdentity(event.target.value)}
                                  placeholder="https://... or git@..."
                                  autoComplete="off"
                                />
                              </div>
                              {connectError ? (
                                <p className="merlin-status" data-kind="error" role="alert">
                                  {connectError}
                                </p>
                              ) : null}
                            </>
                          )}
                        </Dialog>
                      ) : null}

                      {canConfigureDocs ? (
                        <>
                          {detection?.candidateRelativePath ? (
                            <Dialog
                              open={docsDialog === "confirm"}
                              onOpenChange={(open) => {
                                setDocsDialog(open ? "confirm" : null)
                                if (!open) setDocsError(null)
                              }}
                              trigger={<Button type="button">Confirm docs folder</Button>}
                              title="Use docs as the Docs root?"
                              description={`Merlin will treat ${detection.candidateRelativePath}/ in the connected repository as the primary Docs root for this project.`}
                              footer={
                                <Button
                                  type="button"
                                  onClick={() =>
                                    void runDocsAction(
                                      (projectId) => store.confirmDocsRoot(projectId, "docs"),
                                      "Docs root confirmed.",
                                      "Docs root could not be confirmed.",
                                    )
                                  }
                                  disabled={busy}
                                >
                                  Confirm docs root
                                </Button>
                              }
                            >
                              <p className="merlin-reading">
                                No files are moved, copied, or changed by this step.
                              </p>
                              {docsError ? (
                                <p className="merlin-status" data-kind="error" role="alert">
                                  {docsError}
                                </p>
                              ) : null}
                            </Dialog>
                          ) : (
                            <Dialog
                              open={docsDialog === "create"}
                              onOpenChange={(open) => {
                                setDocsDialog(open ? "create" : null)
                                if (!open) setDocsError(null)
                              }}
                              trigger={<Button type="button">Create docs folder</Button>}
                              title="Create docs folder?"
                              description="Merlin will create an empty docs/ folder inside the connected repository. Nothing else is written until you register documents."
                              footer={
                                <Button
                                  type="button"
                                  onClick={() =>
                                    void runDocsAction(
                                      (projectId) => store.createDocsRoot(projectId),
                                      "Docs folder created and registered.",
                                      "Docs folder could not be created or registered.",
                                    )
                                  }
                                  disabled={busy}
                                >
                                  Create docs folder
                                </Button>
                              }
                            >
                              <p className="merlin-reading">
                                Creating this folder is explicit; Merlin never creates repository
                                folders silently.
                              </p>
                              {docsError ? (
                                <p className="merlin-status" data-kind="error" role="alert">
                                  {docsError}
                                </p>
                              ) : null}
                            </Dialog>
                          )}

                          <Dialog
                            open={docsDialog === "choose"}
                            onOpenChange={(open) => {
                              setDocsDialog(open ? "choose" : null)
                              if (!open) {
                                setChoosePath("")
                                setDocsError(null)
                              }
                            }}
                            trigger={
                              <Button type="button" variant="outline">
                                Choose existing folder
                              </Button>
                            }
                            title="Choose an existing Docs folder"
                            description="Enter a folder path relative to the connected repository. The folder must already exist and stay inside the repository."
                            footer={
                              <Button type="button" onClick={handleChooseDocsRoot} disabled={busy}>
                                Use this folder
                              </Button>
                            }
                          >
                            <div>
                              <Label htmlFor="docs-relative-path">Folder path</Label>
                              <Input
                                id="docs-relative-path"
                                value={choosePath}
                                onChange={(event) => setChoosePath(event.target.value)}
                                placeholder="documentation"
                                autoComplete="off"
                              />
                            </div>
                            {docsError ? (
                              <p className="merlin-status" data-kind="error" role="alert">
                                {docsError}
                              </p>
                            ) : null}
                          </Dialog>

                          <Button
                            type="button"
                            variant="ghost"
                            onClick={() =>
                              void runDocsAction(
                                (projectId) => store.skipDocsRoot(projectId),
                                "Docs root skipped for now.",
                                "Docs root could not be skipped.",
                              )
                            }
                            disabled={busy}
                          >
                            Skip for now
                          </Button>
                        </>
                      ) : null}
                    </div>

                    {repository && !repository.available ? (
                      <p className="merlin-status" data-kind="warning" role="status">
                        Repository unavailable. Docs registration is paused until the folder is
                        reachable again; Merlin does not treat absence as deletion.
                      </p>
                    ) : null}
                    {docsRoot && docsRoot.status === "missing" ? (
                      <p className="merlin-status" data-kind="warning" role="status">
                        Docs root is missing at its registered location. Merlin does not treat
                        absence as deletion and will not scan outside the confirmed root.
                      </p>
                    ) : null}
                    {docsRoot && docsRoot.status !== "skipped" ? (
                      <div className="merlin-project-actions">
                        <Button
                          type="button"
                          variant="outline"
                          onClick={() => openDocsWorkspace(selected.id)}
                        >
                          Open Docs workspace
                        </Button>
                      </div>
                    ) : null}
                  </section>
                ) : null}
              </>
            ) : (
              <section
                className="merlin-surface merlin-project-detail"
                aria-label="Project registration"
              >
                <p className="merlin-reading">
                  Select a project to open its workbench or view its registration.
                </p>
              </section>
            )}
          </div>
        </div>
      )}
    </div>
  )
}
