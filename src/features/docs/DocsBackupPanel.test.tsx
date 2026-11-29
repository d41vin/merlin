import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type { DocsBackupReport, DocsBackupSummary } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

import { DocsBackupPanel } from "./DocsBackupPanel"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"

function backupSummary(overrides: Partial<DocsBackupSummary> = {}): DocsBackupSummary {
  return {
    projectId: PROJECT_ID,
    state: "not_created",
    backupRootPath: `C:/data/project-store/${PROJECT_ID}/docs`,
    backupRootAvailable: true,
    docsRootConfigured: true,
    docsRootChanged: false,
    repositoryConnected: true,
    repositoryBacked: true,
    repositoryAvailable: true,
    fileCount: 0,
    baselineCount: 0,
    missingSourceCount: 0,
    divergentCount: 0,
    pendingEditCount: 0,
    enrolledAt: null,
    lastRefreshedAt: null,
    lastVerifiedAt: null,
    ...overrides,
  }
}

function backupReport(
  summary: DocsBackupSummary,
  overrides: Partial<DocsBackupReport> = {},
): DocsBackupReport {
  return {
    summary,
    copied: 0,
    unchanged: 0,
    preserved: 0,
    missing: 0,
    skipped: 0,
    ...overrides,
  }
}

function createFakeStore(initial: DocsBackupSummary) {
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
    getBackupStatus: vi.fn(async () => initial),
    enrollBackup: vi.fn(async () =>
      backupReport(backupSummary({ state: "current", fileCount: 2, baselineCount: 2 }), {
        copied: 2,
      }),
    ),
    deferBackup: vi.fn(async () => backupSummary({ state: "deferred" })),
    refreshBackup: vi.fn(async () =>
      backupReport(backupSummary({ state: "current", fileCount: 2, baselineCount: 2 }), {
        unchanged: 2,
      }),
    ),
    openDocument: vi.fn(async () => {
      throw new Error("not used")
    }),
    saveDocument: vi.fn(async () => {
      throw new Error("not used")
    }),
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

describe("docs backup panel", () => {
  it("creates a backup only after an explicit confirmation", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(backupSummary())
    render(<DocsBackupPanel projectId={PROJECT_ID} store={store} />)

    expect(await screen.findByText("No backup yet")).toBeInTheDocument()
    expect(store.enrollBackup).not.toHaveBeenCalled()
    await user.click(screen.getByRole("button", { name: "Create backup" }))

    const dialog = screen.getByRole("dialog", { name: "Create Project Store backup?" })
    expect(
      within(dialog).getByText(/Repository files are not changed, renamed, or deleted/),
    ).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Create backup" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(store.enrollBackup).toHaveBeenCalledWith(PROJECT_ID)
    expect(await screen.findByText("Backup current")).toBeInTheDocument()
    expect(screen.getByText(/Project Store backup created\. 2 files copied/)).toBeInTheDocument()
    expect(screen.getAllByText("2")).toHaveLength(2)
  })

  it("explains store-only projects without offering a repository backup", async () => {
    const store = createFakeStore(
      backupSummary({
        state: "store_only",
        repositoryConnected: false,
        repositoryBacked: false,
        repositoryAvailable: false,
      }),
    )
    render(<DocsBackupPanel projectId={PROJECT_ID} store={store} />)

    expect(await screen.findByText("Store-only project")).toBeInTheDocument()
    expect(screen.getByText(/The Merlin Project Store is its document home/)).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: /Create backup|Refresh backup/ })).toBeNull()
    expect(store.enrollBackup).not.toHaveBeenCalled()
  })

  it("defers backup when the repository Docs root is unavailable", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(
      backupSummary({ repositoryAvailable: false, state: "not_created" }),
    )
    render(<DocsBackupPanel projectId={PROJECT_ID} store={store} />)

    expect(await screen.findByText(/repository Docs root is unavailable/)).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Create backup" })).toBeNull()
    await user.click(screen.getByRole("button", { name: "Defer backup" }))
    expect(store.deferBackup).toHaveBeenCalledWith(PROJECT_ID)
    expect(await screen.findByText("Backup deferred")).toBeInTheDocument()
    expect(screen.getByText(/did not copy or change any file/)).toBeInTheDocument()
  })

  it("requires confirmation before refreshing a recovery-required backup", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(
      backupSummary({
        state: "recovery_required",
        fileCount: 3,
        baselineCount: 2,
        divergentCount: 1,
      }),
    )
    render(<DocsBackupPanel projectId={PROJECT_ID} store={store} />)

    expect(await screen.findByText("Recovery required")).toBeInTheDocument()
    expect(store.refreshBackup).not.toHaveBeenCalled()
    await user.click(screen.getByRole("button", { name: "Review and refresh" }))
    const dialog = screen.getByRole("dialog", { name: "Review and refresh backup?" })
    expect(within(dialog).getByText(/will not overwrite it/)).toBeInTheDocument()
    await user.click(within(dialog).getByRole("button", { name: "Refresh backup" }))

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull())
    expect(store.refreshBackup).toHaveBeenCalledWith(PROJECT_ID)
    expect(await screen.findByText("Backup current")).toBeInTheDocument()
    expect(screen.getByText(/Backup refreshed\. 0 files copied, 2 already verified/)).toBeInTheDocument()
  })

  it("reports enrollment failure without claiming a backup exists", async () => {
    const user = userEvent.setup()
    const store = createFakeStore(backupSummary())
    vi.mocked(store.enrollBackup).mockRejectedValueOnce(new Error("enrollment failed"))
    render(<DocsBackupPanel projectId={PROJECT_ID} store={store} />)

    await user.click(await screen.findByRole("button", { name: "Create backup" }))
    const dialog = screen.getByRole("dialog", { name: "Create Project Store backup?" })
    await user.click(within(dialog).getByRole("button", { name: "Create backup" }))

    expect(
      await screen.findByText(/could not be created\. Repository files were not changed/),
    ).toBeInTheDocument()
    expect(screen.queryByText(/Project Store backup created/)).toBeNull()
    expect(screen.getByText("No backup yet")).toBeInTheDocument()
  })

  it("reports a status load failure honestly", async () => {
    const store = createFakeStore(backupSummary())
    vi.mocked(store.getBackupStatus).mockRejectedValueOnce(new Error("status failed"))
    render(<DocsBackupPanel projectId={PROJECT_ID} store={store} />)

    expect(
      await screen.findByText(/Backup status could not be loaded/),
    ).toBeInTheDocument()
  })
})
