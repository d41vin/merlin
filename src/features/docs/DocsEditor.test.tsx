import { act, fireEvent, render, screen, waitFor } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { afterEach, describe, expect, it, vi } from "vitest"

import type { DocsEditorDocument, DocsSaveResult } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

import { DocsEditor } from "./DocsEditor"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"
const SOURCE = "---\ntitle: Notes\n---\n\n# Notes\n\nBody.\n"

function editorDocument(overrides: Partial<DocsEditorDocument> = {}): DocsEditorDocument {
  return {
    projectId: PROJECT_ID,
    relativePath: "notes.md",
    activeSide: "repository",
    source: SOURCE,
    contentHash: "a".repeat(64),
    sizeBytes: SOURCE.length,
    encoding: "utf-8",
    features: ["frontmatter"],
    baselineHash: "a".repeat(64),
    backupPending: false,
    blockedSaveCount: 0,
    lastSavedAt: null,
    ...overrides,
  }
}

function saveResult(overrides: Partial<DocsSaveResult> = {}): DocsSaveResult {
  return {
    relativePath: "notes.md",
    activeSide: "repository",
    contentHash: "b".repeat(64),
    savedAt: "2026-11-29T05:00:00Z",
    revisionCreated: true,
    backupPending: true,
    baselineHash: "a".repeat(64),
    ...overrides,
  }
}

function createFakeStore(initial: DocsEditorDocument) {
  const store: DocsStore = {
    kind: "native",
    getManifest: vi.fn(async () => {
      throw new Error("not used")
    }),
    scanManifest: vi.fn(async () => {
      throw new Error("not used")
    }),
    readDocument: vi.fn(async () => {
      throw new Error("not used")
    }),
    getBackupStatus: vi.fn(async () => {
      throw new Error("not used")
    }),
    enrollBackup: vi.fn(async () => {
      throw new Error("not used")
    }),
    deferBackup: vi.fn(async () => {
      throw new Error("not used")
    }),
    refreshBackup: vi.fn(async () => {
      throw new Error("not used")
    }),
    openDocument: vi.fn(async () => initial),
    saveDocument: vi.fn(async () => saveResult()),
    createDocument: vi.fn(async () => {
      throw new Error("not used")
    }),
    createFolder: vi.fn(async () => {
      throw new Error("not used")
    }),
    reconcile: vi.fn(async () => {
      throw new Error("not used")
    }),
    acknowledgeContext: vi.fn(),
    propagate: vi.fn(async () => {
      throw new Error("not used")
    }),
    listConflicts: vi.fn(async () => []),
    getConflictDetail: vi.fn(),
    resolveConflict: vi.fn(),
    listRecovery: vi.fn(async () => []),
    listTrash: vi.fn(async () => []),
    deleteDocument: vi.fn(),
    restoreTrash: vi.fn(),
    exportTrash: vi.fn(),
    purgeTrash: vi.fn(),
    listAttachments: vi.fn(async () => []),
    importAttachment: vi.fn(),
    registerSharedAttachment: vi.fn(),
    addAttachmentReference: vi.fn(),
    removeAttachmentReference: vi.fn(),
    removeAttachment: vi.fn(),
    quarantineAttachment: vi.fn(),
    purgeAttachment: vi.fn(),
    exportAttachment: vi.fn(),
    readAttachment: vi.fn(async () => new ArrayBuffer(0)),
    discardRecovery: vi.fn(async () => {}),
    recoverSync: vi.fn(async () => {}),
    startWatcher: vi.fn(async () => {}),
    stopWatcher: vi.fn(async () => {}),
    onWatcherHint: vi.fn(async () => () => {}),
  }
  return store
}

async function renderEditor(store: DocsStore, onClose = vi.fn()) {
  const view = render(
    <DocsEditor
      projectId={PROJECT_ID}
      relativePath="notes.md"
      store={store}
      onClose={onClose}
    />,
  )
  await act(async () => {
    await Promise.resolve()
  })
  return { view, onClose }
}

describe("docs editor", () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it("uses source mode for unsupported syntax and autosaves after one second", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(editorDocument())
    await renderEditor(store)

    const source = screen.getByLabelText("Markdown source editor") as HTMLTextAreaElement
    expect(source.value).toBe(SOURCE)
    await user.type(source, "X")
    expect(store.saveDocument).not.toHaveBeenCalled()
    await waitFor(() => expect(store.saveDocument).toHaveBeenCalledTimes(1), {
      timeout: 2_500,
    })

    expect(store.saveDocument).toHaveBeenCalledWith(
      PROJECT_ID,
      "notes.md",
      "repository",
      "a".repeat(64),
      `${SOURCE}X`,
    )
    expect(await screen.findByText("Saved")).toBeInTheDocument()
    expect(screen.getByText(/Project Store backup is not current/)).toBeInTheDocument()
  })

  it("saves immediately with Ctrl+S and keeps unsaved text on failure", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(editorDocument())
    vi.mocked(store.saveDocument).mockRejectedValueOnce({
      code: "save_blocked",
      message: "blocked",
    })
    await renderEditor(store)

    const source = screen.getByLabelText("Markdown source editor")
    await user.type(source, "!")
    fireEvent.keyDown(source, { key: "s", ctrlKey: true })

    expect(await screen.findByText(/active copy changed or became unavailable/)).toBeInTheDocument()
    expect((source as HTMLTextAreaElement).value).toBe(`${SOURCE}!`)
    expect(store.saveDocument).toHaveBeenCalledTimes(1)
    expect(screen.getByText("Save failed")).toBeInTheDocument()
  })

  it("closes only after a dirty document saves successfully", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(editorDocument())
    const onClose = vi.fn()
    await renderEditor(store, onClose)

    const source = screen.getByLabelText("Markdown source editor")
    await user.type(source, "!")
    await user.click(screen.getByRole("button", { name: "Close editor" }))

    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1))
    expect(store.saveDocument).toHaveBeenCalledTimes(1)
  })

  it("does not close when the dirty save is blocked", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(editorDocument())
    vi.mocked(store.saveDocument).mockRejectedValueOnce({ code: "save_blocked", message: "blocked" })
    const onClose = vi.fn()
    await renderEditor(store, onClose)

    await user.type(screen.getByLabelText("Markdown source editor"), "!")
    await user.click(screen.getByRole("button", { name: "Close editor" }))

    expect(await screen.findByText(/did not overwrite the file/)).toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
  })

  it("shows preserved-buffer and pending backup states without claiming current", async () => {
    const store = createFakeStore(
      editorDocument({ backupPending: true, blockedSaveCount: 1 }),
    )
    await renderEditor(store)

    expect(
      screen.getByText(/Project Store backup is not current/),
    ).toBeInTheDocument()
    expect(screen.getByText(/previous save was blocked/)).toBeInTheDocument()
  })

  it("disables editing for mixed line endings instead of rewriting them", async () => {
    const store = createFakeStore(
      editorDocument({ source: "# Mixed\r\nSecond\nThird\r\n", features: ["crlf"] }),
    )
    await renderEditor(store)

    const source = screen.getByLabelText("Markdown source editor") as HTMLTextAreaElement
    expect(source.readOnly).toBe(true)
    expect(screen.getByText(/mixed line endings/)).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Save now" })).toBeDisabled()
    expect(store.saveDocument).not.toHaveBeenCalled()
  })

  it("reports an open failure honestly", async () => {
    const store = createFakeStore(editorDocument())
    vi.mocked(store.openDocument).mockRejectedValueOnce(new Error("open failed"))
    await renderEditor(store)

    expect(
      await screen.findByText(/could not be opened for editing/),
    ).toBeInTheDocument()
  })
})
