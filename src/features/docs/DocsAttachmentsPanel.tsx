import { useCallback, useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  formatFileSize,
  type AttachmentPreviewKind,
  type AttachmentReferenceResult,
  type AttachmentSummary,
} from "@/docs/model"
import { createDocsStore, type DocsStore } from "@/docs/store"
import { DocumentRenderer } from "@/markdown/renderer"

type LoadState = "loading" | "ready" | "error"
type AnnounceKind = "success" | "warning"

interface DocsAttachmentsPanelProps {
  projectId: string
  documentPath: string | null
  store?: DocsStore
  onAnnounce?: (message: string, kind: AnnounceKind) => void
}

interface PreviewState {
  status: "loading" | "ready" | "error"
  attachment: AttachmentSummary
  url?: string
  text?: string
  kind?: AttachmentPreviewKind
  message?: string
}

function errorCode(error: unknown): string | null {
  if (typeof error !== "object" || error === null || !("code" in error)) return null
  const code = (error as { code?: unknown }).code
  return typeof code === "string" ? code : null
}

function importErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "crypto":
    case "unsupported_platform":
      return "Windows user protection is unavailable, so Merlin refused the private import. No unencrypted copy was stored."
    case "path_unavailable":
      return "The source file is unavailable. Use an absolute path to a file Merlin can read."
    default:
      return "The private attachment could not be imported. Use an absolute path to a plain file within 32 MB."
  }
}

function sharedErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "path_outside_root":
      return "The shared asset must stay inside the confirmed Docs root."
    default:
      return "The shared asset could not be registered. Use a path such as assets/logo.png inside the Docs root."
  }
}

function previewErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "attachment":
      return "This attachment cannot be previewed safely in Merlin."
    case "crypto":
      return "The encrypted attachment could not be authenticated. Merlin did not display it."
    default:
      return "The attachment preview is unavailable. Merlin did not display or export anything."
  }
}

function exportErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "attachment":
      return "The export folder must be an existing absolute folder path."
    case "crypto":
      return "The encrypted attachment could not be authenticated. Nothing was exported."
    default:
      return "The attachment could not be exported. No partial export was kept."
  }
}

export function DocsAttachmentsPanel({
  projectId,
  documentPath,
  store: providedStore,
  onAnnounce,
}: DocsAttachmentsPanelProps) {
  const [store] = useState(() => providedStore ?? createDocsStore())
  if (store.kind === "browser-unavailable") {
    return (
      <section className="merlin-docs-attachments" aria-label="Docs attachments">
        <p className="merlin-status" data-kind="warning" role="status">
          Attachments are only available in the Merlin desktop application.
        </p>
      </section>
    )
  }
  return (
    <NativeDocsAttachmentsPanel
      projectId={projectId}
      documentPath={documentPath}
      store={store}
      onAnnounce={onAnnounce}
    />
  )
}

function NativeDocsAttachmentsPanel({
  projectId,
  documentPath,
  store,
  onAnnounce,
}: {
  projectId: string
  documentPath: string | null
  store: DocsStore
  onAnnounce?: (message: string, kind: AnnounceKind) => void
}) {
  const [attachments, setAttachments] = useState<AttachmentSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [actionError, setActionError] = useState<string | null>(null)
  const [importOpen, setImportOpen] = useState(false)
  const [importPath, setImportPath] = useState("")
  const [importName, setImportName] = useState("")
  const [importBusy, setImportBusy] = useState(false)
  const [importError, setImportError] = useState<string | null>(null)
  const [sharedOpen, setSharedOpen] = useState(false)
  const [sharedPath, setSharedPath] = useState("")
  const [sharedBusy, setSharedBusy] = useState(false)
  const [sharedError, setSharedError] = useState<string | null>(null)
  const [preview, setPreview] = useState<PreviewState | null>(null)
  const [reference, setReference] = useState<AttachmentReferenceResult | null>(null)
  const [referenceError, setReferenceError] = useState<string | null>(null)
  const [copyState, setCopyState] = useState<string | null>(null)
  const [exportTarget, setExportTarget] = useState<AttachmentSummary | null>(null)
  const [exportFolder, setExportFolder] = useState("")
  const [exportBusy, setExportBusy] = useState(false)
  const [exportError, setExportError] = useState<string | null>(null)
  const [exportedPath, setExportedPath] = useState<string | null>(null)
  const [removeTarget, setRemoveTarget] = useState<AttachmentSummary | null>(null)
  const [removeBusy, setRemoveBusy] = useState(false)
  const [removeError, setRemoveError] = useState<string | null>(null)
  const referenceInputRef = useRef<HTMLInputElement | null>(null)

  const load = useCallback(async () => {
    setLoadState("loading")
    try {
      const next = await store.listAttachments(projectId)
      setAttachments(next)
      setLoadState("ready")
    } catch {
      setAttachments(null)
      setLoadState("error")
    }
  }, [projectId, store])

  useEffect(() => {
    void load()
  }, [load])

  useEffect(() => {
    return () => {
      setPreview((current) => {
        if (current?.url) URL.revokeObjectURL(current.url)
        return current
      })
    }
  }, [])

  useEffect(() => {
    if (!preview?.url) return
    const url = preview.url
    return () => URL.revokeObjectURL(url)
  }, [preview?.url])

  function announce(message: string, kind: AnnounceKind = "success") {
    onAnnounce?.(message, kind)
  }

  async function handleImport() {
    if (!importPath.trim()) {
      setImportError("Enter the absolute path of the file to import.")
      return
    }
    setImportBusy(true)
    setImportError(null)
    setActionError(null)
    try {
      const result = await store.importAttachment(
        projectId,
        importPath,
        importName.trim() || null,
      )
      setImportOpen(false)
      setImportPath("")
      setImportName("")
      announce(
        result.deduplicated
          ? "Private attachment imported. Merlin reused the existing encrypted payload for identical content."
          : "Private attachment imported and encrypted in the Project Store.",
      )
      await load()
    } catch (error) {
      setImportError(importErrorMessage(error))
    } finally {
      setImportBusy(false)
    }
  }

  async function handleRegisterShared() {
    if (!sharedPath.trim()) {
      setSharedError("Enter a path such as assets/logo.png.")
      return
    }
    setSharedBusy(true)
    setSharedError(null)
    setActionError(null)
    try {
      const registered = await store.registerSharedAttachment(projectId, sharedPath)
      setSharedOpen(false)
      setSharedPath("")
      announce(`Shared asset ${registered.displayName} registered.`)
      await load()
    } catch (error) {
      setSharedError(sharedErrorMessage(error))
    } finally {
      setSharedBusy(false)
    }
  }

  async function handlePreview(attachment: AttachmentSummary) {
    setPreview({ status: "loading", attachment })
    setActionError(null)
    try {
      const buffer = await store.readAttachment(projectId, attachment.id)
      if (attachment.previewKind === "image") {
        const mediaType = attachment.mediaType
        const url = URL.createObjectURL(new Blob([buffer], { type: mediaType }))
        setPreview({ status: "ready", attachment, url, kind: "image" })
      } else {
        const text = new TextDecoder("utf-8", { fatal: true }).decode(new Uint8Array(buffer))
        setPreview({
          status: "ready",
          attachment,
          text,
          kind: attachment.previewKind,
        })
      }
    } catch (error) {
      setPreview({
        status: "error",
        attachment,
        message: previewErrorMessage(error),
      })
    }
  }

  async function handleAddReference(attachment: AttachmentSummary) {
    if (!documentPath) {
      setReferenceError("Select or open a Markdown document before adding a reference.")
      return
    }
    setReferenceError(null)
    setActionError(null)
    try {
      const result = await store.addAttachmentReference(
        projectId,
        attachment.id,
        documentPath,
      )
      setReference(result)
      setCopyState(null)
      announce(
        result.created
          ? `Reference recorded for ${result.documentPath}. Paste the Markdown reference into the document.`
          : `The reference for ${result.documentPath} already exists.`,
      )
      await load()
    } catch {
      setReferenceError(
        "The reference could not be recorded. The attachment must still be available.",
      )
    }
  }

  async function handleRemoveReference(attachment: AttachmentSummary, path: string) {
    setReferenceError(null)
    setActionError(null)
    try {
      const result = await store.removeAttachmentReference(projectId, attachment.id, path)
      announce(`Reference removed from ${path}. The managed payload is unchanged.`)
      if (reference?.attachmentId === attachment.id && reference.documentPath === path) {
        setReference(null)
      }
      setReference(result)
      await load()
    } catch {
      setReferenceError("The reference could not be removed.")
    }
  }

  async function handleCopyReference() {
    if (!reference) return
    try {
      await navigator.clipboard.writeText(reference.referenceMarkdown)
      setCopyState("Reference copied to the clipboard.")
    } catch {
      referenceInputRef.current?.focus()
      referenceInputRef.current?.select()
      setCopyState("Select the reference and copy it manually.")
    }
  }

  async function handleExport() {
    if (!exportTarget) return
    if (!exportFolder.trim()) {
      setExportError("Enter the absolute path of an existing folder.")
      return
    }
    setExportBusy(true)
    setExportError(null)
    setExportedPath(null)
    try {
      const result = await store.exportAttachment(
        projectId,
        exportTarget.id,
        exportFolder,
      )
      setExportedPath(result.exportPath)
      announce(`Attachment exported to ${result.exportPath}. Merlin cannot recall that copy.`, "warning")
      setExportTarget(null)
      setExportFolder("")
    } catch (error) {
      setExportError(exportErrorMessage(error))
    } finally {
      setExportBusy(false)
    }
  }

  async function handleRemove() {
    if (!removeTarget) return
    setRemoveBusy(true)
    setRemoveError(null)
    try {
      const result = await store.removeAttachment(projectId, removeTarget.id)
      setRemoveTarget(null)
      announce(
        result.sharedFilePreserved
          ? "Shared asset registration removed. The repository file was not deleted."
          : result.payloadRemoval === "deleted"
            ? "Attachment removed and its encrypted managed payload deleted."
            : result.payloadRemoval === "retained"
              ? "Attachment removed. The encrypted payload is retained because another attachment uses it."
              : "Attachment removed. Its encrypted payload was already missing; nothing else was deleted.",
        "warning",
      )
      await load()
    } catch (error) {
      setRemoveError(
        errorCode(error) === "attachment"
          ? "Other documents still reference this attachment. Remove those references first."
          : "The attachment could not be removed. Nothing was deleted.",
      )
    } finally {
      setRemoveBusy(false)
    }
  }

  return (
    <section className="merlin-docs-attachments" aria-label="Docs attachments">
      <div className="merlin-docs-attachments-header">
        <div>
          <h4 className="merlin-label">Attachments</h4>
          <p className="merlin-metadata">
            Shared assets live under assets/ in the Docs root. Private attachments are encrypted in
            the Project Store with the current Windows user&apos;s protection.
          </p>
        </div>
        <div className="merlin-docs-attachments-actions">
          <Dialog
            open={importOpen}
            onOpenChange={(open) => {
              setImportOpen(open)
              if (!open) setImportError(null)
            }}
            trigger={<Button type="button" size="sm">Import private file</Button>}
            title="Import a private attachment"
            description="Merlin copies the file into the encrypted Project Store store. The original file is not modified."
            footer={
              <Button type="button" onClick={() => void handleImport()} disabled={importBusy}>
                Import and encrypt
              </Button>
            }
          >
            <p className="merlin-status" data-kind="warning" role="status">
              Redact full API keys, passwords, and recovery codes before importing. Encryption does
              not replace redaction, and Merlin cannot detect every secret yet.
            </p>
            <div>
              <Label htmlFor="attachment-import-path">Source file path</Label>
              <Input
                id="attachment-import-path"
                value={importPath}
                onChange={(event) => setImportPath(event.target.value)}
                placeholder="C:/Users/you/Pictures/evidence.png"
                autoComplete="off"
              />
            </div>
            <div>
              <Label htmlFor="attachment-import-name">Display name (optional)</Label>
              <Input
                id="attachment-import-name"
                value={importName}
                onChange={(event) => setImportName(event.target.value)}
                autoComplete="off"
              />
            </div>
            {importError ? (
              <p className="merlin-status" data-kind="error" role="alert">
                {importError}
              </p>
            ) : null}
          </Dialog>

          <Dialog
            open={sharedOpen}
            onOpenChange={(open) => {
              setSharedOpen(open)
              if (!open) setSharedError(null)
            }}
            trigger={
              <Button type="button" size="sm" variant="outline">
                Register shared asset
              </Button>
            }
            title="Register a repository-shared asset"
            description="Register a file under assets/ in the Docs root so documents can reference it with a confined relative path. No file is copied or modified."
            footer={
              <Button type="button" onClick={() => void handleRegisterShared()} disabled={sharedBusy}>
                Register asset
              </Button>
            }
          >
            <div>
              <Label htmlFor="attachment-shared-path">Path relative to the Docs root</Label>
              <Input
                id="attachment-shared-path"
                value={sharedPath}
                onChange={(event) => setSharedPath(event.target.value)}
                placeholder="assets/logo.png"
                autoComplete="off"
              />
            </div>
            {sharedError ? (
              <p className="merlin-status" data-kind="error" role="alert">
                {sharedError}
              </p>
            ) : null}
          </Dialog>

          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => void load()}
            disabled={loadState === "loading"}
          >
            Refresh attachments
          </Button>
        </div>
      </div>

      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}

      {reference ? (
        <div className="merlin-docs-attachment-reference" role="status">
          <Label htmlFor="attachment-reference-markdown">Markdown reference</Label>
          <div className="merlin-docs-attachment-reference-row">
            <Input
              id="attachment-reference-markdown"
              ref={referenceInputRef}
              readOnly
              value={reference.referenceMarkdown}
            />
            <Button type="button" size="sm" variant="outline" onClick={() => void handleCopyReference()}>
              Copy reference
            </Button>
          </div>
          <p className="merlin-metadata">
            Paste this reference into {reference.documentPath}. {copyState}
          </p>
        </div>
      ) : null}

      {referenceError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {referenceError}
        </p>
      ) : null}

      {exportedPath ? (
        <p className="merlin-status" data-kind="warning" role="status">
          Exported to {exportedPath}. Merlin cannot delete or recall an exported copy.
        </p>
      ) : null}

      {loadState === "loading" && attachments === null ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading attachments
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Attachments could not be loaded. Confirm the Docs root and Project Store are available.
        </p>
      ) : attachments && attachments.length === 0 ? (
        <p className="merlin-reading">
          No attachments registered yet. Import a private file, or register a file under
          assets/ in the Docs root.
        </p>
      ) : attachments ? (
        <ul className="merlin-docs-attachment-list" aria-label="Registered attachments">
          {attachments.map((attachment) => (
            <li key={attachment.id} data-state={attachment.state}>
              <div className="merlin-docs-attachment-summary">
                <div>
                  <span className="merlin-docs-attachment-name">{attachment.displayName}</span>{" "}
                  <span className="merlin-metadata">
                    {attachment.classification === "private" ? "Private · encrypted" : "Shared asset"}
                    {" · "}
                    {formatFileSize(attachment.sizeBytes)} ·{" "}
                    {attachment.state === "available"
                      ? attachment.mediaType
                      : attachment.state === "missing"
                        ? "payload missing"
                        : "removed"}
                  </span>
                </div>
                <span className="merlin-docs-attachment-refcount">
                  {attachment.referenceCount}{" "}
                  {attachment.referenceCount === 1 ? "reference" : "references"}
                </span>
              </div>

              <div className="merlin-docs-attachment-actions">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => void handlePreview(attachment)}
                  disabled={!attachment.previewable}
                >
                  Preview
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => void handleAddReference(attachment)}
                  disabled={!documentPath || attachment.state !== "available"}
                >
                  Reference in selected document
                </Button>
                <Dialog
                  open={exportTarget?.id === attachment.id}
                  onOpenChange={(open) => {
                    setExportTarget(open ? attachment : null)
                    setExportError(null)
                    setExportedPath(null)
                  }}
                  trigger={
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={attachment.state !== "available"}
                    >
                      Export
                    </Button>
                  }
                  title={`Export ${attachment.displayName}?`}
                  description="Merlin writes one decrypted copy to the folder you choose. It cannot remove or recall that external copy later."
                  footer={
                    <Button type="button" onClick={() => void handleExport()} disabled={exportBusy}>
                      Export copy
                    </Button>
                  }
                >
                  <p className="merlin-status" data-kind="warning" role="status">
                    {attachment.classification === "private"
                      ? "This export is not encrypted. Anyone with access to the destination folder can read it."
                      : "The shared asset is already a plain file in the repository."}
                  </p>
                  <div>
                    <Label htmlFor={`attachment-export-${attachment.id}`}>Destination folder</Label>
                    <Input
                      id={`attachment-export-${attachment.id}`}
                      value={exportFolder}
                      onChange={(event) => setExportFolder(event.target.value)}
                      placeholder="C:/Users/you/Exports"
                      autoComplete="off"
                    />
                  </div>
                  {exportError ? (
                    <p className="merlin-status" data-kind="error" role="alert">
                      {exportError}
                    </p>
                  ) : null}
                </Dialog>
                <Dialog
                  open={removeTarget?.id === attachment.id}
                  onOpenChange={(open) => {
                    setRemoveTarget(open ? attachment : null)
                    setRemoveError(null)
                  }}
                  trigger={
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={
                        attachment.state === "removed" || attachment.referenceCount > 0
                      }
                    >
                      Remove
                    </Button>
                  }
                  title={`Remove ${attachment.displayName}?`}
                  description="The attachment registration is removed. An encrypted payload is deleted only when no other attachment shares it. Repository files are never deleted by this action."
                  footer={
                    <Button type="button" onClick={() => void handleRemove()} disabled={removeBusy}>
                      Remove attachment
                    </Button>
                  }
                >
                  {attachment.documentReferences.length > 0 ? (
                    <p className="merlin-status" data-kind="warning" role="status">
                      Remove all document references before removing this attachment.
                    </p>
                  ) : null}
                  {removeError ? (
                    <p className="merlin-status" data-kind="error" role="alert">
                      {removeError}
                    </p>
                  ) : null}
                </Dialog>
              </div>

              {attachment.documentReferences.length > 0 ? (
                <ul className="merlin-docs-attachment-references" aria-label="Document references">
                  {attachment.documentReferences.map((path) => (
                    <li key={path}>
                      <span className="merlin-docs-pending-path">{path}</span>
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => void handleRemoveReference(attachment, path)}
                      >
                        Remove reference
                      </Button>
                    </li>
                  ))}
                </ul>
              ) : null}

              {preview?.attachment.id === attachment.id ? (
                <div className="merlin-docs-attachment-preview">
                  {preview.status === "loading" ? (
                    <p className="merlin-status" data-kind="pending" role="status">
                      Loading encrypted preview
                    </p>
                  ) : preview.status === "error" ? (
                    <p className="merlin-status" data-kind="error" role="alert">
                      {preview.message}
                    </p>
                  ) : preview.kind === "image" && preview.url ? (
                    <img
                      className="merlin-docs-attachment-image"
                      src={preview.url}
                      alt={`Preview of ${attachment.displayName}`}
                    />
                  ) : preview.kind === "markdown" && preview.text !== undefined ? (
                    <div className="merlin-docs-attachment-markdown">
                      <DocumentRenderer source={preview.text} />
                    </div>
                  ) : (
                    <pre className="merlin-docs-attachment-text" tabIndex={0}>
                      {preview.text}
                    </pre>
                  )}
                </div>
              ) : null}

              <p className="merlin-metadata">
                {attachment.referenceMarkdown}
              </p>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  )
}
