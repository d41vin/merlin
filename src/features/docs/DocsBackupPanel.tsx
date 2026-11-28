import { useEffect, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import type {
  DocsBackupReport,
  DocsBackupState,
  DocsBackupSummary,
} from "@/docs/model"
import { createDocsStore, type DocsStore } from "@/docs/store"

interface DocsBackupPanelProps {
  projectId: string
  store?: DocsStore
}

const STATE_LABELS: Record<DocsBackupState, string> = {
  not_created: "No backup yet",
  store_only: "Store-only project",
  deferred: "Backup deferred",
  current: "Backup current",
  stale: "Backup needs review",
  unavailable: "Repository unavailable",
  recovery_required: "Recovery required",
}

type LoadState = "loading" | "ready" | "error"
type ConfirmAction = "enroll" | "refresh" | null

function formatTimestamp(value: string | null, emptyLabel: string): string {
  if (!value) return emptyLabel
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return "Time unavailable"
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed)
}

function reportAnnouncement(action: string, report: DocsBackupReport): string {
  const parts = [
    `${report.copied} ${report.copied === 1 ? "file copied" : "files copied"}`,
    `${report.unchanged} already verified`,
  ]
  if (report.preserved > 0) {
    parts.push(`${report.preserved} preserved without overwrite`)
  }
  if (report.missing > 0) {
    parts.push(`${report.missing} source-missing preserved`)
  }
  if (report.skipped > 0) {
    parts.push(`${report.skipped} ${report.skipped === 1 ? "link" : "links"} skipped`)
  }
  return `${action} ${parts.join(", ")}.`
}

export function DocsBackupPanel({ projectId, store: providedStore }: DocsBackupPanelProps) {
  const [store] = useState(() => providedStore ?? createDocsStore())
  if (store.kind === "browser-unavailable") return null
  return <NativeDocsBackupPanel projectId={projectId} store={store} />
}

function NativeDocsBackupPanel({ projectId, store }: { projectId: string; store: DocsStore }) {
  const [summary, setSummary] = useState<DocsBackupSummary | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [announcement, setAnnouncement] = useState<string | null>(null)
  const [confirm, setConfirm] = useState<ConfirmAction>(null)

  useEffect(() => {
    let active = true
    setLoadState("loading")
    setSummary(null)
    setError(null)
    setAnnouncement(null)
    setConfirm(null)
    store
      .getBackupStatus(projectId)
      .then((next) => {
        if (!active) return
        setSummary(next)
        setLoadState("ready")
      })
      .catch(() => {
        if (active) setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [store, projectId])

  async function checkStatus() {
    setBusy(true)
    setError(null)
    try {
      const next = await store.getBackupStatus(projectId)
      setSummary(next)
      setLoadState("ready")
      setAnnouncement("Backup status checked.")
    } catch {
      setError("Backup status could not be loaded.")
    } finally {
      setBusy(false)
    }
  }

  async function handleDefer() {
    setBusy(true)
    setError(null)
    setAnnouncement(null)
    try {
      const next = await store.deferBackup(projectId)
      setSummary(next)
      setLoadState("ready")
      setAnnouncement("Backup deferred. Merlin did not copy or change any file.")
    } catch {
      setError("Backup could not be deferred.")
    } finally {
      setBusy(false)
    }
  }

  async function handleEnroll() {
    setBusy(true)
    setError(null)
    setAnnouncement(null)
    try {
      const report = await store.enrollBackup(projectId)
      setSummary(report.summary)
      setLoadState("ready")
      setConfirm(null)
      setAnnouncement(reportAnnouncement("Project Store backup created.", report))
    } catch {
      setError(
        "The Project Store backup could not be created. Repository files were not changed.",
      )
    } finally {
      setBusy(false)
    }
  }

  async function handleRefresh() {
    setBusy(true)
    setError(null)
    setAnnouncement(null)
    try {
      const report = await store.refreshBackup(projectId)
      setSummary(report.summary)
      setLoadState("ready")
      setConfirm(null)
      setAnnouncement(reportAnnouncement("Backup refreshed.", report))
    } catch {
      setError("The backup could not be refreshed. Existing copies were not deleted.")
    } finally {
      setBusy(false)
    }
  }

  function descriptionFor(next: DocsBackupSummary): string {
    switch (next.state) {
      case "not_created":
        if (!next.docsRootConfigured) {
          return "Configure a Docs root before creating a Project Store backup."
        }
        if (!next.repositoryBacked) {
          return "This project has no repository Docs root to back up."
        }
        if (!next.repositoryAvailable) {
          return "The repository Docs root is unavailable. Defer backup or retry when it is reachable. Merlin does not treat absence as deletion."
        }
        return "No Project Store backup exists for this Docs root yet. Creating one copies repository Docs files into the Merlin Project Store and does not change the repository."
      case "store_only":
        return "This project has no repository connection. The Merlin Project Store is its document home, so there is no repository backup to create."
      case "deferred":
        if (!next.repositoryAvailable) {
          return "Backup enrollment is deferred because the repository Docs root is unavailable. Merlin has not copied any document."
        }
        return "Backup enrollment is deferred. Create the backup when you are ready."
      case "current":
        return `Verified ${formatTimestamp(next.lastVerifiedAt, "at an unknown time")}. The Project Store backup matched the repository Docs root. Refresh to check for later changes.`
      case "stale":
        return "The repository or backup changed since the last verified baseline. Refresh to reconcile through the safe copy protocol. Missing files are not treated as deletions."
      case "unavailable":
        return "The repository Docs root is unavailable. Merlin retained the existing backup and does not treat absence as deletion. Check again when the repository is reachable."
      case "recovery_required":
        if (!next.backupRootAvailable) {
          return "The Project Store backup directory is unavailable. Merlin retained the baseline metadata and did not treat the missing backup as empty. Refresh to recreate missing copies from the repository when the repository is available."
        }
        return "At least one backup file differs from the last verified baseline or could not be verified. Merlin preserved it and will not overwrite it."
    }
  }

  const showFacts =
    summary !== null &&
    summary.repositoryBacked &&
    summary.state !== "not_created" &&
    summary.state !== "store_only"

  return (
    <section className="merlin-docs-backup" aria-label="Docs backup">
      <div className="merlin-docs-backup-header">
        <h3 className="merlin-section-title">Project Store backup</h3>
        {summary ? (
          <span className="merlin-backup-state" data-state={summary.state}>
            {STATE_LABELS[summary.state]}
          </span>
        ) : null}
      </div>

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading backup status
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Backup status could not be loaded. The repository and Project Store were not changed.
        </p>
      ) : summary ? (
        <>
          <p className="merlin-reading">{descriptionFor(summary)}</p>

          {summary.docsRootChanged ? (
            <p className="merlin-status" data-kind="warning" role="status">
              The Docs root changed since this backup was enrolled. Refreshing rebuilds the backup
              metadata for the new root; existing backup files are preserved and verified
              individually, not overwritten.
            </p>
          ) : null}

          {summary.pendingEditCount > 0 ? (
            <p className="merlin-status" data-kind="warning" role="status">
              {summary.pendingEditCount}{" "}
              {summary.pendingEditCount === 1 ? "document has" : "documents have"} been saved since
              the last verified backup. Reconciliation is pending.
            </p>
          ) : null}

          {showFacts ? (
            <dl className="merlin-backup-facts">
              <div>
                <dt>Backup entries</dt>
                <dd>{summary.fileCount}</dd>
              </div>
              <div>
                <dt>Verified baselines</dt>
                <dd>{summary.baselineCount}</dd>
              </div>
              {summary.pendingEditCount > 0 ? (
                <div>
                  <dt>Pending edits</dt>
                  <dd>{summary.pendingEditCount}</dd>
                </div>
              ) : null}
              {summary.missingSourceCount > 0 ? (
                <div>
                  <dt>Source missing</dt>
                  <dd>{summary.missingSourceCount}</dd>
                </div>
              ) : null}
              {summary.divergentCount > 0 ? (
                <div>
                  <dt>Preserved divergent</dt>
                  <dd>{summary.divergentCount}</dd>
                </div>
              ) : null}
              <div>
                <dt>Last verified</dt>
                <dd>{formatTimestamp(summary.lastVerifiedAt, "Not verified yet")}</dd>
              </div>
              <div>
                <dt>Last refresh</dt>
                <dd>{formatTimestamp(summary.lastRefreshedAt, "Never refreshed")}</dd>
              </div>
            </dl>
          ) : null}

          {showFacts ? (
            <p className="merlin-metadata merlin-backup-location">
              Backup location: {summary.backupRootPath}
            </p>
          ) : null}

          <div className="merlin-backup-actions">
            {summary.state === "not_created" &&
            summary.repositoryBacked &&
            summary.repositoryAvailable ? (
              <Dialog
                open={confirm === "enroll"}
                onOpenChange={(open) => {
                  setConfirm(open ? "enroll" : null)
                  if (!open) setError(null)
                }}
                trigger={<Button type="button">Create backup</Button>}
                title="Create Project Store backup?"
                description="Merlin will copy the repository Docs files into the Project Store backup. Repository files are not changed, renamed, or deleted."
                footer={
                  <Button type="button" onClick={() => void handleEnroll()} disabled={busy}>
                    Create backup
                  </Button>
                }
              >
                <p className="merlin-reading">
                  A baseline is recorded only after both the source and backup copy are verified.
                  Existing backup copies that do not match the source are preserved and reported.
                </p>
                {error ? (
                  <p className="merlin-status" data-kind="error" role="alert">
                    {error}
                  </p>
                ) : null}
              </Dialog>
            ) : null}

            {summary.state === "not_created" &&
            summary.repositoryBacked &&
            !summary.repositoryAvailable ? (
              <Button type="button" onClick={() => void handleDefer()} disabled={busy}>
                Defer backup
              </Button>
            ) : null}

            {summary.state === "deferred" && summary.repositoryAvailable ? (
              <Dialog
                open={confirm === "enroll"}
                onOpenChange={(open) => {
                  setConfirm(open ? "enroll" : null)
                  if (!open) setError(null)
                }}
                trigger={<Button type="button">Create backup now</Button>}
                title="Create Project Store backup?"
                description="Merlin will copy the repository Docs files into the Project Store backup. Repository files are not changed, renamed, or deleted."
                footer={
                  <Button type="button" onClick={() => void handleEnroll()} disabled={busy}>
                    Create backup
                  </Button>
                }
              >
                <p className="merlin-reading">
                  A baseline is recorded only after both the source and backup copy are verified.
                  Existing backup copies that do not match the source are preserved and reported.
                </p>
                {error ? (
                  <p className="merlin-status" data-kind="error" role="alert">
                    {error}
                  </p>
                ) : null}
              </Dialog>
            ) : null}

            {summary.state === "current" ? (
              <Button type="button" onClick={() => void handleRefresh()} disabled={busy}>
                {busy ? "Refreshing backup…" : "Refresh backup"}
              </Button>
            ) : null}

            {summary.state === "stale" || summary.state === "recovery_required" ? (
              <Dialog
                open={confirm === "refresh"}
                onOpenChange={(open) => {
                  setConfirm(open ? "refresh" : null)
                  if (!open) setError(null)
                }}
                trigger={
                  <Button type="button">
                    {summary.state === "recovery_required"
                      ? "Review and refresh"
                      : "Refresh backup"}
                  </Button>
                }
                title={
                  summary.state === "recovery_required"
                    ? "Review and refresh backup?"
                    : "Refresh backup?"
                }
                description="Merlin updates a backup file only when it still matches the last verified baseline. Divergent, changed, or unreadable copies are preserved and reported."
                footer={
                  <Button type="button" onClick={() => void handleRefresh()} disabled={busy}>
                    Refresh backup
                  </Button>
                }
              >
                <p className="merlin-reading">
                  {summary.divergentCount > 0
                    ? "At least one backup copy is preserved as divergent. Merlin will not overwrite it. Files that still match the baseline may be updated from the repository."
                    : "Missing repository files are not treated as deletions. Their backup copies are retained."}
                </p>
                {error ? (
                  <p className="merlin-status" data-kind="error" role="alert">
                    {error}
                  </p>
                ) : null}
              </Dialog>
            ) : null}

            {summary.state === "unavailable" ||
            summary.state === "deferred" ||
            (summary.state === "not_created" &&
              summary.repositoryBacked &&
              !summary.repositoryAvailable) ? (
              <Button
                type="button"
                variant="outline"
                onClick={() => void checkStatus()}
                disabled={busy}
              >
                Check status
              </Button>
            ) : null}
          </div>

          {error && !confirm ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {error}
            </p>
          ) : null}
          {announcement ? (
            <p className="merlin-status" data-kind="success" role="status">
              {announcement}
            </p>
          ) : null}
        </>
      ) : null}
    </section>
  )
}
