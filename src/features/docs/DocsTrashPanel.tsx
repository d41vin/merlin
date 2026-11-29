import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import type { DocsTrashEntry } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

interface DocsTrashPanelProps {
  projectId: string
  store: DocsStore
  entries: DocsTrashEntry[]
  onChanged: () => Promise<void>
  onAnnounce: (message: string, kind: "success" | "warning") => void
}

type ConfirmAction = "restore" | "purge" | null

function formatTimestamp(value: string): string {
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return "Time unavailable"
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed)
}

export function DocsTrashPanel({
  projectId,
  store,
  entries,
  onChanged,
  onAnnounce,
}: DocsTrashPanelProps) {
  const [busyId, setBusyId] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [confirm, setConfirm] = useState<{ id: string; action: ConfirmAction } | null>(null)

  if (entries.length === 0) return null

  async function restore(entry: DocsTrashEntry) {
    setBusyId(entry.id)
    setError(null)
    try {
      const result = await store.restoreTrash(projectId, entry.id)
      setConfirm(null)
      await onChanged()
      onAnnounce(
        `Restored ${entry.relativePath} to ${result.restoredSides.join(" and ")}. Existing files were never overwritten.`,
        "success",
      )
    } catch {
      setConfirm(null)
      setError(
        "The document could not be restored. No existing file was overwritten; the trash copy is retained.",
      )
    } finally {
      setBusyId(null)
    }
  }

  async function exportEntry(entry: DocsTrashEntry) {
    setBusyId(entry.id)
    setError(null)
    try {
      const result = await store.exportTrash(projectId, entry.id)
      onAnnounce(`Exported ${entry.relativePath} to ${result.exportPath}.`, "success")
    } catch {
      setError(
        "The document could not be exported. The trash copy is retained; check the Project Store.",
      )
    } finally {
      setBusyId(null)
    }
  }

  async function purge(entry: DocsTrashEntry) {
    setBusyId(entry.id)
    setError(null)
    try {
      await store.purgeTrash(projectId, entry.id)
      setConfirm(null)
      await onChanged()
      onAnnounce(
        `Permanently purged ${entry.relativePath} from Merlin Trash. This cannot be undone.`,
        "warning",
      )
    } catch {
      setConfirm(null)
      setError(
        "The document could not be purged. The trash copy was not removed; check changes and try again.",
      )
    } finally {
      setBusyId(null)
    }
  }

  return (
    <section className="merlin-docs-trash" aria-label="Docs Trash">
      <div className="merlin-docs-trash-header">
        <h4 className="merlin-label">Trash</h4>
        <span className="merlin-metadata">
          {entries.length} {entries.length === 1 ? "deleted document" : "deleted documents"} · kept
          for 30 days
        </span>
      </div>
      <p className="merlin-metadata">
        Deleted documents are recoverable until purged. Merlin never treats absence as proof of
        deletion outside an explicit delete.
      </p>
      <ul className="merlin-docs-trash-list" aria-label="Deleted documents">
        {entries.map((entry) => {
          const busy = busyId === entry.id
          return (
            <li key={entry.id}>
              <div className="merlin-docs-trash-summary">
                <span className="merlin-docs-pending-path">{entry.relativePath}</span>
                <span
                  className="merlin-docs-trash-retention"
                  data-expired={entry.expired ? "true" : undefined}
                >
                  {entry.expired ? "Retention ended" : `Purge after ${formatTimestamp(entry.purgeAfter)}`}
                </span>
              </div>
              <p className="merlin-metadata">
                Deleted {formatTimestamp(entry.deletedAt)} · {Math.max(1, Math.round(entry.sizeBytes / 1024))} KB
              </p>
              {!entry.payloadAvailable ? (
                <p className="merlin-status" data-kind="warning" role="status">
                  The trash payload is unavailable. Merlin does not treat this as deletion; restore,
                  export, and purge are disabled until the payload is available.
                </p>
              ) : null}
              <div className="merlin-docs-trash-actions">
                <Dialog
                  open={confirm?.id === entry.id && confirm.action === "restore"}
                  onOpenChange={(open) =>
                    setConfirm(open ? { id: entry.id, action: "restore" } : null)
                  }
                  trigger={
                    <Button type="button" size="sm" disabled={busy || !entry.payloadAvailable}>
                      Restore
                    </Button>
                  }
                  title={`Restore ${entry.relativePath}?`}
                  description="Merlin writes the trash copy back to the active Docs copies. Existing files are never overwritten, and the trash copy is removed only after every restore write verifies."
                  footer={
                    <Button type="button" onClick={() => void restore(entry)} disabled={busy}>
                      Restore document
                    </Button>
                  }
                >
                  <p className="merlin-reading">
                    Repository and Project Store backup copies are restored together and the
                    last-synced baseline is advanced only when both verify.
                  </p>
                </Dialog>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={busy || !entry.payloadAvailable}
                  onClick={() => void exportEntry(entry)}
                >
                  {busy ? "Working…" : "Export copy"}
                </Button>
                <Dialog
                  open={confirm?.id === entry.id && confirm.action === "purge"}
                  onOpenChange={(open) =>
                    setConfirm(open ? { id: entry.id, action: "purge" } : null)
                  }
                  trigger={
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={busy || !entry.payloadAvailable}
                    >
                      Purge…
                    </Button>
                  }
                  title={`Permanently purge ${entry.relativePath}?`}
                  description="This permanently removes the only user-restorable copy Merlin controls in Trash. Revision checkpoints may remain, but this action cannot be undone. Export a copy first if you may need it."
                  footer={
                    <Button
                      type="button"
                      variant="destructive"
                      onClick={() => void purge(entry)}
                      disabled={busy}
                    >
                      Permanently purge
                    </Button>
                  }
                >
                  <p className="merlin-reading">
                    Merlin will verify the trash payload before removing it. If the payload is
                    missing or has changed, nothing is purged.
                  </p>
                </Dialog>
              </div>
            </li>
          )
        })}
      </ul>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
    </section>
  )
}
