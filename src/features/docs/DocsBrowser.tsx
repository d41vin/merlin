import { useCallback, useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import {
  formatFileSize,
  isMarkdownFamily,
  type DocsConflictSummary,
  type DocsDocument,
  type DocsFileSummary,
  type DocsManifest,
  type DocsPendingChangeKind,
  type DocsReconciliationStatus,
  type DocsRecoveryOperation,
  type DocsTrashEntry,
} from "@/docs/model"
import { createDocsStore, type DocsStore } from "@/docs/store"
import { DocsConflictResolution } from "@/features/docs/DocsConflictResolution"
import { DocsAttachmentsPanel } from "@/features/docs/DocsAttachmentsPanel"
import { DocsCreateActions, type DocsCreateResult } from "@/features/docs/DocsCreateActions"
import { DocsNavigation } from "@/features/docs/DocsNavigation"
import { DocsRecoveryPanel } from "@/features/docs/DocsRecoveryPanel"
import { DocsTrashPanel } from "@/features/docs/DocsTrashPanel"
import { classifyMarkdown, requiresSourceFallback, type MarkdownFeature } from "@/markdown/fixtures"
import { DocumentRenderer } from "@/markdown/renderer"

interface DocsBrowserProps {
  projectId: string
  store?: DocsStore
  onEdit?: (relativePath: string) => void
  onSynced?: () => void
}

export function DocsBrowser({
  projectId,
  store: providedStore,
  onEdit,
  onSynced,
}: DocsBrowserProps) {
  const [store] = useState(() => providedStore ?? createDocsStore())
  if (store.kind === "browser-unavailable") {
    return (
      <section className="merlin-docs-browser" aria-label="Docs browser">
        <p className="merlin-status" data-kind="warning" role="status">
          Docs browsing is only available in the Merlin desktop application.
        </p>
      </section>
    )
  }
  return (
    <NativeDocsBrowser
      projectId={projectId}
      store={store}
      onEdit={onEdit}
      onSynced={onSynced}
    />
  )
}

type LoadState = "loading" | "ready" | "error"
type ReaderState = "idle" | "loading" | "ready" | "error"
type ViewMode = "preview" | "source"

const FALLBACK_FEATURES: MarkdownFeature[] = [
  "frontmatter",
  "html",
  "mdx",
  "images",
  "crlf",
  "custom-container",
]

function fallbackFeatures(source: string): MarkdownFeature[] {
  return classifyMarkdown(source).filter((feature) => FALLBACK_FEATURES.includes(feature))
}

function formatTimestamp(value: string | null): string {
  if (!value) return "Never refreshed"
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return "Refresh time unavailable"
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed)
}

const PENDING_KIND_LABELS: Record<DocsPendingChangeKind, string> = {
  added: "Added",
  modified: "Modified",
  missing: "Missing",
}

function shortHash(value: string | null): string {
  return value ? value.slice(0, 8) : "missing"
}

function contextWarning(status: DocsReconciliationStatus): string {
  if (!status.docsRootAvailable) {
    return "The Docs root is unavailable. The previous manifest and pending view are retained; absence is not deletion."
  }
  if (status.contextStatus === "unavailable") {
    return "Git context is unavailable, so Merlin cannot confirm the repository branch. Automatic propagation is paused."
  }
  if (status.contextChanged) {
    const from =
      status.lastObservedBranch ??
      (status.lastObservedHead ? "detached HEAD" : "an unknown context")
    const to = status.currentBranch ?? "detached HEAD"
    return `Repository context changed from ${from} to ${to}. Automatic propagation is paused until the pending changes are reviewed.`
  }
  return "Reconciliation is paused."
}

function NativeDocsBrowser({
  projectId,
  store,
  onEdit,
  onSynced,
}: {
  projectId: string
  store: DocsStore
  onEdit?: (relativePath: string) => void
  onSynced?: () => void
}) {
  const [manifest, setManifest] = useState<DocsManifest | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [reconciling, setReconciling] = useState(false)
  const [reconciliation, setReconciliation] = useState<DocsReconciliationStatus | null>(null)
  const [conflicts, setConflicts] = useState<DocsConflictSummary[]>([])
  const [recovery, setRecovery] = useState<DocsRecoveryOperation[]>([])
  const [trash, setTrash] = useState<DocsTrashEntry[]>([])
  const [conflictId, setConflictId] = useState<string | null>(null)
  const [deleting, setDeleting] = useState(false)
  const [ackOpen, setAckOpen] = useState(false)
  const [propagating, setPropagating] = useState(false)
  const [announcementKind, setAnnouncementKind] = useState<"success" | "warning">("success")
  const [scanError, setScanError] = useState<string | null>(null)
  const [announcement, setAnnouncement] = useState<string | null>(null)
  const [selectedPath, setSelectedPath] = useState<string | null>(null)
  const [activeDocument, setActiveDocument] = useState<DocsDocument | null>(null)
  const [readerState, setReaderState] = useState<ReaderState>("idle")
  const [readerError, setReaderError] = useState<string | null>(null)
  const [viewMode, setViewMode] = useState<ViewMode>("preview")
  const conflictRefs = useRef(new Map<string, HTMLButtonElement>())
  const checkChangesRef = useRef<HTMLButtonElement>(null)
  const readRequest = useRef(0)

  const selectedFile =
    manifest?.files.find((file) => file.relativePath === selectedPath) ?? null

  const handleReconcile = useCallback(
    async (announce: boolean) => {
      setReconciling(true)
      setScanError(null)
      try {
        const result = await store.reconcile(projectId)
        if (result.manifest) {
          setManifest(result.manifest)
        }
        setReconciliation(result.status)
        setConflicts(await store.listConflicts(projectId).catch(() => []))
        setRecovery(await store.listRecovery(projectId).catch(() => []))
        setTrash(await store.listTrash(projectId).catch(() => []))
        setLoadState("ready")
        if (announce) {
          const total =
            result.status.pendingAdded +
            result.status.pendingModified +
            result.status.pendingMissing
          setAnnouncement(
            total > 0
              ? `Reconciliation found ${total} pending ${total === 1 ? "change" : "changes"}.`
              : "Reconciliation checked. No pending changes were found.",
          )
        }
      } catch {
        setScanError(
          "Changes could not be checked. The previous manifest is retained; confirm that the Docs root is available.",
        )
        try {
          const next = await store.getManifest(projectId)
          setManifest(next)
          setLoadState("ready")
        } catch {
          setLoadState("error")
        }
      } finally {
        setReconciling(false)
      }
    },
    [store, projectId],
  )

  useEffect(() => {
    let active = true
    store
      .recoverSync(projectId)
      .catch(() => {})
      .finally(() => {
        if (active) void handleReconcile(false)
      })
    return () => {
      active = false
    }
  }, [store, projectId, handleReconcile])

  useEffect(() => {
    let disposed = false
    let timer: number | undefined
    let unlisten: (() => void) | undefined
    store
      .onWatcherHint(() => {
        if (disposed) return
        if (timer !== undefined) window.clearTimeout(timer)
        timer = window.setTimeout(() => {
          void handleReconcile(true)
        }, 500)
      })
      .then((stopListening) => {
        if (disposed) stopListening()
        else unlisten = stopListening
      })
      .catch(() => {})
    return () => {
      disposed = true
      if (timer !== undefined) window.clearTimeout(timer)
      unlisten?.()
    }
  }, [store, handleReconcile])

  useEffect(() => {
    const onVisible = () => {
      if (document.visibilityState !== "visible") return
      store
        .recoverSync(projectId)
        .catch(() => {})
        .finally(() => {
          void handleReconcile(true)
        })
    }
    document.addEventListener("visibilitychange", onVisible)
    return () => document.removeEventListener("visibilitychange", onVisible)
  }, [store, projectId, handleReconcile])

  async function handlePropagate() {
    setPropagating(true)
    setScanError(null)
    setAnnouncement(null)
    try {
      const report = await store.propagate(projectId)
      setReconciliation(report.status)
      setConflicts(report.conflicts)
      setRecovery(await store.listRecovery(projectId).catch(() => []))
      const next = await store.getManifest(projectId).catch(() => null)
      if (next) {
        setManifest(next)
      }
      if (!report.paused) onSynced?.()
      if (report.paused) {
        setAnnouncementKind("warning")
        setAnnouncement(
          `Propagation paused: ${report.pausedReason ?? "the repository context is not safe to propagate."}`,
        )
      } else if (report.conflictsCreated > 0 || report.failed > 0) {
        setAnnouncementKind("warning")
        setAnnouncement(
          `Propagation completed with ${report.conflictsCreated} new ${report.conflictsCreated === 1 ? "conflict" : "conflicts"}. Both copies are preserved.`,
        )
      } else {
        setAnnouncementKind("success")
        setAnnouncement(
          `Propagation complete. ${report.propagatedToBackup} copied to backup, ${report.propagatedToRepository} copied to repository, ${report.synchronized} synchronized.`,
        )
      }
    } catch {
      setScanError(
        "Propagation could not complete. No file was overwritten; review the pending changes and retry.",
      )
    } finally {
      setPropagating(false)
    }
  }

  async function handleConflictResolved(
    resolution: { savedPath: string | null; resolvedHash: string },
  ) {
    setConflictId(null)
    setAnnouncementKind("success")
    setAnnouncement(
      resolution.savedPath
        ? `Conflict resolved. The backup version was preserved as ${resolution.savedPath}.`
        : "Conflict resolved. Both copies now match the verified baseline.",
    )
    await handleReconcile(false)
    onSynced?.()
    window.requestAnimationFrame(() => checkChangesRef.current?.focus())
  }

  function closeConflict() {
    const resolvedId = conflictId
    setConflictId(null)
    if (resolvedId) {
      window.requestAnimationFrame(() => conflictRefs.current.get(resolvedId)?.focus())
    }
  }

  async function handleAcknowledgeContext() {
    setReconciling(true)
    setScanError(null)
    setAnnouncement(null)
    try {
      const result = await store.acknowledgeContext(projectId)
      if (result.manifest) {
        setManifest(result.manifest)
      }
      setReconciliation(result.status)
      setConflicts(await store.listConflicts(projectId).catch(() => []))
      setRecovery(await store.listRecovery(projectId).catch(() => []))
      setTrash(await store.listTrash(projectId).catch(() => []))
      setAckOpen(false)
      setAnnouncementKind("warning")
      setAnnouncement(
        `Repository context confirmed for ${result.status.currentBranch ?? "detached HEAD"}. The backup and baseline are retained; no file was propagated.`,
      )
    } catch {
      setScanError(
        "The repository context could not be confirmed. The previous backup and baseline are retained.",
      )
    } finally {
      setReconciling(false)
    }
  }

  async function handleDelete() {
    if (!selectedFile) return
    setDeleting(true)
    setScanError(null)
    setAnnouncement(null)
    try {
      await store.deleteDocument(
        projectId,
        selectedFile.relativePath,
        selectedFile.contentHash,
      )
      setSelectedPath(null)
      setActiveDocument(null)
      setReaderState("idle")
      setAnnouncementKind("success")
      setAnnouncement(
        `Deleted ${selectedFile.relativePath}. It is recoverable from Trash for 30 days.`,
      )
      await handleReconcile(false)
    } catch {
      setScanError(
        "Deletion could not complete. No copy was overwritten; check changes and review Trash.",
      )
    } finally {
      setDeleting(false)
    }
  }

  async function handleCreated(result: DocsCreateResult) {
    setAnnouncement(null)
    setAnnouncement(
      `Created ${result.kind} ${result.relativePath} in the ${result.activeSide.replaceAll("_", " ")}.`,
    )
    if (result.kind === "file") onEdit?.(result.relativePath)
    try {
      const reconciled = await store.reconcile(projectId)
      if (reconciled.manifest) {
        setManifest(reconciled.manifest)
      }
      setReconciliation(reconciled.status)
    } catch {
      setScanError(
        "The item was created, but reconciliation could not refresh the manifest. Check changes manually.",
      )
    }
  }

  async function openFile(file: DocsFileSummary) {
    readRequest.current += 1
    const request = readRequest.current
    setSelectedPath(file.relativePath)
    setActiveDocument(null)
    setReaderError(null)
    setReaderState("idle")
    if (!isMarkdownFamily(file) || file.status !== "present") return
    setReaderState("loading")
    try {
      const next = await store.readDocument(projectId, file.relativePath)
      if (request !== readRequest.current) return
      setActiveDocument(next)
      setViewMode(
        next.kind === "mdx" || requiresSourceFallback(next.source) ? "source" : "preview",
      )
      setReaderState("ready")
    } catch {
      if (request !== readRequest.current) return
      setReaderState("error")
      setReaderError(
        "This document could not be read. Merlin does not treat an unreadable file as empty.",
      )
    }
  }

  const canPreview =
    activeDocument !== null &&
    activeDocument.kind !== "mdx" &&
    !requiresSourceFallback(activeDocument.source)
  const fallback = activeDocument ? fallbackFeatures(activeDocument.source) : []
  const pendingTotal = reconciliation
    ? reconciliation.pendingAdded +
      reconciliation.pendingModified +
      reconciliation.pendingMissing
    : 0
  const canPropagate =
    manifest?.docsRootKind === "repository" &&
    reconciliation !== null &&
    reconciliation.docsRootAvailable &&
    !reconciliation.contextPaused &&
    pendingTotal > 0

  return (
    <section className="merlin-docs-browser" aria-label="Docs browser">
      <div className="merlin-docs-toolbar">
        <h3 className="merlin-section-title">Docs</h3>
        <div className="merlin-docs-toolbar-actions">
          <span className="merlin-metadata">
            {manifest
              ? `${manifest.files.length} ${manifest.files.length === 1 ? "entry" : "entries"} · ${formatTimestamp(manifest.scannedAt)}`
              : "Manifest not loaded"}
          </span>
          <Button
            type="button"
            size="sm"
            variant="outline"
            ref={checkChangesRef}
            onClick={() => void handleReconcile(true)}
            disabled={reconciling}
          >
            {reconciling ? "Checking changes…" : "Check changes"}
          </Button>
          <DocsCreateActions projectId={projectId} store={store} onCreated={handleCreated} />
        </div>
      </div>

      {scanError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {scanError}
        </p>
      ) : null}
      {announcement ? (
        <p className="merlin-status" data-kind={announcementKind} role="status">
          {announcement}
        </p>
      ) : null}

      {reconciliation ? (
        <section className="merlin-docs-reconciliation" aria-label="Docs reconciliation">
          <div className="merlin-docs-reconciliation-header">
            <h4 className="merlin-label">Reconciliation</h4>
            <div className="merlin-docs-reconciliation-actions">
              {manifest?.docsRootKind === "repository" ? (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => void handlePropagate()}
                  disabled={!canPropagate || propagating || reconciling}
                >
                  {propagating ? "Propagating…" : "Propagate safe changes"}
                </Button>
              ) : null}
              <span className="merlin-metadata">
                Checked {formatTimestamp(reconciliation.lastReconciledAt)}
              </span>
            </div>
          </div>
          {reconciliation.contextChanged || reconciliation.contextPaused ? (
            <div className="merlin-docs-context-warning">
              <p className="merlin-status" data-kind="warning" role="status">
                {contextWarning(reconciliation)}
              </p>
              {reconciliation.contextChanged && reconciliation.currentHead ? (
                <Dialog
                  open={ackOpen}
                  onOpenChange={setAckOpen}
                  trigger={
                    <Button type="button" size="sm" variant="outline" disabled={reconciling}>
                      Use this branch context
                    </Button>
                  }
                  title="Confirm the new repository context?"
                  description="Merlin records the current repository HEAD and branch as the new context. The Project Store backup, previous baseline, and pending changes are retained. No file is copied or deleted by this confirmation."
                  footer={
                    <Button
                      type="button"
                      onClick={() => void handleAcknowledgeContext()}
                      disabled={reconciling}
                    >
                      Confirm context
                    </Button>
                  }
                >
                  <p className="merlin-reading">
                    Files that existed only on the previous branch are not recreated automatically.
                    Review pending changes and propagate explicitly.
                  </p>
                </Dialog>
              ) : null}
            </div>
          ) : reconciliation.contextStatus !== "not_applicable" ? (
            <p className="merlin-metadata">
              Repository context matches the last observed branch.
            </p>
          ) : null}
          {reconciliation.pendingAdded +
            reconciliation.pendingModified +
            reconciliation.pendingMissing >
          0 ? (
            <div className="merlin-docs-pending">
              <p className="merlin-metadata">
                Pending: {reconciliation.pendingAdded} added ·{" "}
                {reconciliation.pendingModified} modified · {reconciliation.pendingMissing} missing.
                Missing files are ambiguous, not deletions. Propagation never deletes files.
              </p>
              <ul className="merlin-docs-pending-list" aria-label="Pending Docs changes">
                {reconciliation.items.map((item) => (
                  <li key={`${item.kind}:${item.relativePath}`}>
                    <span className="merlin-docs-pending-path">{item.relativePath}</span>
                    <span className="merlin-docs-pending-kind">
                      {PENDING_KIND_LABELS[item.kind]}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          ) : !reconciliation.contextPaused ? (
            <p className="merlin-metadata">No pending changes since the last reconciled state.</p>
          ) : null}
          {conflicts.length > 0 ? (
            <div className="merlin-docs-conflicts">
              <p className="merlin-metadata">
                {conflicts.length} open{" "}
                {conflicts.length === 1 ? "conflict" : "conflicts"}. Both copies are preserved;
                review each conflict before choosing a resolution.
              </p>
              <ul className="merlin-docs-conflict-list" aria-label="Docs conflicts">
                {conflicts.map((conflict) => (
                  <li key={conflict.id}>
                    <div className="merlin-docs-conflict-summary">
                      <span className="merlin-docs-pending-path">{conflict.relativePath}</span>
                      <span className="merlin-docs-conflict-meta">
                        repo {shortHash(conflict.repositoryHash)} · backup{" "}
                        {shortHash(conflict.backupHash)} · base {shortHash(conflict.baseHash)}
                      </span>
                    </div>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      ref={(element) => {
                        if (element) conflictRefs.current.set(conflict.id, element)
                        else conflictRefs.current.delete(conflict.id)
                      }}
                      onClick={() => setConflictId(conflict.id)}
                    >
                      Review conflict
                    </Button>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
          <DocsRecoveryPanel
            projectId={projectId}
            store={store}
            operations={recovery}
            onChanged={() => handleReconcile(false)}
            onAnnounce={(message, kind) => {
              setAnnouncementKind(kind)
              setAnnouncement(message)
            }}
          />
        </section>
      ) : null}

      <DocsTrashPanel
        projectId={projectId}
        store={store}
        entries={trash}
        onChanged={() => handleReconcile(false)}
        onAnnounce={(message, kind) => {
          setAnnouncementKind(kind)
          setAnnouncement(message)
        }}
      />

      {conflictId ? (
        <DocsConflictResolution
          projectId={projectId}
          conflictId={conflictId}
          store={store}
          onClose={closeConflict}
          onResolved={handleConflictResolved}
        />
      ) : loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading Docs reconciliation
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          The Docs manifest could not be loaded. Check changes after confirming the Docs root.
        </p>
      ) : manifest && manifest.files.length === 0 && manifest.folders.length === 0 ? (
        <p className="merlin-reading">
          No entries in this Docs root yet. Add Markdown files in the repository or Project Store,
          then check changes. Merlin does not scan outside the confirmed Docs root.
        </p>
      ) : (
        <div className="merlin-docs-layout">
          <DocsNavigation
            manifest={manifest}
            selectedPath={selectedPath}
            onOpenFile={(file) => void openFile(file)}
          />

          <section className="merlin-docs-reader" aria-label="Document reader">
            {selectedFile ? (
              <>
                <div className="merlin-docs-reader-header">
                  <div className="merlin-docs-reader-title">
                    <h4 className="merlin-docs-document-title">{selectedFile.relativePath}</h4>
                    <p className="merlin-metadata">
                      {formatFileSize(selectedFile.sizeBytes)} · Modified{" "}
                      {formatTimestamp(selectedFile.modifiedAt)}
                    </p>
                  </div>
                  {readerState === "ready" && activeDocument ? (
                    <div className="merlin-docs-reader-actions">
                      {canPreview ? (
                        <div
                          className="merlin-docs-view-toggle"
                          role="group"
                          aria-label="Document view"
                        >
                          <Button
                            type="button"
                            size="sm"
                            variant={viewMode === "preview" ? "secondary" : "ghost"}
                            aria-pressed={viewMode === "preview"}
                            onClick={() => setViewMode("preview")}
                          >
                            Preview
                          </Button>
                          <Button
                            type="button"
                            size="sm"
                            variant={viewMode === "source" ? "secondary" : "ghost"}
                            aria-pressed={viewMode === "source"}
                            onClick={() => setViewMode("source")}
                          >
                            Source
                          </Button>
                        </div>
                      ) : (
                        <span className="merlin-metadata">Source only</span>
                      )}
                      {onEdit &&
                      selectedFile.kind !== "file" &&
                      selectedFile.status === "present" ? (
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          onClick={() => onEdit(selectedFile.relativePath)}
                        >
                          Edit
                        </Button>
                      ) : null}
                      {selectedFile.kind !== "file" && selectedFile.status === "present" ? (
                        <Dialog
                          trigger={
                            <Button type="button" size="sm" variant="outline" disabled={deleting}>
                              Delete
                            </Button>
                          }
                          title={`Move ${selectedFile.relativePath} to Trash?`}
                          description="Merlin keeps a verified trash copy and a revision checkpoint for 30 days, then removes the active Docs copy. Restore is available from Trash. Merlin never treats absence as deletion outside this explicit action."
                          footer={
                            <Button
                              type="button"
                              variant="destructive"
                              onClick={() => void handleDelete()}
                              disabled={deleting}
                            >
                              {deleting ? "Moving to Trash…" : "Move to Trash"}
                            </Button>
                          }
                        >
                          <p className="merlin-reading">
                            The repository and Project Store backup copies are removed only after
                            the trash copy is durable. Restore writes the document back without
                            overwriting an existing file.
                          </p>
                        </Dialog>
                      ) : null}
                    </div>
                  ) : null}
                </div>

                {selectedFile.kind === "file" ? (
                  <p className="merlin-reading">
                    This file lives in the Docs root but is not a Markdown document, so Merlin does
                    not open it in the document reader.
                  </p>
                ) : selectedFile.status === "missing" ? (
                  <p className="merlin-status" data-kind="warning" role="status">
                    This document was not found when the manifest was last refreshed. Merlin does
                    not treat absence as deletion; refresh after the file or repository is
                    available again.
                  </p>
                ) : selectedFile.status === "too_large" ? (
                  <p className="merlin-status" data-kind="warning" role="status">
                    This document is larger than the 2 MiB read-only limit. Merlin does not
                    truncate or rewrite it.
                  </p>
                ) : selectedFile.status === "invalid_encoding" ? (
                  <p className="merlin-status" data-kind="warning" role="status">
                    This document is not valid UTF-8. Merlin does not guess an encoding or rewrite
                    the source.
                  </p>
                ) : selectedFile.status === "unsupported_link" ? (
                  <p className="merlin-status" data-kind="warning" role="status">
                    This entry is a symbolic link or junction. Merlin does not follow links out of
                    the Docs root.
                  </p>
                ) : selectedFile.status === "unreadable" ? (
                  <p className="merlin-status" data-kind="warning" role="status">
                    This document could not be read. Merlin does not treat an unreadable file as
                    empty.
                  </p>
                ) : readerState === "loading" ? (
                  <p className="merlin-status" data-kind="pending" role="status">
                    Loading document
                  </p>
                ) : readerState === "error" ? (
                  <p className="merlin-status" data-kind="error" role="alert">
                    {readerError}
                  </p>
                ) : activeDocument ? (
                  <>
                    {activeDocument.kind === "mdx" ? (
                      <p className="merlin-metadata">
                        MDX is shown as inert source and is never executed.
                      </p>
                    ) : fallback.length > 0 ? (
                      <p className="merlin-metadata">
                        Source fallback for {fallback.join(", ")}. Merlin shows the exact source
                        without executing it.
                      </p>
                    ) : null}
                    {viewMode === "source" || !canPreview ? (
                      <pre
                        className="merlin-docs-source"
                        data-docs-source="exact"
                        tabIndex={0}
                        aria-label="Document source"
                      >
                        {activeDocument.source}
                      </pre>
                    ) : (
                      <div className="merlin-docs-preview">
                        <DocumentRenderer source={activeDocument.source} />
                      </div>
                    )}
                  </>
                ) : null}
              </>
            ) : (
              <p className="merlin-reading">
                Select a Markdown document from the tree or the recent list to read it. Merlin saves
                to the active copy; external changes are reported for reconciliation but are not
                copied or deleted in this milestone.
              </p>
            )}
          </section>
        </div>
      )}

      <DocsAttachmentsPanel
        projectId={projectId}
        documentPath={activeDocument?.relativePath ?? selectedPath}
        store={store}
        onAnnounce={(message, kind) => {
          setAnnouncementKind(kind)
          setAnnouncement(message)
        }}
      />
    </section>
  )
}
