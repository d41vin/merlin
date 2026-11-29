import { act, render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type {
  DocsDocument,
  DocsFileSummary,
  DocsManifest,
  DocsReconciliationResult,
  DocsSaveResult,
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

  it("lists conflicts read-only without resolution actions", async () => {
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
    expect(within(panel).queryByRole("button", { name: /Keep |Resolve|Compare/ })).toBeNull()
  })
})
