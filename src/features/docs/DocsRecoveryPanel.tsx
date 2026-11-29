import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import type { DocsRecoveryOperation } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

interface DocsRecoveryPanelProps {
  projectId: string
  store: DocsStore
  operations: DocsRecoveryOperation[]
  onChanged: () => Promise<void>
  onAnnounce?: (message: string, kind: "success" | "warning") => void
}

const STATE_LABELS: Record<string, string> = {
  prepared: "Not started",
  staged: "Staged",
  replacing: "Replacing",
  verified: "Verified",
  committed: "Committed",
  recovery_required: "Recovery required",
}

export function DocsRecoveryPanel({
  projectId,
  store,
  operations,
  onChanged,
  onAnnounce,
}: DocsRecoveryPanelProps) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [announcement, setAnnouncement] = useState<string | null>(null)
  const [discardId, setDiscardId] = useState<string | null>(null)

  if (operations.length === 0) return null

  async function retry() {
    setBusy(true)
    setError(null)
    setAnnouncement(null)
    try {
      await store.recoverSync(projectId)
      await onChanged()
      const message =
        "Recovery was revalidated. Any unresolved recovery state remains paused without deleting a copy."
      setAnnouncement(message)
      onAnnounce?.(message, "warning")
    } catch {
      setError(
        "Recovery could not be revalidated. Both copies and any recovery snapshot are preserved.",
      )
    } finally {
      setBusy(false)
    }
  }

  async function discard(operationId: string) {
    setBusy(true)
    setError(null)
    setAnnouncement(null)
    try {
      await store.discardRecovery(projectId, operationId)
      setDiscardId(null)
      await onChanged()
      const message = "The unused prepared operation was discarded. No file was changed."
      setAnnouncement(message)
      onAnnounce?.(message, "success")
    } catch {
      setDiscardId(null)
      setError(
        "The prepared operation could not be discarded because a copy changed. Check changes and try again.",
      )
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="merlin-docs-recovery" aria-label="Docs recovery">
      <div className="merlin-docs-recovery-header">
        <h4 className="merlin-label">Recovery</h4>
        <Button type="button" size="sm" variant="outline" onClick={() => void retry()} disabled={busy}>
          {busy ? "Checking recovery…" : "Retry recovery"}
        </Button>
      </div>
      <p className="merlin-metadata">
        {operations.length} interrupted {operations.length === 1 ? "operation" : "operations"}{" "}
        preserved. Merlin never deletes the only copy to clear a recovery state.
      </p>
      <ul className="merlin-docs-recovery-list" aria-label="Interrupted Docs operations">
        {operations.map((operation) => (
          <li key={operation.operationId}>
            <div className="merlin-docs-recovery-summary">
              <span className="merlin-docs-pending-path">
                {operation.relativePath ?? "Unknown path"}
              </span>
              <span className="merlin-docs-recovery-state" data-state={operation.state}>
                {STATE_LABELS[operation.state] ?? operation.state}
              </span>
            </div>
            <p className="merlin-metadata">{operation.explanation}</p>
            {operation.recoveryDetail ? (
              <p className="merlin-metadata">{operation.recoveryDetail}</p>
            ) : null}
            <p className="merlin-metadata">
              {operation.snapshotAvailable ? "Recovery snapshot preserved." : "No snapshot."}{" "}
              {operation.stagingAvailable ? "Staged copy preserved." : "No staged copy."}
            </p>
            {operation.canDiscard ? (
              <Dialog
                open={discardId === operation.operationId}
                onOpenChange={(open) => setDiscardId(open ? operation.operationId : null)}
                trigger={
                  <Button type="button" size="sm" variant="outline" disabled={busy}>
                    Discard unused record
                  </Button>
                }
                title="Discard the unused prepared operation?"
                description="This record never started a file write. Merlin revalidates both copies first, then removes only the unused operation record. No document is deleted or changed."
                footer={
                  <Button
                    type="button"
                    onClick={() => void discard(operation.operationId)}
                    disabled={busy}
                  >
                    Discard record
                  </Button>
                }
              >
                <p className="merlin-reading">
                  This operation is in the prepared state, so no staging, replacement, or recovery
                  snapshot has been written.
                </p>
              </Dialog>
            ) : null}
          </li>
        ))}
      </ul>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      {announcement ? (
        <p className="merlin-status" data-kind="success" role="status">
          {announcement}
        </p>
      ) : null}
    </section>
  )
}
