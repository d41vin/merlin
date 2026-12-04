import { useCallback, useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  formatAttachmentSize,
  RESOURCE_ATTACHMENT_STATE_LABELS,
  type ResourceAttachmentExportResult,
  type ResourceAttachmentImportOutcome,
  type ResourceAttachmentPurgeResult,
  type ResourceAttachmentShareCandidate,
  type ResourceAttachmentSummary,
} from "@/resources/model"

export interface ResourceAttachmentStore {
  listResourceAttachments(
    resourceId: string,
    accountId?: string | null,
  ): Promise<ResourceAttachmentSummary[]>
  listResourceAttachmentShareCandidates(
    resourceId: string,
    accountId?: string | null,
  ): Promise<ResourceAttachmentShareCandidate[]>
  importResourceAttachment(
    resourceId: string,
    accountId: string | null,
    sourcePath: string,
    displayName: string | null,
    redactionConfirmed: boolean,
  ): Promise<ResourceAttachmentImportOutcome>
  addResourceAttachmentReference(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<unknown>
  removeResourceAttachmentReference(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<unknown>
  readResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ArrayBuffer>
  exportResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
    destinationDirectory: string,
  ): Promise<ResourceAttachmentExportResult>
  quarantineResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<unknown>
  purgeResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ResourceAttachmentPurgeResult>
}

type LoadState = "loading" | "ready" | "error"
type AnnounceKind = "success" | "warning"

interface PreviewState {
  status: "loading" | "ready" | "error"
  attachment: ResourceAttachmentSummary
  url?: string
  text?: string
  message?: string
}

function errorCode(error: unknown): string | null {
  if (typeof error !== "object" || error === null || !("code" in error)) return null
  const code = (error as { code?: unknown }).code
  return typeof code === "string" ? code : null
}

function importErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "sensitive_data":
      return "Confirm that secrets were redacted before importing. Merlin stores nothing until you do."
    case "crypto":
    case "unsupported_platform":
      return "Windows user protection is unavailable, so Merlin refused the import. No unencrypted copy was stored."
    case "invalid_resource":
      return "Archived resources and accounts are read-only. Restore the record before importing."
    case "path_unavailable":
      return "The source file is unavailable. Use an absolute path to a file Merlin can read."
    default:
      return "The private attachment could not be imported. Use an absolute path to a plain file within 32 MB."
  }
}

function previewErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "sensitive_data":
      return "This attachment is quarantined. Preview is blocked until the issue is resolved or purged."
    case "crypto":
      return "The encrypted attachment could not be authenticated. Merlin did not display it."
    default:
      return "The attachment preview is unavailable. Merlin did not display or export anything."
  }
}

function exportErrorMessage(error: unknown): string {
  switch (errorCode(error)) {
    case "sensitive_data":
      return "This attachment is quarantined. Export is blocked until the issue is resolved or purged."
    case "attachment":
      return "The export folder must be an existing absolute folder path."
    case "crypto":
      return "The encrypted attachment could not be authenticated. Nothing was exported."
    default:
      return "The attachment could not be exported. No partial or temporary export was kept."
  }
}

export function ResourceAttachmentsSection({
  resourceId,
  accountId = null,
  ownerLabel,
  store,
  editable,
  busy = false,
  onAnnounce,
}: {
  resourceId: string
  accountId?: string | null
  ownerLabel: string
  store: ResourceAttachmentStore
  editable: boolean
  busy?: boolean
  onAnnounce?: (message: string, kind?: AnnounceKind) => void
}) {
  const [attachments, setAttachments] = useState<ResourceAttachmentSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [actionError, setActionError] = useState<string | null>(null)
  const [localStatus, setLocalStatus] = useState<string | null>(null)
  const [pending, setPending] = useState(false)
  const [importOpen, setImportOpen] = useState(false)
  const [importPath, setImportPath] = useState("")
  const [importName, setImportName] = useState("")
  const [importBusy, setImportBusy] = useState(false)
  const [importError, setImportError] = useState<string | null>(null)
  const [importRedacted, setImportRedacted] = useState(false)
  const [importRefusal, setImportRefusal] = useState<string[] | null>(null)
  const [preview, setPreview] = useState<PreviewState | null>(null)
  const [shareOpen, setShareOpen] = useState(false)
  const [shareCandidates, setShareCandidates] = useState<ResourceAttachmentShareCandidate[] | null>(
    null,
  )
  const [shareTarget, setShareTarget] = useState("")
  const [shareBusy, setShareBusy] = useState(false)
  const [shareError, setShareError] = useState<string | null>(null)
  const [exportTarget, setExportTarget] = useState<ResourceAttachmentSummary | null>(null)
  const [exportFolder, setExportFolder] = useState("")
  const [exportBusy, setExportBusy] = useState(false)
  const [exportError, setExportError] = useState<string | null>(null)
  const [exportedPath, setExportedPath] = useState<string | null>(null)
  const [quarantineTarget, setQuarantineTarget] = useState<ResourceAttachmentSummary | null>(null)
  const [quarantineBusy, setQuarantineBusy] = useState(false)
  const [quarantineError, setQuarantineError] = useState<string | null>(null)
  const [purgeTarget, setPurgeTarget] = useState<ResourceAttachmentSummary | null>(null)
  const [purgeBusy, setPurgeBusy] = useState(false)
  const [purgeError, setPurgeError] = useState<string | null>(null)
  const [purgeResult, setPurgeResult] = useState<ResourceAttachmentPurgeResult | null>(null)
  const statusRegion = useRef<HTMLParagraphElement | null>(null)
  const focusStatusOnUpdate = useRef(false)

  const disabled = busy || pending

  const load = useCallback(async () => {
    setLoadState("loading")
    try {
      const next = await store.listResourceAttachments(resourceId, accountId)
      setAttachments(next)
      setLoadState("ready")
    } catch {
      setAttachments(null)
      setLoadState("error")
    }
  }, [accountId, resourceId, store])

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

  useEffect(() => {
    if (focusStatusOnUpdate.current) {
      focusStatusOnUpdate.current = false
      statusRegion.current?.focus()
    }
  }, [localStatus])

  function announce(message: string, kind: AnnounceKind = "success") {
    focusStatusOnUpdate.current = true
    setLocalStatus(message)
    onAnnounce?.(message, kind)
  }

  async function handleImport() {
    if (!importPath.trim()) {
      setImportError("Enter the absolute path of the file to import.")
      return
    }
    if (!importRedacted) {
      setImportError("Confirm that full API keys, passwords, and recovery codes are redacted.")
      return
    }
    setImportBusy(true)
    setImportError(null)
    setImportRefusal(null)
    setActionError(null)
    try {
      const result = await store.importResourceAttachment(
        resourceId,
        accountId,
        importPath,
        importName.trim() || null,
        true,
      )
      if (result.status === "refused") {
        setImportRefusal(result.reasons)
        return
      }
      setImportOpen(false)
      setImportPath("")
      setImportName("")
      setImportRedacted(false)
      announce(
        result.deduplicated
          ? "Attachment imported. Merlin reused the existing encrypted payload for identical content."
          : "Attachment imported and encrypted in the Merlin resource store.",
      )
      await load()
    } catch (error) {
      setImportError(importErrorMessage(error))
    } finally {
      setImportBusy(false)
    }
  }

  async function handlePreview(attachment: ResourceAttachmentSummary) {
    setPreview({ status: "loading", attachment })
    setActionError(null)
    try {
      const buffer = await store.readResourceAttachment(resourceId, accountId, attachment.id)
      if (attachment.previewKind === "image") {
        const url = URL.createObjectURL(new Blob([buffer], { type: attachment.mediaType }))
        setPreview({ status: "ready", attachment, url })
      } else {
        const text = new TextDecoder("utf-8", { fatal: true }).decode(new Uint8Array(buffer))
        setPreview({ status: "ready", attachment, text })
      }
    } catch (error) {
      setPreview({
        status: "error",
        attachment,
        message: previewErrorMessage(error),
      })
    }
  }

  async function openShare() {
    setShareOpen(true)
    setShareBusy(true)
    setShareError(null)
    setShareCandidates(null)
    try {
      const candidates = await store.listResourceAttachmentShareCandidates(resourceId, accountId)
      setShareCandidates(candidates)
      setShareTarget(candidates[0]?.id ?? "")
    } catch {
      setShareError("Existing attachments could not be listed.")
    } finally {
      setShareBusy(false)
    }
  }

  async function handleAddSharedReference() {
    if (!shareTarget) {
      setShareError("Select an attachment to reference.")
      return
    }
    setShareBusy(true)
    setShareError(null)
    setActionError(null)
    try {
      await store.addResourceAttachmentReference(resourceId, accountId, shareTarget)
      setShareOpen(false)
      announce("Shared reference added. Only reference metadata was linked; no payload was copied.")
      await load()
    } catch {
      setShareError("The shared reference could not be added.")
    } finally {
      setShareBusy(false)
    }
  }

  async function handleRemoveReference(attachment: ResourceAttachmentSummary) {
    setPending(true)
    setActionError(null)
    try {
      await store.removeResourceAttachmentReference(resourceId, accountId, attachment.id)
      announce(
        "Reference removed. The encrypted payload is unchanged because at least one reference remains.",
        "warning",
      )
      await load()
    } catch {
      setActionError(
        "The reference could not be removed. The last reference cannot be removed until attachment removal is available.",
      )
    } finally {
      setPending(false)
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
      const result = await store.exportResourceAttachment(
        resourceId,
        accountId,
        exportTarget.id,
        exportFolder,
      )
      setExportedPath(result.exportPath)
      announce(
        `Attachment exported to ${result.exportPath}. Merlin cannot recall that plaintext copy.`,
        "warning",
      )
      setExportTarget(null)
      setExportFolder("")
    } catch (error) {
      setExportError(exportErrorMessage(error))
    } finally {
      setExportBusy(false)
    }
  }

  async function handleQuarantine() {
    if (!quarantineTarget) return
    setQuarantineBusy(true)
    setQuarantineError(null)
    try {
      await store.quarantineResourceAttachment(resourceId, accountId, quarantineTarget.id)
      setQuarantineTarget(null)
      setPurgeResult(null)
      announce(
        "Attachment quarantined. Preview, new references, and export are blocked until it is purged.",
        "warning",
      )
      await load()
    } catch {
      setQuarantineError("The attachment could not be quarantined. It must still be available.")
    } finally {
      setQuarantineBusy(false)
    }
  }

  async function handlePurge() {
    if (!purgeTarget) return
    setPurgeBusy(true)
    setPurgeError(null)
    setPurgeResult(null)
    try {
      const result = await store.purgeResourceAttachment(resourceId, accountId, purgeTarget.id)
      setPurgeTarget(null)
      setPurgeResult(result)
      announce(
        `Quarantined attachment purged from ${result.affectedAttachments} managed ${result.affectedAttachments === 1 ? "record" : "records"}. ${result.payloadRemoved ? "The encrypted payload was deleted." : "The encrypted payload was already missing."}`,
        "warning",
      )
      await load()
    } catch (error) {
      setPurgeError(
        errorCode(error) === "sensitive_data"
          ? "Quarantine the attachment before purging it."
          : "The purge could not be completed. Review the preserved state before trying again.",
      )
    } finally {
      setPurgeBusy(false)
    }
  }

  const ownerReference = (attachment: ResourceAttachmentSummary) =>
    attachment.references.find(
      (reference) =>
        reference.ownerType === (accountId ? "account" : "resource") &&
        (!accountId || reference.ownerId === accountId),
    )

  const headingId = `resource-attachments-title-${accountId ?? "resource"}`

  return (
    <section className="merlin-surface" aria-labelledby={headingId}>
      <h3 className="merlin-section-title" id={headingId}>
        Attachments
      </h3>
      <p className="merlin-metadata">
        Attachments for {ownerLabel} are encrypted private copies stored outside the repository.
        Redact full API keys, passwords, recovery codes, and private keys before importing;
        encryption does not replace redaction. Detection is best effort and cannot see text rendered
        inside a screenshot. Attachment versions and attachment trash are not available in this
        build.
      </p>

      <div className="merlin-resource-attachment-actions">
        <Dialog
          open={importOpen}
          onOpenChange={(open) => {
            setImportOpen(open)
            if (!open) {
              setImportError(null)
              setImportRefusal(null)
              setImportRedacted(false)
            }
          }}
          trigger={
            <Button type="button" size="sm" disabled={disabled || !editable}>
              Import private file
            </Button>
          }
          title={`Import a private attachment for ${ownerLabel}`}
          description="Merlin copies the file into the encrypted Merlin resource store. The original file is not modified."
          footer={
            <Button
              type="button"
              onClick={() => void handleImport()}
              disabled={importBusy || !importRedacted}
            >
              Import and encrypt
            </Button>
          }
        >
          <p className="merlin-status" data-kind="warning" role="status">
            Redact full API keys, passwords, recovery codes, and private keys before importing.
            Encryption does not replace redaction. Detection is best effort and cannot see text
            rendered inside a screenshot. Encryption is tied to the current Windows user&apos;s
            protection; a different user or rebuilt profile cannot be assumed to decrypt it.
          </p>
          <div>
            <Label htmlFor={`resource-attachment-import-path-${accountId ?? "resource"}`}>
              Source file path
            </Label>
            <Input
              id={`resource-attachment-import-path-${accountId ?? "resource"}`}
              value={importPath}
              onChange={(event) => setImportPath(event.target.value)}
              placeholder="C:/Users/you/Pictures/evidence.png"
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor={`resource-attachment-import-name-${accountId ?? "resource"}`}>
              Display name (optional)
            </Label>
            <Input
              id={`resource-attachment-import-name-${accountId ?? "resource"}`}
              value={importName}
              onChange={(event) => setImportName(event.target.value)}
              autoComplete="off"
            />
          </div>
          <div className="merlin-docs-attachment-confirm">
            <input
              id={`resource-attachment-redaction-${accountId ?? "resource"}`}
              type="checkbox"
              checked={importRedacted}
              onChange={(event) => setImportRedacted(event.target.checked)}
            />
            <Label htmlFor={`resource-attachment-redaction-${accountId ?? "resource"}`}>
              I confirm that secrets in this file are redacted
            </Label>
          </div>
          {importRefusal ? (
            <div className="merlin-status" data-kind="error" role="alert">
              <p>Merlin refused this import because it found:</p>
              <ul>
                {importRefusal.map((reason) => (
                  <li key={reason}>{reason}</li>
                ))}
              </ul>
              <p>
                Replace the secrets with redacted values and import the redacted copy. Nothing from
                this file was stored.
              </p>
            </div>
          ) : null}
          {importError ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {importError}
            </p>
          ) : null}
        </Dialog>

        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={disabled || !editable}
          onClick={() => void openShare()}
        >
          Reference existing attachment
        </Button>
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

      {localStatus ? (
        <p
          ref={statusRegion}
          tabIndex={-1}
          className="merlin-status"
          data-kind="success"
          role="status"
        >
          {localStatus}
        </p>
      ) : null}
      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}
      {exportedPath ? (
        <p className="merlin-status" data-kind="warning" role="status">
          Exported to {exportedPath}. Merlin cannot delete or recall an exported plaintext copy.
        </p>
      ) : null}
      {purgeResult ? (
        <div className="merlin-status" data-kind="warning" role="status">
          <p>
            Purged {purgeResult.affectedAttachments} managed{" "}
            {purgeResult.affectedAttachments === 1 ? "record" : "records"}.{" "}
            {purgeResult.payloadRemoved
              ? "The encrypted payload was deleted."
              : "No managed payload was deleted."}
          </p>
          <p>
            Exported copies are outside Merlin&apos;s control; redact or remove any copy you
            exported. Secure deletion cannot guarantee erasure from filesystem journals, backups, or
            SSD wear-levelling.
          </p>
        </div>
      ) : null}

      {loadState === "loading" && attachments === null ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading attachments
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Attachments could not be loaded.
        </p>
      ) : !attachments || attachments.length === 0 ? (
        <p className="merlin-reading">
          No attachments yet. Import a redacted private file to keep encrypted evidence with this
          record.
        </p>
      ) : (
        <ul
          className="merlin-resource-attachment-list"
          aria-label={`Attachments for ${ownerLabel}`}
        >
          {attachments.map((attachment) => {
            const ownReference = ownerReference(attachment)
            return (
              <li
                key={attachment.id}
                className="merlin-resource-attachment"
                data-state={attachment.state}
              >
                <div className="merlin-resource-attachment-main">
                  <span className="merlin-resource-attachment-name">{attachment.displayName}</span>
                  <span className="merlin-resource-badge" data-kind="attachment">
                    {RESOURCE_ATTACHMENT_STATE_LABELS[attachment.state]}
                  </span>
                  {attachment.encrypted ? (
                    <span className="merlin-resource-badge" data-kind="attachment">
                      Encrypted
                    </span>
                  ) : null}
                  {attachment.quarantineState === "quarantined" ? (
                    <span className="merlin-resource-badge" data-kind="danger">
                      Quarantined
                    </span>
                  ) : null}
                  {attachment.purgedAt ? (
                    <span className="merlin-resource-badge" data-kind="muted">
                      Purged
                    </span>
                  ) : null}
                  <span className="merlin-metadata">
                    {formatAttachmentSize(attachment.sizeBytes)} · {attachment.mediaType} ·{" "}
                    {attachment.originLabel}
                  </span>
                </div>
                <p className="merlin-metadata">
                  {attachment.referenceCount}{" "}
                  {attachment.referenceCount === 1 ? "reference" : "references"} ·{" "}
                  {attachment.ownedHere ? "Owned here" : "Shared reference"}
                </p>
                {attachment.quarantineState === "quarantined" ? (
                  <p className="merlin-status" data-kind="error" role="status">
                    Blocked from preview, new references, and export. Rotate or revoke the exposed
                    secret, then purge Merlin&apos;s active managed copy.
                  </p>
                ) : null}

                <div className="merlin-resource-attachment-actions">
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={() => void handlePreview(attachment)}
                    disabled={!attachment.previewable}
                  >
                    Preview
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
                        disabled={
                          attachment.state !== "available" ||
                          attachment.quarantineState === "quarantined"
                        }
                      >
                        Export
                      </Button>
                    }
                    title={`Export ${attachment.displayName}?`}
                    description="Merlin writes one decrypted copy to the folder you choose. It cannot remove or recall that external copy later."
                    footer={
                      <Button
                        type="button"
                        onClick={() => void handleExport()}
                        disabled={exportBusy}
                      >
                        Export plaintext copy
                      </Button>
                    }
                  >
                    <p className="merlin-status" data-kind="warning" role="status">
                      This export is not encrypted. Anyone with access to the destination folder can
                      read it, and Merlin cannot purge or recall it after export. A failed export
                      leaves no plaintext partial or temporary file behind.
                    </p>
                    <div>
                      <Label htmlFor={`resource-attachment-export-${attachment.id}`}>
                        Destination folder
                      </Label>
                      <Input
                        id={`resource-attachment-export-${attachment.id}`}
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

                  {ownReference && attachment.referenceCount > 1 ? (
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={disabled || !editable}
                      aria-label={`Remove the ${ownerLabel} reference from ${attachment.displayName}`}
                      onClick={() => void handleRemoveReference(attachment)}
                    >
                      Remove reference
                    </Button>
                  ) : null}

                  {attachment.state === "available" &&
                  attachment.quarantineState !== "quarantined" ? (
                    <Dialog
                      open={quarantineTarget?.id === attachment.id}
                      onOpenChange={(open) => {
                        setQuarantineTarget(open ? attachment : null)
                        setQuarantineError(null)
                      }}
                      trigger={
                        <Button type="button" size="sm" variant="ghost">
                          Quarantine
                        </Button>
                      }
                      title={`Quarantine ${attachment.displayName}?`}
                      description="Quarantine blocks preview, new references, and export immediately. Rotate or revoke the exposed secret before purging."
                      footer={
                        <Button
                          type="button"
                          onClick={() => void handleQuarantine()}
                          disabled={quarantineBusy}
                        >
                          Quarantine attachment
                        </Button>
                      }
                    >
                      <p className="merlin-status" data-kind="warning" role="status">
                        Quarantining does not delete any copy. Merlin runs its local detector again
                        and records only content-free categories.
                      </p>
                      {quarantineError ? (
                        <p className="merlin-status" data-kind="error" role="alert">
                          {quarantineError}
                        </p>
                      ) : null}
                    </Dialog>
                  ) : null}

                  {attachment.quarantineState === "quarantined" &&
                  attachment.state === "available" ? (
                    <Dialog
                      open={purgeTarget?.id === attachment.id}
                      onOpenChange={(open) => {
                        setPurgeTarget(open ? attachment : null)
                        setPurgeError(null)
                      }}
                      trigger={
                        <Button type="button" size="sm">
                          Purge managed copy
                        </Button>
                      }
                      title={`Purge ${attachment.displayName}?`}
                      description="This removes Merlin's active managed copy of the exposed attachment. It cannot be undone."
                      footer={
                        <Button
                          type="button"
                          onClick={() => void handlePurge()}
                          disabled={purgeBusy}
                        >
                          Purge managed copy
                        </Button>
                      }
                    >
                      <p className="merlin-status" data-kind="warning" role="status">
                        First rotate or revoke the secret with its provider. Merlin deletes the
                        encrypted payload for this attachment and any other record that references
                        it. It never modifies external files or completed exports.
                      </p>
                      <p className="merlin-metadata">
                        Secure deletion cannot guarantee erasure from filesystem journals, backups,
                        or SSD wear-levelling.
                      </p>
                      {purgeError ? (
                        <p className="merlin-status" data-kind="error" role="alert">
                          {purgeError}
                        </p>
                      ) : null}
                    </Dialog>
                  ) : null}
                </div>

                {attachment.references.length > 0 ? (
                  <ul
                    className="merlin-resource-attachment-references"
                    aria-label={`References for ${attachment.displayName}`}
                  >
                    {attachment.references.map((reference) => (
                      <li key={`${reference.ownerType}:${reference.ownerId}`}>
                        <span
                          className="merlin-resource-badge"
                          data-kind={reference.isOrigin ? "attachment-origin" : "attachment"}
                        >
                          {reference.isOrigin ? "Origin" : "Shared"}
                        </span>{" "}
                        <span className="merlin-metadata">{reference.label}</span>
                      </li>
                    ))}
                  </ul>
                ) : null}

                {preview?.attachment.id === attachment.id ? (
                  <div className="merlin-resource-attachment-preview">
                    {preview.status === "loading" ? (
                      <p className="merlin-status" data-kind="pending" role="status">
                        Loading encrypted preview
                      </p>
                    ) : preview.status === "error" ? (
                      <p className="merlin-status" data-kind="error" role="alert">
                        {preview.message}
                      </p>
                    ) : preview.url ? (
                      <img
                        className="merlin-resource-attachment-image"
                        src={preview.url}
                        alt={`Preview of ${attachment.displayName}`}
                      />
                    ) : (
                      <pre className="merlin-resource-attachment-text" tabIndex={0}>
                        {preview.text}
                      </pre>
                    )}
                  </div>
                ) : null}
              </li>
            )
          })}
        </ul>
      )}

      <Dialog
        open={shareOpen}
        onOpenChange={(open) => {
          setShareOpen(open)
          if (!open) {
            setShareCandidates(null)
            setShareTarget("")
            setShareError(null)
          }
        }}
        title={`Reference an existing attachment from ${ownerLabel}`}
        description="The selected attachment stays in its original resource store. This record receives only a metadata reference; no encrypted payload is copied."
        footer={
          <Button
            type="button"
            onClick={() => void handleAddSharedReference()}
            disabled={shareBusy || !shareTarget}
          >
            Add shared reference
          </Button>
        }
      >
        {shareBusy && shareCandidates === null ? (
          <p className="merlin-status" data-kind="pending" role="status">
            Loading available attachments
          </p>
        ) : shareCandidates && shareCandidates.length === 0 ? (
          <p className="merlin-reading">
            No other available attachments can be referenced from this record.
          </p>
        ) : (
          <div>
            <Label htmlFor={`resource-attachment-share-${accountId ?? "resource"}`}>
              Attachment
            </Label>
            <select
              id={`resource-attachment-share-${accountId ?? "resource"}`}
              className="merlin-select"
              value={shareTarget}
              onChange={(event) => setShareTarget(event.target.value)}
            >
              {shareCandidates?.map((candidate) => (
                <option key={candidate.id} value={candidate.id}>
                  {candidate.displayName} · {candidate.originLabel}
                </option>
              ))}
            </select>
          </div>
        )}
        {shareError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {shareError}
          </p>
        ) : null}
      </Dialog>
    </section>
  )
}
