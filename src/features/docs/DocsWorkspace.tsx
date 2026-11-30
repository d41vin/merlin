import { useEffect, useRef } from "react"

import { Button } from "@/components/ui/button"
import type { DocsStore } from "@/docs/store"
import { DocsBackupPanel } from "@/features/docs/DocsBackupPanel"
import { DocsBrowser } from "@/features/docs/DocsBrowser"
import type { ProjectSummary } from "@/projects/model"

interface DocsWorkspaceProps {
  project: ProjectSummary
  store: DocsStore
  revision: number
  focusNonce: number
  onBack(): void
  onEdit(relativePath: string): void
  onSynced(): void
}

/**
 * Dedicated full-size Phase 2 Docs workspace: backup, preview/source,
 * reconciliation, conflicts, recovery, trash, and attachments. It is not
 * rendered inside the workbench panel or the project details card.
 */
export function DocsWorkspace({
  project,
  store,
  revision,
  focusNonce,
  onBack,
  onEdit,
  onSynced,
}: DocsWorkspaceProps) {
  const sectionRef = useRef<HTMLElement | null>(null)

  useEffect(() => {
    sectionRef.current?.focus()
  }, [focusNonce, project.id])

  const docsRoot = project.docsRoot
  const archived = project.status === "archived"
  const activeRoot =
    docsRoot !== null && docsRoot.status === "active" && docsRoot.available && !archived

  return (
    <section
      className="merlin-docs-workspace"
      aria-label="Docs workspace"
      tabIndex={-1}
      ref={sectionRef}
      data-testid="docs-workspace"
    >
      <header className="merlin-docs-workspace-header">
        <div className="merlin-docs-workspace-heading">
          <h2 className="merlin-section-title">Docs workspace: {project.name}</h2>
          <p className="merlin-metadata">
            Backup, reconciliation, conflicts, recovery, trash, attachments, and the Phase 2 preview
            and editor all stay available here.
          </p>
        </div>
        <Button type="button" variant="outline" onClick={onBack}>
          Back to workbench
        </Button>
      </header>

      {archived ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This project is archived. Docs are read-only until it is restored; nothing is deleted.
        </p>
      ) : null}

      {!archived && !docsRoot ? (
        <p className="merlin-status" data-kind="warning" role="status">
          No Docs root is configured. Configure or skip Docs in project details.
        </p>
      ) : null}

      {!archived && docsRoot?.status === "skipped" ? (
        <p className="merlin-status" data-kind="warning" role="status">
          Docs are skipped for this project. Configure a Docs root in project details.
        </p>
      ) : null}

      {!archived && docsRoot?.status === "missing" ? (
        <p className="merlin-status" data-kind="warning" role="status">
          The Docs root is missing at its registered location. Merlin does not treat absence as
          deletion and will not scan outside the confirmed root.
        </p>
      ) : null}

      {!archived && project.repository && !project.repository.available ? (
        <p className="merlin-status" data-kind="warning" role="status">
          The repository is unavailable. Backup and recovery remain available while the repository
          is unreachable; missing repository content is not treated as deletion.
        </p>
      ) : null}

      {!archived && docsRoot && docsRoot.status !== "skipped" ? (
        <DocsBackupPanel key={`${project.id}-backup-${revision}`} projectId={project.id} store={store} />
      ) : null}

      {activeRoot ? (
        <DocsBrowser
          key={project.id}
          projectId={project.id}
          store={store}
          onEdit={onEdit}
          onSynced={onSynced}
        />
      ) : null}

      {!archived && docsRoot?.status === "active" && !docsRoot.available ? (
        <p className="merlin-status" data-kind="warning" role="status">
          The Docs root is unavailable, so browsing and editing are paused. Backup status and
          recovery remain visible above.
        </p>
      ) : null}
    </section>
  )
}
