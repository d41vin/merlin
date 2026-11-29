import { useEffect, useMemo, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import type {
  DocsConflictAction,
  DocsConflictDetail,
  DocsConflictResolution,
  DocsConflictVersion,
} from "@/docs/model"
import type { DocsStore } from "@/docs/store"
import { classifyMarkdown, requiresSourceFallback, type MarkdownFeature } from "@/markdown/fixtures"
import { DocumentRenderer } from "@/markdown/renderer"

interface DocsConflictResolutionProps {
  projectId: string
  conflictId: string
  store: DocsStore
  onClose: () => void
  onResolved: (resolution: DocsConflictResolution) => void
}

type LoadState = "loading" | "ready" | "error"
type ViewMode = "source" | "preview"

const ACTION_LABELS: Record<DocsConflictAction, string> = {
  keep_repository: "Keep repository version",
  keep_backup: "Keep backup version",
  save_both: "Save both as separate copies",
  resolved_content: "Save resolved version",
}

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

function shortHash(value: string | null): string {
  return value ? value.slice(0, 8) : "missing"
}

function conflictKind(relativePath: string): "markdown" | "mdx" | "file" {
  if (/\.mdx$/i.test(relativePath)) return "mdx"
  if (/\.(md|markdown)$/i.test(relativePath)) return "markdown"
  return "file"
}

function formatBytes(value: number): string {
  if (value < 1024) return `${value} B`
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`
  return `${(value / (1024 * 1024)).toFixed(1)} MB`
}

function conflictAnnouncement(resolution: DocsConflictResolution): string {
  const base = `Conflict resolved using ${ACTION_LABELS[resolution.action].toLowerCase()}.`
  if (resolution.savedPath) {
    return `${base} The backup version was preserved as ${resolution.savedPath}.`
  }
  return `${base} The last-synced baseline now matches both copies.`
}

export function DocsConflictResolution({
  projectId,
  conflictId,
  store,
  onClose,
  onResolved,
}: DocsConflictResolutionProps) {
  const [detail, setDetail] = useState<DocsConflictDetail | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [loadError, setLoadError] = useState<string | null>(null)
  const [confirm, setConfirm] = useState<DocsConflictAction | null>(null)
  const [resolving, setResolving] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [announcement, setAnnouncement] = useState<string | null>(null)
  const [editorOpen, setEditorOpen] = useState(false)
  const [resolvedContent, setResolvedContent] = useState("")
  const headingRef = useRef<HTMLHeadingElement>(null)

  useEffect(() => {
    let active = true
    setLoadState("loading")
    setDetail(null)
    setLoadError(null)
    setError(null)
    setAnnouncement(null)
    setConfirm(null)
    setEditorOpen(false)
    store
      .getConflictDetail(projectId, conflictId)
      .then((next) => {
        if (!active) return
        setDetail(next)
        setResolvedContent(next.repository.source ?? next.backup.source ?? "")
        setLoadState("ready")
      })
      .catch(() => {
        if (!active) return
        setLoadState("error")
        setLoadError(
          "This conflict could not be loaded. It may already be resolved, or the Docs root or Project Store backup may be unavailable.",
        )
      })
    return () => {
      active = false
    }
  }, [store, projectId, conflictId])

  useEffect(() => {
    if (loadState === "ready") headingRef.current?.focus()
  }, [loadState])

  const resolvedBytes = useMemo(
    () => new TextEncoder().encode(resolvedContent).length,
    [resolvedContent],
  )
  const resolveTooLarge = resolvedBytes > 2 * 1024 * 1024

  async function execute(action: DocsConflictAction) {
    if (!detail) return
    setResolving(true)
    setError(null)
    setAnnouncement(null)
    try {
      const resolution = await store.resolveConflict(
        projectId,
        conflictId,
        action,
        detail.repositoryHash,
        detail.backupHash,
        action === "resolved_content" ? resolvedContent : null,
      )
      setConfirm(null)
      setAnnouncement(conflictAnnouncement(resolution))
      onResolved(resolution)
    } catch {
      setConfirm(null)
      setError(
        "The conflict could not be resolved. No copy was overwritten; check changes and review both versions again.",
      )
    } finally {
      setResolving(false)
    }
  }

  function can(action: DocsConflictAction): boolean {
    return detail?.availableActions.includes(action) ?? false
  }

  return (
    <section
      className="merlin-conflict-resolution"
      aria-label={`Conflict resolution: ${detail?.relativePath ?? "loading"}`}
    >
      <div className="merlin-conflict-header">
        <div className="merlin-conflict-heading">
          <h3 className="merlin-section-title merlin-conflict-title" tabIndex={-1} ref={headingRef}>
            Conflict: {detail?.relativePath ?? "loading"}
          </h3>
          {detail ? (
            <p className="merlin-metadata">
              Unresolved since {new Date(detail.createdAt).toLocaleString()} · repository{" "}
              {shortHash(detail.repositoryHash)} · backup {shortHash(detail.backupHash)} · base{" "}
              {shortHash(detail.baseHash)}
            </p>
          ) : null}
        </div>
        <Button type="button" variant="outline" size="sm" onClick={onClose}>
          Back to Docs
        </Button>
      </div>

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
      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading conflict versions
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {loadError}
        </p>
      ) : detail ? (
        <>
          {detail.contextReason ? (
            <p className="merlin-status" data-kind="warning" role="status">
              {detail.contextReason}
            </p>
          ) : (
            <p className="merlin-metadata">
              Repository context matches {detail.currentBranch ?? "detached HEAD"} at{" "}
              {shortHash(detail.currentHead)}.
            </p>
          )}

          <div className="merlin-conflict-columns">
            <ConflictVersionPanel
              title="Repository version"
              version={detail.repository}
              kind={conflictKind(detail.relativePath)}
            />
            <ConflictVersionPanel
              title="Backup version"
              version={detail.backup}
              kind={conflictKind(detail.relativePath)}
            />
          </div>

          <details className="merlin-conflict-base">
            <summary>Base version (hash {shortHash(detail.baseHash)})</summary>
            {detail.base.source !== null ? (
              <pre className="merlin-docs-source" tabIndex={0} aria-label="Base version source">
                {detail.base.source}
              </pre>
            ) : (
              <p className="merlin-metadata">
                {detail.base.reason ?? "The base version content is not retained."}
              </p>
            )}
          </details>

          <div className="merlin-conflict-actions" role="group" aria-label="Conflict actions">
            <Dialog
              open={confirm === "keep_repository"}
              onOpenChange={(open) => setConfirm(open ? "keep_repository" : null)}
              trigger={
                <Button type="button" disabled={!can("keep_repository") || resolving}>
                  Keep repository version
                </Button>
              }
              title="Keep the repository version?"
              description="The repository version replaces the Project Store backup copy. Both current versions are checkpointed first; the baseline advances only after the write verifies."
              footer={
                <Button
                  type="button"
                  onClick={() => void execute("keep_repository")}
                  disabled={resolving}
                >
                  Keep repository version
                </Button>
              }
            >
              <p className="merlin-reading">
                Repository hash {shortHash(detail.repositoryHash)} · backup hash{" "}
                {shortHash(detail.backupHash)}
              </p>
            </Dialog>

            <Dialog
              open={confirm === "keep_backup"}
              onOpenChange={(open) => setConfirm(open ? "keep_backup" : null)}
              trigger={
                <Button
                  type="button"
                  variant="outline"
                  disabled={!can("keep_backup") || resolving}
                >
                  Keep backup version
                </Button>
              }
              title="Keep the backup version?"
              description="The Project Store backup version replaces the repository copy. Both current versions are checkpointed first; the baseline advances only after the write verifies."
              footer={
                <Button
                  type="button"
                  onClick={() => void execute("keep_backup")}
                  disabled={resolving}
                >
                  Keep backup version
                </Button>
              }
            >
              <p className="merlin-reading">
                Backup hash {shortHash(detail.backupHash)} · repository hash{" "}
                {shortHash(detail.repositoryHash)}
              </p>
            </Dialog>

            <Dialog
              open={confirm === "save_both"}
              onOpenChange={(open) => setConfirm(open ? "save_both" : null)}
              trigger={
                <Button type="button" variant="outline" disabled={!can("save_both") || resolving}>
                  Save both as separate copies
                </Button>
              }
              title="Save both versions?"
              description="The repository version stays at its path. The backup version is saved as a new document in the repository, then both originals are synchronized to the repository version. Neither original content is lost."
              footer={
                <Button type="button" onClick={() => void execute("save_both")} disabled={resolving}>
                  Save both versions
                </Button>
              }
            >
              <p className="merlin-reading">
                The new document keeps the backup bytes with a distinct name. A revision checkpoint
                is created for both original copies before any write.
              </p>
            </Dialog>

            <Button
              type="button"
              variant="outline"
              onClick={() => setEditorOpen((open) => !open)}
              disabled={!can("resolved_content") || resolving}
              aria-expanded={editorOpen}
            >
              Compare and resolve
            </Button>
          </div>

          {detail.availableActions.length === 0 ? (
            <p className="merlin-status" data-kind="warning" role="status">
              No resolution action is available until both copies are revalidated. Check changes
              and review the conflict again.
            </p>
          ) : null}

          {editorOpen && can("resolved_content") ? (
            <div className="merlin-conflict-editor">
              <Label htmlFor="conflict-resolved-content">Resolved content</Label>
              <Textarea
                id="conflict-resolved-content"
                rows={14}
                value={resolvedContent}
                onChange={(event) => setResolvedContent(event.target.value)}
                spellCheck={false}
              />
              <p className="merlin-metadata">
                {formatBytes(resolvedBytes)} of 2 MiB. This content is written to both copies after
                checkpoints; the baseline advances only after the write verifies.
              </p>
              {resolveTooLarge ? (
                <p className="merlin-status" data-kind="error" role="alert">
                  The resolved content exceeds the 2 MiB document limit.
                </p>
              ) : null}
              <Dialog
                open={confirm === "resolved_content"}
                onOpenChange={(open) => setConfirm(open ? "resolved_content" : null)}
                trigger={
                  <Button
                    type="button"
                    disabled={resolving || resolveTooLarge}
                  >
                    Save resolved version
                  </Button>
                }
                title="Save the resolved version?"
                description="The resolved content replaces both copies after revision checkpoints. The baseline advances only after the writes verify."
                footer={
                  <Button
                    type="button"
                    onClick={() => void execute("resolved_content")}
                    disabled={resolving}
                  >
                    Save resolved version
                  </Button>
                }
              >
                <p className="merlin-reading">
                  Repository hash {shortHash(detail.repositoryHash)} · backup hash{" "}
                  {shortHash(detail.backupHash)}
                </p>
              </Dialog>
            </div>
          ) : null}
        </>
      ) : null}
    </section>
  )
}

function ConflictVersionPanel({
  title,
  version,
  kind,
}: {
  title: string
  version: DocsConflictVersion
  kind: "markdown" | "mdx" | "file"
}) {
  const [mode, setMode] = useState<ViewMode>("source")
  const fallback = version.source ? fallbackFeatures(version.source) : []
  const canPreview =
    version.source !== null && kind !== "mdx" && kind !== "file" && !requiresSourceFallback(version.source)

  return (
    <section className="merlin-conflict-version" aria-label={title}>
      <div className="merlin-conflict-version-header">
        <h4 className="merlin-label">{title}</h4>
        <span className="merlin-metadata">
          {shortHash(version.contentHash)}
          {version.sizeBytes !== null ? ` · ${formatBytes(version.sizeBytes)}` : ""}
        </span>
      </div>
      {version.source === null ? (
        <p className="merlin-status" data-kind="warning" role="status">
          {version.reason ?? "This version is not available as text."}
        </p>
      ) : (
        <>
          {kind === "mdx" ? (
            <p className="merlin-metadata">MDX is shown as inert source and is never executed.</p>
          ) : fallback.length > 0 ? (
            <p className="merlin-metadata">
              Source fallback for {fallback.join(", ")}. Merlin shows the exact source without
              executing it.
            </p>
          ) : null}
          {canPreview ? (
            <div className="merlin-docs-view-toggle" role="group" aria-label={`${title} view`}>
              <Button
                type="button"
                size="sm"
                variant={mode === "source" ? "secondary" : "ghost"}
                aria-pressed={mode === "source"}
                onClick={() => setMode("source")}
              >
                Source
              </Button>
              <Button
                type="button"
                size="sm"
                variant={mode === "preview" ? "secondary" : "ghost"}
                aria-pressed={mode === "preview"}
                onClick={() => setMode("preview")}
              >
                Preview
              </Button>
            </div>
          ) : null}
          {mode === "preview" && canPreview ? (
            <div className="merlin-docs-preview">
              <DocumentRenderer source={version.source} />
            </div>
          ) : (
            <pre
              className="merlin-docs-source"
              tabIndex={0}
              aria-label={`${title} source`}
            >
              {version.source}
            </pre>
          )}
        </>
      )}
      {!version.matchesConflict && version.present ? (
        <p className="merlin-status" data-kind="warning" role="status">
          {version.reason ?? "This copy changed after the conflict was recorded."}
        </p>
      ) : null}
    </section>
  )
}
