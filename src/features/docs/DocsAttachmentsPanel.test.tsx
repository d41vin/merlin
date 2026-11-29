import { render, screen, waitFor } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type { AttachmentSummary } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

import { DocsAttachmentsPanel } from "./DocsAttachmentsPanel"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"

function attachment(overrides: Partial<AttachmentSummary> = {}): AttachmentSummary {
  return {
    id: "attachment-id",
    classification: "private",
    displayName: "Evidence.png",
    contentHash: "a".repeat(64),
    sizeBytes: 2048,
    mediaType: "image/png",
    state: "available",
    encrypted: true,
    previewKind: "image",
    previewable: true,
    referenceCount: 0,
    documentReferences: [],
    referenceMarkdown: "![Evidence.png](.merlin-attachments/attachment-id)",
    quarantineState: "none",
    quarantinedAt: null,
    purgedAt: null,
    createdAt: "2026-11-29T00:00:00Z",
    ...overrides,
  }
}

function createStore(attachments: AttachmentSummary[]): DocsStore {
  return {
    kind: "native",
    getManifest: vi.fn(),
    scanManifest: vi.fn(),
    readDocument: vi.fn(),
    getBackupStatus: vi.fn(),
    enrollBackup: vi.fn(),
    deferBackup: vi.fn(),
    refreshBackup: vi.fn(),
    openDocument: vi.fn(),
    saveDocument: vi.fn(),
    createDocument: vi.fn(),
    createFolder: vi.fn(),
    reconcile: vi.fn(),
    acknowledgeContext: vi.fn(),
    propagate: vi.fn(),
    listConflicts: vi.fn(async () => []),
    getConflictDetail: vi.fn(),
    resolveConflict: vi.fn(),
    listRecovery: vi.fn(async () => []),
    discardRecovery: vi.fn(async () => {}),
    listTrash: vi.fn(async () => []),
    deleteDocument: vi.fn(),
    restoreTrash: vi.fn(),
    exportTrash: vi.fn(),
    purgeTrash: vi.fn(),
    listAttachments: vi.fn(async () => attachments),
    importAttachment: vi.fn(),
    registerSharedAttachment: vi.fn(),
    addAttachmentReference: vi.fn(),
    removeAttachmentReference: vi.fn(),
    removeAttachment: vi.fn(),
    quarantineAttachment: vi.fn(),
    purgeAttachment: vi.fn(),
    exportAttachment: vi.fn(),
    readAttachment: vi.fn(async () => new ArrayBuffer(0)),
    recoverSync: vi.fn(async () => {}),
    startWatcher: vi.fn(async () => {}),
    stopWatcher: vi.fn(async () => {}),
    onWatcherHint: vi.fn(async () => () => {}),
  }
}

describe("docs attachments panel", () => {
  it("imports a private attachment only after an explicit confirmation", async () => {
    const user = userEvent.setup()
    const store = createStore([])
    const onAnnounce = vi.fn()
    vi.mocked(store.importAttachment).mockResolvedValue({
      status: "imported",
      attachment: attachment(),
      deduplicated: false,
    })
    render(
      <DocsAttachmentsPanel
        projectId={PROJECT_ID}
        documentPath={null}
        store={store}
        onAnnounce={onAnnounce}
      />,
    )

    expect(await screen.findByText(/No attachments registered yet/)).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Import private file" }))
    await user.type(
      screen.getByLabelText("Source file path"),
      "C:/Users/merlin/Pictures/evidence.png",
    )
    await user.type(screen.getByLabelText("Display name (optional)"), "Evidence")
    await user.click(screen.getByLabelText("I confirm that secrets in this file are redacted"))
    await user.click(screen.getByRole("button", { name: "Import and encrypt" }))

    await waitFor(() =>
      expect(store.importAttachment).toHaveBeenCalledWith(
        PROJECT_ID,
        "C:/Users/merlin/Pictures/evidence.png",
        "Evidence",
        true,
      ),
    )
    expect(onAnnounce).toHaveBeenCalledWith(
      "Private attachment imported and encrypted in the Project Store.",
      "success",
    )
  })

  it("explains that an unavailable Windows protection refuses the import", async () => {
    const user = userEvent.setup()
    const store = createStore([])
    vi.mocked(store.importAttachment).mockRejectedValue({ code: "crypto" })
    render(
      <DocsAttachmentsPanel projectId={PROJECT_ID} documentPath={null} store={store} />,
    )

    await screen.findByText(/No attachments registered yet/)
    await user.click(screen.getByRole("button", { name: "Import private file" }))
    await user.type(screen.getByLabelText("Source file path"), "C:/tmp/secret.png")
    expect(screen.getByRole("button", { name: "Import and encrypt" })).toBeDisabled()
    await user.click(screen.getByLabelText("I confirm that secrets in this file are redacted"))
    await user.click(screen.getByRole("button", { name: "Import and encrypt" }))

    expect(
      await screen.findByText(/Windows user protection is unavailable/),
    ).toBeInTheDocument()
  })

  it("previews supported text attachments through the safe renderer", async () => {
    const user = userEvent.setup()
    const textAttachment = attachment({
      displayName: "notes.txt",
      mediaType: "text/plain",
      previewKind: "text",
      encrypted: true,
    })
    const store = createStore([textAttachment])
    const bytes = new TextEncoder().encode("plain attachment preview")
    vi.mocked(store.readAttachment).mockResolvedValue(bytes.buffer as ArrayBuffer)
    render(
      <DocsAttachmentsPanel projectId={PROJECT_ID} documentPath="guide.md" store={store} />,
    )

    await user.click(await screen.findByRole("button", { name: "Preview" }))
    expect(await screen.findByText("plain attachment preview")).toBeInTheDocument()
    expect(store.readAttachment).toHaveBeenCalledWith(PROJECT_ID, "attachment-id")
  })

  it("records a reference for the selected document and shows the Markdown", async () => {
    const user = userEvent.setup()
    const store = createStore([attachment({ displayName: "notes.txt", mediaType: "text/plain" })])
    vi.mocked(store.addAttachmentReference).mockResolvedValue({
      attachmentId: "attachment-id",
      documentPath: "guide.md",
      referenceMarkdown: "![notes.txt](.merlin-attachments/attachment-id)",
      referenceCount: 1,
      created: true,
    })
    render(
      <DocsAttachmentsPanel projectId={PROJECT_ID} documentPath="guide.md" store={store} />,
    )

    await user.click(
      await screen.findByRole("button", { name: "Reference in selected document" }),
    )
    await waitFor(() =>
      expect(store.addAttachmentReference).toHaveBeenCalledWith(
        PROJECT_ID,
        "attachment-id",
        "guide.md",
      ),
    )
    const referenceInput = await screen.findByLabelText("Markdown reference")
    expect(referenceInput).toHaveValue("![notes.txt](.merlin-attachments/attachment-id)")
  })

  it("requires the export warning and reports the external copy", async () => {
    const user = userEvent.setup()
    const store = createStore([attachment({ displayName: "notes.txt", mediaType: "text/plain" })])
    vi.mocked(store.exportAttachment).mockResolvedValue({
      attachmentId: "attachment-id",
      exportPath: "C:/Exports/notes.txt",
      contentHash: "a".repeat(64),
      sizeBytes: 2048,
    })
    render(
      <DocsAttachmentsPanel projectId={PROJECT_ID} documentPath={null} store={store} />,
    )

    await user.click(await screen.findByRole("button", { name: "Export" }))
    expect(
      await screen.findByText(/cannot remove or recall that external copy/),
    ).toBeInTheDocument()
    expect(
      screen.getByText(/This export is not encrypted/),
    ).toBeInTheDocument()
    await user.type(screen.getByLabelText("Destination folder"), "C:/Exports")
    await user.click(screen.getByRole("button", { name: "Export copy" }))

    await waitFor(() =>
      expect(store.exportAttachment).toHaveBeenCalledWith(
        PROJECT_ID,
        "attachment-id",
        "C:/Exports",
      ),
    )
    expect(
      await screen.findByText(/Merlin cannot delete or recall an exported copy/),
    ).toBeInTheDocument()
  })

  it("disables removal while another document still references the attachment", async () => {
    const store = createStore([
      attachment({
        displayName: "notes.txt",
        mediaType: "text/plain",
        referenceCount: 1,
        documentReferences: ["guide.md"],
      }),
    ])
    render(
      <DocsAttachmentsPanel projectId={PROJECT_ID} documentPath={null} store={store} />,
    )

    expect(await screen.findByText("guide.md")).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Remove" })).toBeDisabled()
    expect(store.removeAttachment).not.toHaveBeenCalled()
  })

  it("reports detected secrets and stores nothing", async () => {
    const user = userEvent.setup()
    const store = createStore([])
    vi.mocked(store.importAttachment).mockResolvedValue({
      status: "refused",
      findings: [{ category: "api_key", count: 1 }],
      reasons: ["a possible API key"],
    })
    render(
      <DocsAttachmentsPanel projectId={PROJECT_ID} documentPath={null} store={store} />,
    )

    await screen.findByText(/No attachments registered yet/)
    await user.click(screen.getByRole("button", { name: "Import private file" }))
    await user.type(screen.getByLabelText("Source file path"), "C:/tmp/evidence.png")
    await user.click(screen.getByLabelText("I confirm that secrets in this file are redacted"))
    await user.click(screen.getByRole("button", { name: "Import and encrypt" }))

    expect(await screen.findByText("a possible API key")).toBeInTheDocument()
    expect(
      screen.getByText(/Nothing from this file was stored/),
    ).toBeInTheDocument()
  })

  it("quarantines an attachment and then purges managed copies", async () => {
    const user = userEvent.setup()
    const base = attachment({ displayName: "notes.txt", mediaType: "text/plain" })
    const quarantinedAttachment = attachment({
      displayName: "notes.txt",
      mediaType: "text/plain",
      quarantineState: "quarantined",
      previewable: false,
    })
    const store = createStore([base])
    vi.mocked(store.listAttachments)
      .mockResolvedValueOnce([base])
      .mockResolvedValue([quarantinedAttachment])
    vi.mocked(store.quarantineAttachment).mockResolvedValue({
      attachment: quarantinedAttachment,
      findings: [],
      reasons: [],
    })
    vi.mocked(store.purgeAttachment).mockResolvedValue({
      attachmentId: "attachment-id",
      displayName: "notes.txt",
      affectedAttachments: 2,
      derivativesRemoved: 1,
      payloadRemoved: true,
      externalLocations: [],
      secureDeletionLimited: true,
    })
    const onAnnounce = vi.fn()
    render(
      <DocsAttachmentsPanel
        projectId={PROJECT_ID}
        documentPath="guide.md"
        store={store}
        onAnnounce={onAnnounce}
      />,
    )

    await user.click(await screen.findByRole("button", { name: "Quarantine" }))
    await user.click(screen.getByRole("button", { name: "Quarantine attachment" }))
    await waitFor(() =>
      expect(store.quarantineAttachment).toHaveBeenCalledWith(PROJECT_ID, "attachment-id"),
    )
    expect(onAnnounce).toHaveBeenCalledWith(
      "Attachment quarantined. Preview, reference, and export are blocked until it is purged.",
      "warning",
    )

    await user.click(await screen.findByRole("button", { name: "Purge managed copies" }))
    await user.click(screen.getByRole("button", { name: "Purge managed copies" }))
    await waitFor(() =>
      expect(store.purgeAttachment).toHaveBeenCalledWith(PROJECT_ID, "attachment-id"),
    )
    expect(
      await screen.findByText(/Secure deletion cannot guarantee erasure/),
    ).toBeInTheDocument()
  })
})
