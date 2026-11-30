import { useCallback, useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import type { DocsEditorDocument } from "@/docs/model"
import { createDocsStore, type DocsStore } from "@/docs/store"
import { requiresSourceFallback } from "@/markdown/fixtures"
import {
  createMilkdownEditor,
  probeMilkdown,
  type ActiveMilkdownEditor,
} from "@/markdown/milkdown"

interface DocsEditorProps {
  projectId: string
  relativePath: string
  store?: DocsStore
  onClose: () => void
  closeLabel?: string
}

type LoadState = "loading" | "ready" | "error"
type EditorMode = "probing" | "rich" | "source"
type SaveState = "saved" | "unsaved" | "saving" | "error"

const SIDE_LABELS = {
  repository: "Repository",
  backup: "Project Store backup",
  project_store: "Project Store",
} as const

function formatSavedAt(value: string | null): string {
  if (!value) return "Not saved in Merlin yet"
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return "Save time unavailable"
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed)
}

function errorCode(error: unknown): string | null {
  if (typeof error !== "object" || error === null || !("code" in error)) return null
  const code = (error as { code?: unknown }).code
  return typeof code === "string" ? code : null
}

function hasMixedLineEndings(source: string): boolean {
  if (/\r(?!\n)/.test(source)) return true
  if (!source.includes("\r\n")) return false
  return /(^|[^\r])\n/.test(source)
}

function saveErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "save_blocked":
      return "The active copy changed or became unavailable after you opened it. Merlin did not overwrite the file and preserved your editor buffer."
    case "path_unavailable":
      return "The active copy is no longer available. Merlin did not overwrite anything and kept your editor buffer."
    case "docs_edit":
      return "This document cannot be saved in its current state. Merlin kept your editor buffer."
    default:
      return "The document could not be saved. Your edits are still in the editor."
  }
}

function openErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "docs_edit":
      return "This document cannot be edited. A repository project requires a Project Store backup, and the file must be an available Markdown document within the size limit."
    case "path_unavailable":
      return "The active document copy is unavailable. Merlin did not change anything."
    default:
      return "The document could not be opened for editing. Merlin did not change the active copy."
  }
}

export function DocsEditor({
  projectId,
  relativePath,
  store: providedStore,
  onClose,
  closeLabel = "Close editor",
}: DocsEditorProps) {
  const [store] = useState(() => providedStore ?? createDocsStore())
  if (store.kind === "browser-unavailable") {
    return (
      <section className="merlin-docs-editor" aria-label="Document editor">
        <p className="merlin-status" data-kind="warning" role="status">
          Editing is only available in the Merlin desktop application.
        </p>
      </section>
    )
  }
  return (
    <NativeDocsEditor
      projectId={projectId}
      relativePath={relativePath}
      store={store}
      onClose={onClose}
      closeLabel={closeLabel}
    />
  )
}

function NativeDocsEditor({
  projectId,
  relativePath,
  store,
  onClose,
  closeLabel,
}: {
  projectId: string
  relativePath: string
  store: DocsStore
  onClose: () => void
  closeLabel: string
}) {
  const [document, setDocument] = useState<DocsEditorDocument | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [openError, setOpenError] = useState<string | null>(null)
  const [mode, setMode] = useState<EditorMode>("probing")
  const [buffer, setBuffer] = useState("")
  const [dirty, setDirty] = useState(false)
  const [saveState, setSaveState] = useState<SaveState>("saved")
  const [saveError, setSaveError] = useState<string | null>(null)
  const [backupPending, setBackupPending] = useState(false)
  const [lastSavedAt, setLastSavedAt] = useState<string | null>(null)
  const [saveTick, setSaveTick] = useState(0)
  const bufferRef = useRef("")
  const savedContentRef = useRef("")
  const savedHashRef = useRef("")
  const saveInFlight = useRef(false)
  const hostRef = useRef<HTMLDivElement | null>(null)
  const sourceRef = useRef<HTMLTextAreaElement | null>(null)
  const sectionRef = useRef<HTMLElement | null>(null)
  const readOnly = document ? hasMixedLineEndings(document.source) : false

  useEffect(() => {
    sectionRef.current?.focus()
  }, [projectId, relativePath])

  useEffect(() => {
    let active = true
    setLoadState("loading")
    setDocument(null)
    setMode("probing")
    setOpenError(null)
    setSaveError(null)
    setDirty(false)
    store
      .openDocument(projectId, relativePath)
      .then((next) => {
        if (!active) return
        setDocument(next)
        setBuffer(next.source)
        bufferRef.current = next.source
        savedContentRef.current = next.source
        savedHashRef.current = next.contentHash
        setBackupPending(next.backupPending)
        setLastSavedAt(next.lastSavedAt)
        setSaveState("saved")
        if (requiresSourceFallback(next.source)) {
          setMode("source")
          setLoadState("ready")
          return
        }
        probeMilkdown(next.source)
          .then((result) => {
            if (!active) return
            setMode(result.mode === "milkdown" ? "rich" : "source")
            setLoadState("ready")
          })
          .catch(() => {
            if (!active) return
            setMode("source")
            setLoadState("ready")
          })
      })
      .catch((error) => {
        if (!active) return
        setOpenError(openErrorMessage(error))
        setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [store, projectId, relativePath])

  useEffect(() => {
    if (mode !== "rich" || !document || !hostRef.current) return
    let cancelled = false
    let mounted: ActiveMilkdownEditor | null = null
    const host = hostRef.current
    createMilkdownEditor(host, document.source, (markdown) => {
      if (cancelled) return
      bufferRef.current = markdown
      setBuffer(markdown)
      const nextDirty = markdown !== savedContentRef.current
      setDirty(nextDirty)
      setSaveState(nextDirty ? "unsaved" : "saved")
    })
      .then((editor) => {
        if (cancelled) {
          void editor.destroy()
          return
        }
        mounted = editor
        host.querySelector<HTMLElement>("[contenteditable='true']")?.focus()
      })
      .catch(() => {
        if (!cancelled) setMode("source")
      })
    return () => {
      cancelled = true
      if (mounted) void mounted.destroy()
    }
  }, [mode, document])

  useEffect(() => {
    if (mode === "source") sourceRef.current?.focus()
  }, [mode, loadState])

  useEffect(() => {
    if (!dirty) return
    const handler = (event: BeforeUnloadEvent) => {
      event.preventDefault()
      event.returnValue = ""
    }
    window.addEventListener("beforeunload", handler)
    return () => window.removeEventListener("beforeunload", handler)
  }, [dirty])

  const save = useCallback(async (): Promise<boolean> => {
    if (!document || saveInFlight.current || readOnly) return false
    const content = bufferRef.current
    if (content === savedContentRef.current) {
      setDirty(false)
      setSaveState("saved")
      return true
    }
    saveInFlight.current = true
    setSaveState("saving")
    setSaveError(null)
    try {
      const result = await store.saveDocument(
        projectId,
        relativePath,
        document.activeSide,
        savedHashRef.current,
        content,
      )
      savedContentRef.current = content
      savedHashRef.current = result.contentHash
      setLastSavedAt(result.savedAt)
      setBackupPending(result.backupPending)
      if (bufferRef.current === content) {
        setDirty(false)
        setSaveState("saved")
      } else {
        setDirty(true)
        setSaveState("unsaved")
      }
      return true
    } catch (error) {
      setSaveState("error")
      setSaveError(saveErrorMessage(error))
      return false
    } finally {
      saveInFlight.current = false
      if (bufferRef.current !== savedContentRef.current) {
        setSaveTick((tick) => tick + 1)
      }
    }
  }, [document, projectId, readOnly, relativePath, store])

  useEffect(() => {
    if (
      readOnly ||
      loadState !== "ready" ||
      !dirty ||
      saveState === "saving" ||
      saveState === "error"
    ) {
      return
    }
    const timeout = window.setTimeout(() => {
      void save()
    }, 1_000)
    return () => window.clearTimeout(timeout)
  }, [buffer, dirty, loadState, readOnly, save, saveState, saveTick])

  function updateBuffer(next: string) {
    if (readOnly) return
    bufferRef.current = next
    setBuffer(next)
    const nextDirty = next !== savedContentRef.current
    setDirty(nextDirty)
    setSaveState(nextDirty ? "unsaved" : "saved")
  }

  async function handleClose() {
    if (saveInFlight.current) return
    if (dirty) {
      const saved = await save()
      if (!saved || bufferRef.current !== savedContentRef.current) return
    }
    onClose()
  }

  function handleKeyDown(event: React.KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
      event.preventDefault()
      void save()
    }
  }

  const stateLabel =
    saveState === "saving"
      ? "Saving…"
      : saveState === "error"
        ? "Save failed"
        : dirty
          ? "Unsaved changes"
          : "Saved"

  return (
    <section
      className="merlin-docs-editor"
      aria-label={`Document editor: ${relativePath}`}
      onKeyDown={handleKeyDown}
      ref={sectionRef}
      tabIndex={-1}
      data-testid="docs-editor"
    >
      <header className="merlin-docs-editor-header">
        <div>
          <h3 className="merlin-docs-document-title">{relativePath}</h3>
          <p className="merlin-metadata">
            {document ? SIDE_LABELS[document.activeSide] : "Active copy"} ·{" "}
            {formatSavedAt(lastSavedAt)}
          </p>
        </div>
        <div className="merlin-docs-editor-actions">
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => void save()}
            disabled={!document || readOnly || !dirty || saveState === "saving"}
          >
            Save now
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => void handleClose()}
            disabled={saveState === "saving"}
          >
            {closeLabel}
          </Button>
        </div>
      </header>

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Opening document
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {openError ?? "The document could not be opened for editing. Merlin did not change the active copy."}
        </p>
      ) : document ? (
        <>
          <div className="merlin-docs-editor-toolbar">
            <p
              className="merlin-status"
              data-kind={saveState === "error" ? "error" : "pending"}
              role="status"
            >
              {stateLabel}
            </p>
            <span className="merlin-metadata">{SIDE_LABELS[document.activeSide]}</span>
          </div>

          {saveError ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {saveError}
            </p>
          ) : null}

          {backupPending ? (
            <p className="merlin-status" data-kind="warning" role="status">
              {document.activeSide === "backup"
                ? "Saved to the Project Store backup. Repository reconciliation is pending."
                : "The Project Store backup is not current. Reconciliation is pending."}
            </p>
          ) : null}

          {document.blockedSaveCount > 0 ? (
            <p className="merlin-status" data-kind="warning" role="status">
              A previous save was blocked and its buffer was preserved in Merlin recovery storage.
              Reconcile the active copy before saving again.
            </p>
          ) : null}

          {readOnly ? (
            <p className="merlin-status" data-kind="warning" role="status">
              This document has mixed line endings. Editing is disabled so Merlin cannot rewrite
              them; use an external editor that preserves the file exactly.
            </p>
          ) : null}

          {mode === "probing" ? (
            <p className="merlin-status" data-kind="pending" role="status">
              Checking Markdown round trip
            </p>
          ) : mode === "source" ? (
            <>
              <p className="merlin-metadata">
                Source mode preserves unsupported syntax exactly. The rich editor is not used for
                this document.
              </p>
              <textarea
                ref={sourceRef}
                className="merlin-docs-editor-source"
                aria-label="Markdown source editor"
                spellCheck={false}
                readOnly={readOnly}
                value={buffer}
                onChange={(event) => updateBuffer(event.target.value)}
              />
            </>
          ) : (
            <div
              ref={hostRef}
              className="merlin-editor-root merlin-docs-editor-host"
              data-editor-mode="milkdown"
            />
          )}
        </>
      ) : null}
    </section>
  )
}
