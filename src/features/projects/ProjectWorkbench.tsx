import { Resizable, ResizableHandle, ResizablePanel } from "@ui-sdk/react/resizable"
import { Fragment, useRef } from "react"

import { Button } from "@/components/ui/button"
import { ActivityPanel } from "@/features/activity/ActivityPanel"
import { TodosPanel } from "@/features/todos/TodosPanel"
import type { ActivityStore } from "@/activity/store"
import type { DocsStore } from "@/docs/store"
import { ORDERED_PANEL_IDS, PANEL_LABELS, toUiSdkLayout, type PanelId } from "@/layout/model"
import type { LayoutStore } from "@/layout/store"
import { usePanelLayout, type PanelLayoutState } from "@/layout/usePanelLayout"
import { PROJECT_STATUS_LABELS, type ProjectSummary } from "@/projects/model"
import type { TodoStore } from "@/todos/store"

interface ProjectWorkbenchProps {
  project: ProjectSummary
  layoutStore: LayoutStore
  todoStore: TodoStore
  activityStore: ActivityStore
  docsStore: DocsStore
  projects: ProjectSummary[]
  detailsOpen: boolean
  busy: boolean
  onToggleDetails(): void
  onOpenDetails(): void
  onRestore(): void
  onOpenDoc(projectId: string, relativePath: string): void
}

function repositoryState(project: ProjectSummary) {
  if (!project.repository) {
    return { message: "No repository connected", state: "none" as const }
  }
  return project.repository.available
    ? { message: "Repository available", state: "available" as const }
    : { message: "Repository unavailable", state: "unavailable" as const }
}

function docsPanelMessage(project: ProjectSummary) {
  if (project.status === "archived") {
    return "This project is archived. Restore it to browse or edit Docs; archiving does not delete data."
  }
  const root = project.docsRoot
  if (!root) {
    return "No Docs root is configured. Configure or skip Docs in project details."
  }
  if (root.status === "skipped") {
    return "Docs are skipped for this project. Configure a Docs root in project details."
  }
  if (root.status === "missing" || !root.available) {
    return "The Docs root is unavailable at its registered location. Merlin does not treat absence as deletion; review it in project details."
  }
  return "Docs browsing and the full-size editor are available in project details. The embedded workbench Docs panel is not yet integrated (P3-M7)."
}

function workbenchLayoutStatus(layout: PanelLayoutState) {
  if (!layout.loaded) {
    return { message: "Loading panel layout", kind: "pending" as const }
  }
  if (layout.saveState.status === "error") {
    return {
      message: "Panel layout could not be saved. The current layout is kept for this session.",
      kind: "error" as const,
    }
  }
  if (layout.saveState.status === "saved" && layout.loadOutcome === "fallback") {
    return {
      message: "Panel layout saved. The malformed stored layout was replaced.",
      kind: "success" as const,
    }
  }
  if (layout.saveState.status === "saved" && layout.loadOutcome === "load-error") {
    return {
      message: "Panel layout saved. The unreadable stored layout was replaced.",
      kind: "success" as const,
    }
  }
  if (layout.loadOutcome === "fallback") {
    return {
      message:
        "The saved panel layout is invalid. Using the default layout for this session; the stored value was not overwritten. Use Reset to repair it.",
      kind: "warning" as const,
    }
  }
  if (layout.loadOutcome === "load-error") {
    return {
      message:
        "Panel layout could not be loaded. Using the default layout for this session; the stored value was not changed.",
      kind: "warning" as const,
    }
  }
  if (layout.loadOutcome === "migrated") {
    return {
      message: "Panel layout upgraded to the workbench default with Docs and Todos emphasized.",
      kind: "success" as const,
    }
  }
  if (layout.saveState.status === "saving") {
    return { message: "Saving panel layout", kind: "pending" as const }
  }
  if (layout.saveState.status === "saved") {
    return { message: "Panel layout saved", kind: "success" as const }
  }
  return { message: "Panel layout is global across projects.", kind: "success" as const }
}

export function ProjectWorkbench({
  project,
  layoutStore,
  todoStore,
  activityStore,
  docsStore,
  projects,
  detailsOpen,
  busy,
  onToggleDetails,
  onOpenDetails,
  onRestore,
  onOpenDoc,
}: ProjectWorkbenchProps) {
  const layout = usePanelLayout(layoutStore)
  const collapseRefs = useRef(new Map<PanelId, HTMLButtonElement>())
  const restoreRefs = useRef(new Map<PanelId, HTMLButtonElement>())
  const repository = repositoryState(project)
  const status = workbenchLayoutStatus(layout)
  const collapsedPanels = layout.layout.panels.filter((panel) => panel.collapsed)

  function collapsePanel(id: PanelId) {
    if (layout.controller.isCollapsed(id)) return
    if (!layout.controller.collapse(id)) return
    window.requestAnimationFrame(() => restoreRefs.current.get(id)?.focus())
  }

  function restorePanel(id: PanelId) {
    if (!layout.controller.isCollapsed(id)) return
    if (!layout.controller.expand(id)) return
    window.requestAnimationFrame(() => collapseRefs.current.get(id)?.focus())
  }

  return (
    <section
      className="merlin-project-workspace"
      aria-labelledby="project-workbench-title"
      data-testid="project-workbench"
    >
      <header className="merlin-project-workbench-header">
        <div className="merlin-project-workbench-heading">
          <h2 className="merlin-section-title" id="project-workbench-title">
            {project.name}
          </h2>
          <p className="merlin-workbench-meta">
            <span>Status: {PROJECT_STATUS_LABELS[project.status]}</span>
            <span data-testid="workbench-repository-state" data-state={repository.state}>
              {repository.message}
            </span>
          </p>
        </div>
        <div className="merlin-workbench-actions">
          <Button
            type="button"
            variant="outline"
            aria-expanded={detailsOpen}
            aria-controls="project-details"
            onClick={onToggleDetails}
          >
            Project details
          </Button>
          {project.status === "archived" ? (
            <Button type="button" onClick={onRestore} disabled={busy}>
              Restore project
            </Button>
          ) : null}
        </div>
      </header>

      {project.status === "archived" ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This project is archived and hidden from the default list. No data is deleted, and the
          workbench remains readable until it is restored.
        </p>
      ) : null}
      {project.repository && !project.repository.available ? (
        <p className="merlin-status" data-kind="warning" role="status">
          The repository is unavailable. The project stays accessible; missing repository content is
          not treated as deletion.
        </p>
      ) : null}

      <div className="merlin-workbench-toolbar">
        <p
          className="merlin-status merlin-workbench-status"
          data-kind={status.kind}
          role="status"
          data-testid="workbench-layout-status"
        >
          {status.message}
        </p>
        <Button
          type="button"
          variant="outline"
          onClick={layout.resetLayout}
          disabled={!layout.loaded}
        >
          Reset panel layout to default
        </Button>
      </div>

      {collapsedPanels.length > 0 ? (
        <div className="merlin-workbench-collapsed" role="group" aria-label="Collapsed panels">
          <span className="merlin-workbench-collapsed-label">Collapsed panels</span>
          {collapsedPanels.map((panel) => (
            <Button
              key={panel.id}
              type="button"
              size="sm"
              variant="outline"
              ref={(element) => {
                if (element) restoreRefs.current.set(panel.id, element)
                else restoreRefs.current.delete(panel.id)
              }}
              onClick={() => restorePanel(panel.id)}
            >
              Restore {PANEL_LABELS[panel.id]}
            </Button>
          ))}
        </div>
      ) : null}

      <div className="merlin-workbench-panels" data-testid="workbench-panels">
        <Resizable
          controller={layout.controller}
          layout={toUiSdkLayout(layout.layout)}
          onLayoutChange={layout.onLayoutChange}
          onLayoutCommit={layout.onLayoutCommit}
          role="group"
          aria-label={`${project.name} workbench panels`}
        >
          {ORDERED_PANEL_IDS.map((id, index) => {
            const panel = layout.layout.panels[index]
            if (!panel) throw new Error(`Missing panel state: ${id}`)
            return (
              <Fragment key={id}>
                <ResizablePanel
                  id={id}
                  defaultSize={panel.restoreSize}
                  minSize={10}
                  collapsible
                  collapsedSize={0}
                  className="merlin-workbench-panel"
                  data-testid={`workbench-panel-${id}`}
                  role="region"
                  aria-label={PANEL_LABELS[id]}
                >
                  <div className="merlin-panel-heading">
                    <h3>{PANEL_LABELS[id]}</h3>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      className="merlin-panel-collapse"
                      ref={(element) => {
                        if (element) collapseRefs.current.set(id, element)
                        else collapseRefs.current.delete(id)
                      }}
                      aria-label={`Collapse ${PANEL_LABELS[id]}`}
                      onClick={() => collapsePanel(id)}
                    >
                      Collapse
                    </Button>
                  </div>
                  <div className="merlin-workbench-panel-body">
                    {id === "docs" ? (
                      <>
                        <p>{docsPanelMessage(project)}</p>
                        <p className="merlin-workbench-panel-note">
                          The existing Phase 2 browser, preview, editor, conflicts, recovery, trash,
                          attachments, and backup stay in project details.
                        </p>
                        <div>
                          <Button type="button" size="sm" variant="outline" onClick={onOpenDetails}>
                            Open Docs in project details
                          </Button>
                        </div>
                      </>
                    ) : id === "todos" ? (
                      <TodosPanel
                        key={project.id}
                        store={todoStore}
                        projectId={project.id}
                        projects={projects}
                        docsStore={docsStore}
                        readOnly={project.status === "archived"}
                        readOnlyMessage="This project is archived. Todos are read-only until the project is restored; nothing is deleted."
                        onOpenDoc={onOpenDoc}
                      />
                    ) : id === "activity" ? (
                      <ActivityPanel
                        key={project.id}
                        store={activityStore}
                        projectId={project.id}
                        readOnly={project.status === "archived"}
                      />
                    ) : (
                      <p>
                        Resources are not available until Phase 4. No accounts, allocations, usage,
                        or balances are shown.
                      </p>
                    )}
                  </div>
                </ResizablePanel>
                {index < ORDERED_PANEL_IDS.length - 1 ? (
                  <ResizableHandle
                    aria-label={`Resize ${PANEL_LABELS[id]} and ${
                      PANEL_LABELS[ORDERED_PANEL_IDS[index + 1] ?? "resources"]
                    }`}
                  />
                ) : null}
              </Fragment>
            )
          })}
        </Resizable>
      </div>
    </section>
  )
}
