import { act, render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type {
  DocsConflictDetail,
  DocsConflictSummary,
  DocsDocument,
  DocsFileSummary,
  DocsManifest,
  DocsReconciliationResult,
  DocsRecoveryOperation,
  DocsSaveResult,
  DocsTrashEntry,
} from "@/docs/model"
import type { DocsStore } from "@/docs/store"

import { DocsBrowser } from "./DocsBrowser"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"

function file(relativePath: string, overrides: Partial<DocsFileSummary> = {}): DocsFileSummary {
  return {
    relativePath,
    kind: "markdown",
    sizeBytes: 120,
    modifiedAt: "2026-11-28T12:00:00Z",
    fileIdentity: null,
    contentHash: "a".repeat(64),
    encoding: "utf-8",
    features: [],
    status: "present",
    lastSeenAt: "2026-11-28T12:00:00Z",
    ...overrides,
  }
}

function manifest(
  files: DocsFileSummary[],
  scannedAt: string | null = null,
  folders: string[] = [],
): DocsManifest {
  return {
    projectId: PROJECT_ID,
    docsRootKind: "repository",
    docsRootRelativePath: "docs",
    files,
    folders,
    scannedAt,
  }
}

function documentFor(file: DocsFileSummary, source: string): DocsDocument {
  return {
    relativePath: file.relativePath,
    kind: file.kind,
    source,
    sizeBytes: source.length,
    modifiedAt: file.modifiedAt,
    contentHash: file.contentHash ?? "b".repeat(64),
    encoding: file.encoding,
    features: file.features,
  }
}

function saveResult(relativePath: string): DocsSaveResult {
  return {
    relativePath,
    activeSide: "repository",
    contentHash: "c".repeat(64),
    savedAt: "2026-11-29T05:00:00Z",
    revisionCreated: true,
    backupPending: true,
    baselineHash: null,
  }
}

function reconciliation(manifest: DocsManifest): DocsReconciliationResult {
  return {
    manifest,
    status: {
      projectId: PROJECT_ID,
      docsRootId: "root-id",
      docsRootAvailable: true,
      currentHead: null,
      currentBranch: null,
      lastObservedHead: null,
      lastObservedBranch: null,
      contextStatus: "not_applicable",
      contextChanged: false,
      contextPaused: false,
      pendingAdded: 0,
      pendingModified: 0,
      pendingMissing: 0,
      items: [],
      lastReconciledAt: "2026-11-29T05:00:00Z",
    },
  }
}

function conflictSummary(): DocsConflictSummary {
  return {
    id: "conflict-id",
    relativePath: "guide.md",
    repositoryHash: "b".repeat(64),
    backupHash: "c".repeat(64),
    baseHash: "a".repeat(64),
    repositoryHead: "d".repeat(40),
    repositoryBranch: "main",
    status: "open",
    createdAt: "2026-11-29T05:00:00Z",
  }
}

function conflictDetail(): DocsConflictDetail {
  return {
    id: "conflict-id",
    relativePath: "guide.md",
    status: "open",
    repositoryHash: "b".repeat(64),
    backupHash: "c".repeat(64),
    baseHash: "a".repeat(64),
    repositoryHead: "d".repeat(40),
    repositoryBranch: "main",
    createdAt: "2026-11-29T05:00:00Z",
    currentHead: "d".repeat(40),
    currentBranch: "main",
    currentContextStatus: "available",
    docsRootAvailable: true,
    contextMatches: true,
    recoveryRequired: false,
    contextReason: null,
    repository: {
      side: "repository",
      present: true,
      matchesConflict: true,
      contentHash: "b".repeat(64),
      sizeBytes: 12,
      encoding: "utf-8",
      source: "# Repository\n",
      reason: null,
    },
    backup: {
      side: "backup",
      present: true,
      matchesConflict: true,
      contentHash: "c".repeat(64),
      sizeBytes: 8,
      encoding: "utf-8",
      source: "# Backup\n",
      reason: null,
    },
    base: {
      side: "base",
      present: false,
      matchesConflict: false,
      contentHash: "a".repeat(64),
      sizeBytes: null,
      encoding: null,
      source: null,
      reason: "The base version content is not retained; its hash is recorded.",
    },
    availableActions: ["keep_repository", "keep_backup", "save_both", "resolved_content"],
  }
}

function recoveryOperation(): DocsRecoveryOperation {
  return {
    operationId: "operation-id",
    relativePath: "guide.md",
    state: "prepared",
    operationKind: "propagate",
    sourceSide: "repository",
    destinationSide: "backup",
    recoveryDetail: null,
    explanation:
      "No file write started. Merlin can discard this unused record and replan safely.",
    snapshotAvailable: false,
    stagingAvailable: false,
    canRetry: false,
    canDiscard: true,
    updatedAt: "2026-11-29T05:00:00Z",
  }
}

function trashEntry(overrides: Partial<DocsTrashEntry> = {}): DocsTrashEntry {
  return {
    id: "trash-id",
    relativePath: "guide.md",
    contentHash: "b".repeat(64),
    sizeBytes: 4096,
    sourceSide: "repository",
    deletedAt: "2026-11-29T05:00:00Z",
    purgeAfter: "2026-12-29T05:00:00Z",
    expired: false,
    payloadAvailable: true,
    ...overrides,
  }
}

function createFakeStore(initial: DocsManifest, scanResult?: DocsManifest) {
  let reconcileCount = 0
  const store: DocsStore = {
    kind: "native",
    getManifest: vi.fn(async () => initial),
    scanManifest: vi.fn(async () => scanResult ?? initial),
    readDocument: vi.fn(async (_projectId, relativePath) => {
      const target = initial.files.find((candidate) => candidate.relativePath === relativePath)
      if (!target) throw new Error("missing")
      return documentFor(target, `# ${target.relativePath}\n`)
    }),
    reconcile: vi.fn(async () => {
      reconcileCount += 1
      return reconciliation(reconcileCount === 1 ? initial : (scanResult ?? initial))
    }),
    acknowledgeContext: vi.fn(),
    propagate: vi.fn(async () => ({
      status: reconciliation(scanResult ?? initial).status,
      conflicts: [],
      propagatedToBackup: 0,
      propagatedToRepository: 0,
      synchronized: 0,
      conflictsCreated: 0,
      skippedAmbiguous: 0,
      failed: 0,
      paused: false,
      pausedReason: null,
    })),
    listConflicts: vi.fn(async () => []),
    getConflictDetail: vi.fn(async () => {
      throw new Error("conflict detail is not used by this test")
    }),
    resolveConflict: vi.fn(async () => {
      throw new Error("conflict resolution is not used by this test")
    }),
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
    getBackupStatus: vi.fn(async () => {
      throw new Error("backup status is not used by browser tests")
    }),
    enrollBackup: vi.fn(async () => {
      throw new Error("backup enrollment is not used by browser tests")
    }),
    deferBackup: vi.fn(async () => {
      throw new Error("backup deferral is not used by browser tests")
    }),
    refreshBackup: vi.fn(async () => {
      throw new Error("backup refresh is not used by browser tests")
    }),
    openDocument: vi.fn(async () => {
      throw new Error("editing is not used by browser tests")
    }),
    saveDocument: vi.fn(async () => {
      throw new Error("editing is not used by browser tests")
    }),
    createDocument: vi.fn(async () => {
      throw new Error("file creation is not used by browser tests")
    }),
    createFolder: vi.fn(async () => {
      throw new Error("folder creation is not used by browser tests")
    }),
  }
  return store
}

describe("docs browser", () => {
  it("shows an honest empty state and refreshes only on request", async () => {
    const user = userEvent.setup()
    const scanned = manifest([file("guide.md")], "2026-11-28T12:30:00Z")
    const store = createFakeStore(manifest([]), scanned)
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    expect(await screen.findByText(/No entries in this Docs root yet/)).toBeInTheDocument()
    expect(store.reconcile).toHaveBeenCalledTimes(1)

    await user.click(screen.getByRole("button", { name: "Check changes" }))

    expect(await screen.findByRole("treeitem", { name: "guide.md" })).toBeInTheDocument()
    expect(store.reconcile).toHaveBeenCalledWith(PROJECT_ID)
    expect(store.reconcile).toHaveBeenCalledTimes(2)
    expect(screen.getByText(/Reconciliation checked\. No pending changes were found/)).toBeInTheDocument()
  })

  it("opens Markdown in preview and shows the exact source on request", async () => {
    const user = userEvent.setup()
    const source = "# Guide\n\nA **safe** paragraph.\n"
    const guide = file("guide.md")
    const store = createFakeStore(manifest([guide]))
    vi.mocked(store.readDocument).mockResolvedValueOnce(documentFor(guide, source))
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("treeitem", { name: "guide.md" }))

    expect(await screen.findByRole("heading", { name: "Guide" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Preview" })).toHaveAttribute("aria-pressed", "true")
    await user.click(screen.getByRole("button", { name: "Source" }))
    expect(screen.getByLabelText("Document source")).toHaveTextContent("# Guide")
    expect(store.readDocument).toHaveBeenCalledWith(PROJECT_ID, "guide.md")
  })

  it("uses source fallback for frontmatter and never executes MDX", async () => {
    const user = userEvent.setup()
    const notes = file("notes.md")
    const mdx = file("diagram.mdx", { kind: "mdx" })
    const store = createFakeStore(manifest([notes, mdx]))
    vi.mocked(store.readDocument)
      .mockResolvedValueOnce(documentFor(notes, "---\ntitle: Notes\n---\n\n# Notes\n"))
      .mockResolvedValueOnce(
        documentFor(mdx, "import { Chart } from './Chart.js'\n\n<Chart value={1} />\n"),
      )
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("treeitem", { name: "notes.md" }))
    expect(await screen.findByText(/Source fallback for frontmatter/)).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Preview" })).toBeNull()
    expect(screen.getByLabelText("Document source")).toHaveTextContent("title: Notes")

    await user.click(screen.getByRole("treeitem", { name: "diagram.mdx" }))
    expect(await screen.findByText(/MDX is shown as inert source/)).toBeInTheDocument()
    expect(screen.getByLabelText("Document source")).toHaveTextContent("<Chart value={1} />")
  })

  it("does not open non-Markdown files or claim missing files are deleted", async () => {
    const user = userEvent.setup()
    const asset = file("asset.bin", { kind: "file", encoding: "unsupported" })
    const missing = file("missing.md", { status: "missing" })
    const store = createFakeStore(manifest([asset, missing]))
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("treeitem", { name: /asset\.bin/ }))
    expect(
      screen.getByText(/not a Markdown document, so Merlin does not open it/),
    ).toBeInTheDocument()
    expect(store.readDocument).not.toHaveBeenCalled()

    await user.click(screen.getByRole("treeitem", { name: /missing\.md/ }))
    expect(screen.getByText(/Merlin does not treat absence as deletion/)).toBeInTheDocument()
    expect(store.readDocument).not.toHaveBeenCalled()
  })

  it("supports keyboard tree navigation and opening a document", async () => {
    const user = userEvent.setup()
    const notes = file("nested/personal/notes.md")
    const store = createFakeStore(manifest([file("guide.md"), notes]))
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const nested = await screen.findByRole("treeitem", { name: "nested" })
    nested.focus()
    expect(nested).toHaveFocus()

    await user.keyboard("{ArrowDown}")
    const personal = screen.getByRole("treeitem", { name: "personal" })
    expect(personal).toHaveFocus()

    await user.keyboard("{ArrowLeft}")
    expect(personal).toHaveAttribute("aria-expanded", "false")
    await user.keyboard("{ArrowRight}")
    expect(personal).toHaveAttribute("aria-expanded", "true")

    await user.keyboard("{ArrowDown}")
    expect(screen.getByRole("treeitem", { name: "notes.md" })).toHaveFocus()
    await user.keyboard("{Enter}")

    expect(
      await screen.findByRole("heading", { level: 1, name: "nested/personal/notes.md" }),
    ).toBeInTheDocument()
    expect(store.readDocument).toHaveBeenCalledWith(PROJECT_ID, "nested/personal/notes.md")
  })

  it("reports scan and read failures without fabricating content", async () => {
    const user = userEvent.setup()
    const guide = file("guide.md")
    const store = createFakeStore(manifest([guide]))
    vi.mocked(store.readDocument).mockRejectedValueOnce(new Error("read failed"))
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await screen.findByRole("button", { name: "Check changes" })
    vi.mocked(store.reconcile).mockRejectedValueOnce(new Error("reconcile failed"))
    await user.click(screen.getByRole("button", { name: "Check changes" }))
    expect(await screen.findByRole("alert")).toHaveTextContent(/could not be checked/)

    await user.click(screen.getByRole("treeitem", { name: "guide.md" }))
    await waitFor(() =>
      expect(screen.getByText(/This document could not be read/)).toBeInTheDocument(),
    )
    expect(screen.queryByLabelText("Document source")).toBeNull()
  })

  it("shows empty folders and opens the editor on request", async () => {
    const user = userEvent.setup()
    const guide = file("guide.md")
    const store = createFakeStore(manifest([guide], null, ["empty"]))
    const onEdit = vi.fn()
    render(<DocsBrowser projectId={PROJECT_ID} store={store} onEdit={onEdit} />)

    expect(await screen.findByRole("treeitem", { name: "empty" })).toBeInTheDocument()
    await user.click(screen.getByRole("treeitem", { name: "guide.md" }))
    await user.click(await screen.findByRole("button", { name: "Edit" }))
    expect(onEdit).toHaveBeenCalledWith("guide.md")
  })

  it("creates a Markdown file explicitly and refreshes the manifest", async () => {
    const user = userEvent.setup()
    const guide = file("guide.md")
    const created = file("new.md")
    const store = createFakeStore(manifest([guide]), manifest([guide, created], null, ["notes"]))
    vi.mocked(store.createDocument).mockResolvedValueOnce(saveResult("new.md"))
    const onEdit = vi.fn()
    render(<DocsBrowser projectId={PROJECT_ID} store={store} onEdit={onEdit} />)

    await screen.findByRole("treeitem", { name: "guide.md" })
    await user.click(screen.getByRole("button", { name: "New file" }))
    const dialog = screen.getByRole("dialog", { name: "New Markdown file" })
    await user.type(within(dialog).getByRole("textbox", { name: "File path" }), "new.md")
    await user.type(
      within(dialog).getByRole("textbox", { name: "Initial content (optional)" }),
      "# New\n",
    )
    await user.click(within(dialog).getByRole("button", { name: "Create file" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(store.createDocument).toHaveBeenCalledWith(PROJECT_ID, "new.md", "# New\n")
    expect(store.reconcile).toHaveBeenCalledWith(PROJECT_ID)
    expect(await screen.findByText(/Created file new.md in the repository/)).toBeInTheDocument()
    expect(screen.getByRole("treeitem", { name: "notes" })).toBeInTheDocument()
    expect(onEdit).toHaveBeenCalledWith("new.md")
  })

  it("creates a folder explicitly and keeps it visible", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(manifest([]), manifest([], null, ["notes"]))
    vi.mocked(store.createFolder).mockResolvedValueOnce({
      relativePath: "notes",
      activeSide: "repository",
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await screen.findByText(/No entries in this Docs root yet/)
    await user.click(screen.getByRole("button", { name: "New folder" }))
    const dialog = screen.getByRole("dialog", { name: "New folder" })
    await user.type(within(dialog).getByRole("textbox", { name: "Folder path" }), "notes")
    await user.click(within(dialog).getByRole("button", { name: "Create folder" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(store.createFolder).toHaveBeenCalledWith(PROJECT_ID, "notes")
    expect(await screen.findByRole("treeitem", { name: "notes" })).toBeInTheDocument()
    expect(screen.getByText(/Created folder notes in the repository/)).toBeInTheDocument()
  })

  it("shows pending changes and a paused branch context", async () => {
    const initial = manifest([file("guide.md"), file("new.md")], null, ["empty"])
    const store = createFakeStore(initial)
    const base = reconciliation(initial).status
    vi.mocked(store.reconcile).mockResolvedValueOnce({
      manifest: initial,
      status: {
        ...base,
        contextStatus: "available",
        contextChanged: true,
        contextPaused: true,
        currentBranch: "feature",
        lastObservedBranch: "main",
        pendingAdded: 1,
        pendingModified: 1,
        pendingMissing: 1,
        items: [
          { relativePath: "new.md", kind: "added", referenceHash: null, currentHash: "a".repeat(64) },
          {
            relativePath: "guide.md",
            kind: "modified",
            referenceHash: "b".repeat(64),
            currentHash: "c".repeat(64),
          },
          {
            relativePath: "gone.md",
            kind: "missing",
            referenceHash: "d".repeat(64),
            currentHash: null,
          },
        ],
      },
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const panel = await screen.findByRole("region", { name: "Docs reconciliation" })
    expect(within(panel).getByText(/from main to feature/)).toBeInTheDocument()
    expect(within(panel).getByText(/1 added · 1 modified · 1 missing/)).toBeInTheDocument()
    expect(within(panel).getByText("new.md")).toBeInTheDocument()
    expect(within(panel).getByText("guide.md")).toBeInTheDocument()
    expect(within(panel).getByText("gone.md")).toBeInTheDocument()
    expect(within(panel).getByText("Added")).toBeInTheDocument()
    expect(within(panel).getByText("Modified")).toBeInTheDocument()
    expect(within(panel).getByText("Missing")).toBeInTheDocument()
    expect(within(panel).getByText(/not deletions/)).toBeInTheDocument()
  })

  it("reconciles after a watcher hint", async () => {
    const store = createFakeStore(manifest([file("guide.md")]))
    let trigger: (() => void) | null = null
    vi.mocked(store.onWatcherHint).mockImplementation(async (callback) => {
      trigger = () => callback("changed")
      return () => {}
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await screen.findByRole("treeitem", { name: "guide.md" })
    expect(store.reconcile).toHaveBeenCalledTimes(1)
    act(() => {
      trigger?.()
    })
    await waitFor(() => expect(store.reconcile).toHaveBeenCalledTimes(2), { timeout: 2_000 })
    expect(
      await screen.findByText(/Reconciliation checked|Reconciliation found/),
    ).toBeInTheDocument()
  })

  it("propagates safe changes only when pending and not paused", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    const base = reconciliation(initial).status
    vi.mocked(store.reconcile).mockResolvedValue({
      manifest: initial,
      status: {
        ...base,
        pendingModified: 1,
        items: [
          {
            relativePath: "guide.md",
            kind: "modified",
            referenceHash: "a".repeat(64),
            currentHash: "b".repeat(64),
          },
        ],
      },
    })
    vi.mocked(store.listConflicts).mockResolvedValue([])
    vi.mocked(store.propagate).mockResolvedValue({
      status: { ...base, contextStatus: "available", pendingModified: 0, items: [] },
      conflicts: [],
      propagatedToBackup: 1,
      propagatedToRepository: 0,
      synchronized: 0,
      conflictsCreated: 0,
      skippedAmbiguous: 0,
      failed: 0,
      paused: false,
      pausedReason: null,
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("button", { name: "Propagate safe changes" }))
    expect(store.propagate).toHaveBeenCalledWith(PROJECT_ID)
    expect(await screen.findByText(/Propagation complete\. 1 copied to backup/)).toBeInTheDocument()
    expect(store.getManifest).toHaveBeenCalledWith(PROJECT_ID)
  })

  it("lists conflicts with an explicit review action", async () => {
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    const base = reconciliation(initial).status
    vi.mocked(store.reconcile).mockResolvedValue({
      manifest: initial,
      status: {
        ...base,
        contextStatus: "available",
        pendingModified: 1,
        items: [
          {
            relativePath: "guide.md",
            kind: "modified",
            referenceHash: "a".repeat(64),
            currentHash: "b".repeat(64),
          },
        ],
      },
    })
    vi.mocked(store.listConflicts).mockResolvedValue([
      {
        id: "conflict-id",
        relativePath: "guide.md",
        repositoryHash: "b".repeat(64),
        backupHash: "c".repeat(64),
        baseHash: "a".repeat(64),
        repositoryHead: "d".repeat(40),
        repositoryBranch: "main",
        status: "open",
        createdAt: "2026-11-29T05:00:00Z",
      },
    ])
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const panel = await screen.findByRole("region", { name: "Docs reconciliation" })
    expect(within(panel).getByText(/1 open conflict/)).toBeInTheDocument()
    const conflictList = within(panel).getByRole("list", { name: "Docs conflicts" })
    expect(within(conflictList).getByText("guide.md")).toBeInTheDocument()
    expect(within(conflictList).getByText(/repo bbbbbbbb/)).toBeInTheDocument()
    const review = within(conflictList).getByRole("button", { name: "Review conflict" })
    expect(review).toBeVisible()
    expect(within(panel).queryByRole("button", { name: /^Keep |^Save |^Compare/ })).toBeNull()
  })

  it("opens the dedicated conflict surface and restores focus on close", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    vi.mocked(store.listConflicts).mockResolvedValue([conflictSummary()])
    vi.mocked(store.getConflictDetail).mockResolvedValue(conflictDetail())
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const review = await screen.findByRole("button", { name: "Review conflict" })
    await user.click(review)
    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    expect(within(surface).getByText("# Repository")).toBeInTheDocument()
    expect(within(surface).getByText("# Backup")).toBeInTheDocument()
    expect(within(surface).getByText(/Base version \(hash aaaaaaaa\)/)).toBeInTheDocument()
    expect(within(surface).getByRole("button", { name: "Keep repository version" })).toBeVisible()
    expect(within(surface).getByRole("button", { name: "Keep backup version" })).toBeVisible()
    expect(
      within(surface).getByRole("button", { name: "Save both as separate copies" }),
    ).toBeVisible()
    expect(within(surface).getByRole("button", { name: "Compare and resolve" })).toBeVisible()

    await user.click(within(surface).getByRole("button", { name: "Back to Docs" }))
    expect(await screen.findByRole("treeitem", { name: "guide.md" })).toBeInTheDocument()
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Review conflict" })).toHaveFocus(),
    )
  })

  it("resolves a conflict only after confirmation and refreshes the Docs view", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    vi.mocked(store.listConflicts).mockResolvedValueOnce([conflictSummary()]).mockResolvedValue([])
    vi.mocked(store.getConflictDetail).mockResolvedValue(conflictDetail())
    vi.mocked(store.resolveConflict).mockResolvedValue({
      conflictId: "conflict-id",
      relativePath: "guide.md",
      action: "keep_repository",
      resolvedHash: "b".repeat(64),
      savedPath: null,
      baselineAdvanced: true,
      resolvedAt: "2026-11-29T06:00:00Z",
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("button", { name: "Review conflict" }))
    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    await user.click(within(surface).getByRole("button", { name: "Keep repository version" }))
    const dialog = screen.getByRole("dialog", { name: "Keep the repository version?" })
    await user.click(
      within(dialog).getByRole("button", { name: "Keep repository version" }),
    )

    await waitFor(() =>
      expect(store.resolveConflict).toHaveBeenCalledWith(
        PROJECT_ID,
        "conflict-id",
        "keep_repository",
        "b".repeat(64),
        "c".repeat(64),
        null,
      ),
    )
    expect(
      await screen.findByText(/Conflict resolved\. Both copies now match the verified baseline/),
    ).toBeInTheDocument()
    await waitFor(() =>
      expect(
        screen.queryByRole("region", { name: "Conflict resolution: guide.md" }),
      ).toBeNull(),
    )
    expect(screen.getByRole("treeitem", { name: "guide.md" })).toBeInTheDocument()
  })

  it("shows recovery-required operations and discards only prepared records", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    vi.mocked(store.listRecovery)
      .mockResolvedValueOnce([recoveryOperation()])
      .mockResolvedValue([])
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const recovery = await screen.findByRole("region", { name: "Docs recovery" })
    expect(within(recovery).getByText(/No file write started/)).toBeInTheDocument()
    expect(within(recovery).getByText("Not started")).toBeInTheDocument()
    await user.click(within(recovery).getByRole("button", { name: "Discard unused record" }))
    const dialog = screen.getByRole("dialog", {
      name: "Discard the unused prepared operation?",
    })
    await user.click(within(dialog).getByRole("button", { name: "Discard record" }))

    await waitFor(() =>
      expect(store.discardRecovery).toHaveBeenCalledWith(PROJECT_ID, "operation-id"),
    )
    expect(
      await screen.findByText(/The unused prepared operation was discarded/),
    ).toBeInTheDocument()
  })

  it("moves a document to Trash only after an explicit confirmation", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    vi.mocked(store.reconcile)
      .mockResolvedValueOnce(reconciliation(initial))
      .mockResolvedValue(reconciliation(manifest([])))
    vi.mocked(store.listTrash)
      .mockResolvedValueOnce([])
      .mockResolvedValue([trashEntry()])
    vi.mocked(store.deleteDocument).mockResolvedValue({
      relativePath: "guide.md",
      trash: trashEntry(),
      removedRepository: true,
      removedBackup: true,
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("treeitem", { name: "guide.md" }))
    await user.click(await screen.findByRole("button", { name: "Delete" }))
    const dialog = screen.getByRole("dialog", { name: "Move guide.md to Trash?" })
    await user.click(within(dialog).getByRole("button", { name: "Move to Trash" }))

    await waitFor(() =>
      expect(store.deleteDocument).toHaveBeenCalledWith(
        PROJECT_ID,
        "guide.md",
        "a".repeat(64),
      ),
    )
    expect(
      await screen.findByText(/Deleted guide\.md\. It is recoverable from Trash for 30 days/),
    ).toBeInTheDocument()
    expect(await screen.findByRole("region", { name: "Docs Trash" })).toBeInTheDocument()
    expect(screen.getByText(/Purge after/)).toBeInTheDocument()
  })

  it("restores or purges a Trash entry only after confirmation", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    vi.mocked(store.listTrash)
      .mockResolvedValueOnce([trashEntry()])
      .mockResolvedValue([])
    vi.mocked(store.restoreTrash).mockResolvedValue({
      relativePath: "guide.md",
      contentHash: "b".repeat(64),
      restoredSides: ["repository", "backup"],
      baselineAdvanced: true,
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const trash = await screen.findByRole("region", { name: "Docs Trash" })
    await user.click(within(trash).getByRole("button", { name: "Restore" }))
    const restoreDialog = screen.getByRole("dialog", { name: "Restore guide.md?" })
    await user.click(
      within(restoreDialog).getByRole("button", { name: "Restore document" }),
    )
    await waitFor(() =>
      expect(store.restoreTrash).toHaveBeenCalledWith(PROJECT_ID, "trash-id"),
    )
    expect(
      await screen.findByText(/Restored guide\.md to repository and backup/),
    ).toBeInTheDocument()
  })

  it("warns before a permanent Trash purge and disables unavailable payloads", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    vi.mocked(store.listTrash)
      .mockResolvedValueOnce([trashEntry({ expired: true })])
      .mockResolvedValue([])
    vi.mocked(store.purgeTrash).mockResolvedValue({
      trashId: "trash-id",
      relativePath: "guide.md",
      purged: true,
    })
    const { unmount } = render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    const trash = await screen.findByRole("region", { name: "Docs Trash" })
    expect(within(trash).getByText("Retention ended")).toBeInTheDocument()
    await user.click(within(trash).getByRole("button", { name: "Purge…" }))
    const dialog = screen.getByRole("dialog", {
      name: "Permanently purge guide.md?",
    })
    expect(
      within(dialog).getByText(/only user-restorable copy Merlin controls/),
    ).toBeInTheDocument()
    await user.click(
      within(dialog).getByRole("button", { name: "Permanently purge" }),
    )
    await waitFor(() =>
      expect(store.purgeTrash).toHaveBeenCalledWith(PROJECT_ID, "trash-id"),
    )
    expect(
      await screen.findByText(/Permanently purged guide\.md from Merlin Trash/),
    ).toBeInTheDocument()

    unmount()
    const unavailableStore = createFakeStore(initial)
    vi.mocked(unavailableStore.listTrash).mockResolvedValue([
      trashEntry({ payloadAvailable: false }),
    ])
    render(<DocsBrowser projectId={PROJECT_ID} store={unavailableStore} />)
    const unavailableTrash = await screen.findByRole("region", { name: "Docs Trash" })
    expect(
      within(unavailableTrash).getByText(/trash payload is unavailable/),
    ).toBeInTheDocument()
    expect(within(unavailableTrash).getByRole("button", { name: "Restore" })).toBeDisabled()
    expect(within(unavailableTrash).getByRole("button", { name: "Export copy" })).toBeDisabled()
    expect(within(unavailableTrash).getByRole("button", { name: "Purge…" })).toBeDisabled()
  })

  it("requires explicit confirmation before accepting a changed branch context", async () => {
    const user = userEvent.setup()
    const initial = manifest([file("guide.md")])
    const store = createFakeStore(initial)
    const base = reconciliation(initial).status
    vi.mocked(store.reconcile).mockResolvedValue({
      manifest: initial,
      status: {
        ...base,
        contextStatus: "available",
        contextChanged: true,
        contextPaused: true,
        currentHead: "d".repeat(40),
        currentBranch: "feature",
        lastObservedHead: "e".repeat(40),
        lastObservedBranch: "main",
        pendingMissing: 1,
        items: [
          {
            relativePath: "old.md",
            kind: "missing",
            referenceHash: "f".repeat(64),
            currentHash: null,
          },
        ],
      },
    })
    vi.mocked(store.acknowledgeContext).mockResolvedValue({
      manifest: initial,
      status: {
        ...base,
        contextStatus: "available",
        contextChanged: false,
        contextPaused: false,
        currentHead: "d".repeat(40),
        currentBranch: "feature",
        lastObservedHead: "d".repeat(40),
        lastObservedBranch: "feature",
      },
    })
    render(<DocsBrowser projectId={PROJECT_ID} store={store} />)

    expect(await screen.findByText(/from main to feature/)).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Use this branch context" }))
    const dialog = screen.getByRole("dialog", {
      name: "Confirm the new repository context?",
    })
    expect(
      within(dialog).getByText(/Files that existed only on the previous branch are not recreated/),
    ).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Confirm context" }))

    await waitFor(() => expect(store.acknowledgeContext).toHaveBeenCalledWith(PROJECT_ID))
    expect(
      await screen.findByText(/Repository context confirmed for feature/),
    ).toBeInTheDocument()
    expect(store.propagate).not.toHaveBeenCalled()
  })
})
