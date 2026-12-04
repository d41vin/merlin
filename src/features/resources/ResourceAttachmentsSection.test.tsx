import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import {
  ResourceAttachmentsSection,
  type ResourceAttachmentStore,
} from "@/features/resources/ResourceAttachmentsSection"
import type { ResourceAttachmentImportOutcome, ResourceAttachmentSummary } from "@/resources/model"

function attachment(overrides: Partial<ResourceAttachmentSummary> = {}): ResourceAttachmentSummary {
  return {
    id: "attachment-1",
    displayName: "Provider evidence",
    contentHash: "hash",
    sizeBytes: 2048,
    mediaType: "text/plain",
    state: "available",
    encrypted: true,
    previewKind: "text",
    previewable: true,
    quarantineState: "none",
    quarantinedAt: null,
    purgedAt: null,
    createdAt: "2026-12-01T00:00:00Z",
    originLabel: "Resource: OpenAI API",
    ownedHere: true,
    referenceCount: 1,
    references: [
      {
        ownerType: "resource",
        ownerId: "resource-1",
        label: "Resource: OpenAI API",
        isOrigin: true,
        removable: false,
      },
    ],
    ...overrides,
  }
}

function fakeStore(initial: ResourceAttachmentSummary[]) {
  let attachments = initial.map((item) => ({ ...item }))
  const announcements: string[] = []
  const store: ResourceAttachmentStore = {
    listResourceAttachments: vi.fn(async () => attachments.map((item) => ({ ...item }))),
    listResourceAttachmentShareCandidates: vi.fn(async () => []),
    importResourceAttachment: vi.fn(async (): Promise<ResourceAttachmentImportOutcome> => {
      const imported = attachment({ id: "attachment-2", displayName: "New evidence" })
      attachments = [...attachments, imported]
      return { status: "imported", attachment: imported, deduplicated: false }
    }),
    addResourceAttachmentReference: vi.fn(async () => ({ changed: true })),
    removeResourceAttachmentReference: vi.fn(async () => ({ changed: true })),
    readResourceAttachment: vi.fn(
      async () => new TextEncoder().encode("preview text").buffer as ArrayBuffer,
    ),
    exportResourceAttachment: vi.fn(async () => ({
      attachmentId: "attachment-1",
      exportPath: "C:/Exports/Provider evidence.txt",
      contentHash: "hash",
      sizeBytes: 2048,
    })),
    quarantineResourceAttachment: vi.fn(async () => {
      attachments = attachments.map((item) => ({
        ...item,
        quarantineState: "quarantined" as const,
        previewable: false,
      }))
      return {
        attachment: attachments[0],
        findings: [],
        reasons: [],
      }
    }),
    purgeResourceAttachment: vi.fn(async () => {
      attachments = attachments.map((item) => ({
        ...item,
        state: "removed" as const,
        purgedAt: "2026-12-02T00:00:00Z",
      }))
      return {
        attachmentId: "attachment-1",
        displayName: "Provider evidence",
        affectedAttachments: 1,
        payloadRemoved: true,
        externalLocations: [],
        secureDeletionLimited: true,
      }
    }),
  }
  return { store, announcements, getAttachments: () => attachments }
}

function renderSection(
  store: ResourceAttachmentStore,
  props: Partial<Parameters<typeof ResourceAttachmentsSection>[0]> = {},
) {
  return render(
    <ResourceAttachmentsSection
      resourceId="resource-1"
      ownerLabel="OpenAI API"
      store={store}
      editable
      onAnnounce={vi.fn()}
      {...props}
    />,
  )
}

describe("ResourceAttachmentsSection", () => {
  it("lists encrypted attachments with reference and origin metadata", async () => {
    const { store } = fakeStore([attachment()])
    renderSection(store)
    expect(await screen.findByText("Provider evidence")).toBeInTheDocument()
    expect(screen.getByText("Encrypted")).toBeInTheDocument()
    expect(screen.getByText(/1 reference/)).toBeInTheDocument()
    expect(screen.getByText("Origin")).toBeInTheDocument()
    expect(
      screen.getByText(/Attachment versions and attachment trash are not available/),
    ).toBeInTheDocument()
  })

  it("requires a redaction confirmation before an import and announces the result", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([])
    renderSection(store)
    const importButton = screen.getByRole("button", { name: "Import private file" })
    expect(importButton).toBeEnabled()
    await user.click(importButton)
    const submit = screen.getByRole("button", { name: "Import and encrypt" })
    expect(submit).toBeDisabled()
    await user.type(screen.getByLabelText("Source file path"), "C:/evidence.txt")
    await user.click(screen.getByLabelText("I confirm that secrets in this file are redacted"))
    expect(submit).toBeEnabled()
    await user.click(submit)
    expect(await screen.findByText(/Attachment imported and encrypted/)).toBeInTheDocument()
    expect(store.importResourceAttachment).toHaveBeenCalledWith(
      "resource-1",
      null,
      "C:/evidence.txt",
      null,
      true,
    )
  })

  it("shows refused reasons without storing a value and keeps the import dialog open", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([])
    store.importResourceAttachment = vi.fn(async () => ({
      status: "refused" as const,
      findings: [{ category: "api_key" as const, count: 1 }],
      reasons: ["a possible API key"],
    }))
    renderSection(store)
    await user.click(screen.getByRole("button", { name: "Import private file" }))
    await user.type(screen.getByLabelText("Source file path"), "C:/evidence.txt")
    await user.click(screen.getByLabelText("I confirm that secrets in this file are redacted"))
    await user.click(screen.getByRole("button", { name: "Import and encrypt" }))
    expect(await screen.findByText(/a possible API key/)).toBeInTheDocument()
    expect(screen.getByText(/Nothing from this file was stored/)).toBeInTheDocument()
  })

  it("warns before exporting a plaintext copy and reports a failed export without a path", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([attachment()])
    renderSection(store)
    await user.click(await screen.findByRole("button", { name: "Export" }))
    expect(screen.getByText(/This export is not encrypted/)).toBeInTheDocument()
    expect(screen.getByText(/cannot purge or recall it/)).toBeInTheDocument()
    await user.type(screen.getByLabelText("Destination folder"), "C:/Exports")
    await user.click(screen.getByRole("button", { name: "Export plaintext copy" }))
    expect(
      await screen.findByText(/Exported to C:\/Exports\/Provider evidence.txt/),
    ).toBeInTheDocument()
    expect(store.exportResourceAttachment).toHaveBeenCalledWith(
      "resource-1",
      null,
      "attachment-1",
      "C:/Exports",
    )
  })

  it("blocks a failed export with a content-free error and no exported path", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([attachment()])
    store.exportResourceAttachment = vi.fn(async () => {
      throw { code: "crypto" }
    })
    renderSection(store)
    await user.click(await screen.findByRole("button", { name: "Export" }))
    await user.type(screen.getByLabelText("Destination folder"), "C:/Exports")
    await user.click(screen.getByRole("button", { name: "Export plaintext copy" }))
    expect(await screen.findByText(/Nothing was exported/)).toBeInTheDocument()
    expect(screen.queryByText(/Exported to/)).not.toBeInTheDocument()
  })

  it("requires confirmation to quarantine and purge active copies", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([attachment()])
    renderSection(store)
    await user.click(await screen.findByRole("button", { name: "Quarantine" }))
    expect(screen.getByText(/Quarantining does not delete any copy/)).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Quarantine attachment" }))
    expect(await screen.findByText(/Attachment quarantined/)).toBeInTheDocument()
    await waitFor(() =>
      expect(
        screen.getByText(/Blocked from preview, new references, and export/),
      ).toBeInTheDocument(),
    )
    await user.click(screen.getByRole("button", { name: "Purge managed copy" }))
    expect(screen.getByText(/First rotate or revoke the secret/)).toBeInTheDocument()
    const dialogs = screen.getAllByRole("dialog")
    await user.click(
      within(dialogs[dialogs.length - 1]).getByRole("button", { name: "Purge managed copy" }),
    )
    expect(await screen.findByText(/Purged 1 managed record/)).toBeInTheDocument()
    expect(store.purgeResourceAttachment).toHaveBeenCalledWith("resource-1", null, "attachment-1")
  })

  it("offers reference removal only while another reference remains", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([
      attachment({
        referenceCount: 2,
        references: [
          {
            ownerType: "resource",
            ownerId: "resource-1",
            label: "Resource: OpenAI API",
            isOrigin: true,
            removable: true,
          },
          {
            ownerType: "resource",
            ownerId: "resource-2",
            label: "Resource: Other",
            isOrigin: false,
            removable: true,
          },
        ],
      }),
    ])
    renderSection(store)
    await user.click(
      await screen.findByRole("button", {
        name: "Remove the OpenAI API reference from Provider evidence",
      }),
    )
    expect(store.removeResourceAttachmentReference).toHaveBeenCalledWith(
      "resource-1",
      null,
      "attachment-1",
    )
    expect(await screen.findByText(/Reference removed/)).toBeInTheDocument()
  })

  it("omits reference removal when this is the last reference", async () => {
    const { store } = fakeStore([attachment()])
    renderSection(store)
    expect(await screen.findByText("Provider evidence")).toBeInTheDocument()
    expect(
      screen.queryByRole("button", {
        name: "Remove the OpenAI API reference from Provider evidence",
      }),
    ).not.toBeInTheDocument()
  })

  it("is keyboard operable with accessible names and opens the import dialog from the keyboard", async () => {
    const user = userEvent.setup()
    const { store } = fakeStore([])
    renderSection(store)
    const importButton = screen.getByRole("button", { name: "Import private file" })
    importButton.focus()
    await user.keyboard("{Enter}")
    expect(await screen.findByRole("dialog")).toBeInTheDocument()
    expect(screen.getByLabelText("Source file path")).toBeInTheDocument()
  })

  it("labels an account attachment section distinctly", async () => {
    const { store } = fakeStore([])
    renderSection(store, {
      accountId: "account-1",
      ownerLabel: "account Primary in OpenAI API",
    })
    expect(await screen.findByRole("heading", { name: "Attachments" })).toBeInTheDocument()
    expect(screen.getByText(/Attachments for account Primary in OpenAI API/)).toBeInTheDocument()
    expect(store.listResourceAttachments).toHaveBeenCalledWith("resource-1", "account-1")
  })
})
