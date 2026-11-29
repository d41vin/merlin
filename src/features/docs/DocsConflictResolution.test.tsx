import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import type { DocsConflictDetail } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

import { DocsConflictResolution } from "./DocsConflictResolution"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"
const CONFLICT_ID = "conflict-id"

function detail(overrides: Partial<DocsConflictDetail> = {}): DocsConflictDetail {
  return {
    id: CONFLICT_ID,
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
    ...overrides,
  }
}

function createStore(detailResult: DocsConflictDetail): DocsStore {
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
    listConflicts: vi.fn(),
    getConflictDetail: vi.fn(async () => detailResult),
    resolveConflict: vi.fn(async () => ({
      conflictId: CONFLICT_ID,
      relativePath: "guide.md",
      action: "resolved_content" as const,
      resolvedHash: "e".repeat(64),
      savedPath: null,
      baselineAdvanced: true,
      resolvedAt: "2026-11-29T06:00:00Z",
    })),
    listRecovery: vi.fn(),
    listTrash: vi.fn(),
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
    discardRecovery: vi.fn(),
    recoverSync: vi.fn(),
    startWatcher: vi.fn(),
    stopWatcher: vi.fn(),
    onWatcherHint: vi.fn(),
  }
}

describe("docs conflict resolution", () => {
  it("shows both versions, the recorded base hash, and the current context", async () => {
    const store = createStore(detail())
    render(
      <DocsConflictResolution
        projectId={PROJECT_ID}
        conflictId={CONFLICT_ID}
        store={store}
        onClose={vi.fn()}
        onResolved={vi.fn()}
      />,
    )

    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    expect(within(surface).getByText("# Repository")).toBeInTheDocument()
    expect(within(surface).getByText("# Backup")).toBeInTheDocument()
    expect(within(surface).getByText(/Base version \(hash aaaaaaaa\)/)).toBeInTheDocument()
    expect(within(surface).getByText(/Repository context matches main/)).toBeInTheDocument()
  })

  it("keeps unsafe Markdown in exact source mode without a preview control", async () => {
    const unsafe = detail({
      repository: {
        side: "repository",
        present: true,
        matchesConflict: true,
        contentHash: "b".repeat(64),
        sizeBytes: 48,
        encoding: "utf-8",
        source: "---\ntitle: Repo\n---\n\n<script>alert(1)</script>\n",
        reason: null,
      },
    })
    const store = createStore(unsafe)
    render(
      <DocsConflictResolution
        projectId={PROJECT_ID}
        conflictId={CONFLICT_ID}
        store={store}
        onClose={vi.fn()}
        onResolved={vi.fn()}
      />,
    )

    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    const repository = within(surface).getByRole("region", { name: "Repository version" })
    expect(within(repository).getByText(/Source fallback for frontmatter, html/)).toBeInTheDocument()
    expect(within(repository).queryByRole("button", { name: "Preview" })).toBeNull()
    expect(within(repository).getByLabelText("Repository version source")).toHaveTextContent(
      "<script>alert(1)</script>",
    )
  })

  it("disables every action when the context changed and explains why", async () => {
    const store = createStore(
      detail({
        currentBranch: "feature",
        contextMatches: false,
        contextReason:
          "Repository HEAD or branch context changed after this conflict was recorded. Review the conflict again before choosing a resolution.",
        availableActions: [],
      }),
    )
    render(
      <DocsConflictResolution
        projectId={PROJECT_ID}
        conflictId={CONFLICT_ID}
        store={store}
        onClose={vi.fn()}
        onResolved={vi.fn()}
      />,
    )

    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    expect(within(surface).getByText(/context changed after this conflict/)).toBeInTheDocument()
    expect(within(surface).getByRole("button", { name: "Keep repository version" })).toBeDisabled()
    expect(within(surface).getByRole("button", { name: "Keep backup version" })).toBeDisabled()
    expect(
      within(surface).getByRole("button", { name: "Save both as separate copies" }),
    ).toBeDisabled()
    expect(within(surface).getByRole("button", { name: "Compare and resolve" })).toBeDisabled()
    expect(within(surface).getByText(/No resolution action is available/)).toBeInTheDocument()
  })

  it("saves resolved content to both copies after an explicit confirmation", async () => {
    const user = userEvent.setup()
    const store = createStore(detail())
    const onResolved = vi.fn()
    render(
      <DocsConflictResolution
        projectId={PROJECT_ID}
        conflictId={CONFLICT_ID}
        store={store}
        onClose={vi.fn()}
        onResolved={onResolved}
      />,
    )

    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    await user.click(within(surface).getByRole("button", { name: "Compare and resolve" }))
    const content = within(surface).getByRole("textbox", { name: "Resolved content" })
    await user.clear(content)
    await user.type(content, "# Merged")
    await user.click(within(surface).getByRole("button", { name: "Save resolved version" }))
    const dialog = screen.getByRole("dialog", { name: "Save the resolved version?" })
    await user.click(within(dialog).getByRole("button", { name: "Save resolved version" }))

    await waitFor(() =>
      expect(store.resolveConflict).toHaveBeenCalledWith(
        PROJECT_ID,
        CONFLICT_ID,
        "resolved_content",
        "b".repeat(64),
        "c".repeat(64),
        "# Merged",
      ),
    )
    await waitFor(() => expect(onResolved).toHaveBeenCalled())
  })

  it("saves both versions and announces the preserved path", async () => {
    const user = userEvent.setup()
    const store = createStore(detail())
    vi.mocked(store.resolveConflict).mockResolvedValue({
      conflictId: CONFLICT_ID,
      relativePath: "guide.md",
      action: "save_both",
      resolvedHash: "b".repeat(64),
      savedPath: "guide (backup conflict cccccccc).md",
      baselineAdvanced: true,
      resolvedAt: "2026-11-29T06:00:00Z",
    })
    const onResolved = vi.fn()
    render(
      <DocsConflictResolution
        projectId={PROJECT_ID}
        conflictId={CONFLICT_ID}
        store={store}
        onClose={vi.fn()}
        onResolved={onResolved}
      />,
    )

    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    await user.click(
      within(surface).getByRole("button", { name: "Save both as separate copies" }),
    )
    const dialog = screen.getByRole("dialog", { name: "Save both versions?" })
    await user.click(within(dialog).getByRole("button", { name: "Save both versions" }))

    await waitFor(() =>
      expect(store.resolveConflict).toHaveBeenCalledWith(
        PROJECT_ID,
        CONFLICT_ID,
        "save_both",
        "b".repeat(64),
        "c".repeat(64),
        null,
      ),
    )
    expect(
      await screen.findByText(/The backup version was preserved as guide \(backup conflict/),
    ).toBeInTheDocument()
    expect(onResolved).toHaveBeenCalledWith(
      expect.objectContaining({ savedPath: "guide (backup conflict cccccccc).md" }),
    )
  })

  it("reports a failed resolution without claiming either side was overwritten", async () => {
    const user = userEvent.setup()
    const store = createStore(detail())
    vi.mocked(store.resolveConflict).mockRejectedValue(new Error("changed"))
    render(
      <DocsConflictResolution
        projectId={PROJECT_ID}
        conflictId={CONFLICT_ID}
        store={store}
        onClose={vi.fn()}
        onResolved={vi.fn()}
      />,
    )

    const surface = await screen.findByRole("region", {
      name: "Conflict resolution: guide.md",
    })
    await user.click(within(surface).getByRole("button", { name: "Keep backup version" }))
    const dialog = screen.getByRole("dialog", { name: "Keep the backup version?" })
    await user.click(within(dialog).getByRole("button", { name: "Keep backup version" }))

    expect(
      await screen.findByText(/No copy was overwritten; check changes/),
    ).toBeInTheDocument()
  })
})
