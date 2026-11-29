import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

import type {
  DocsActiveSide,
  DocsBackupReport,
  DocsBackupSummary,
  DocsConflictAction,
  DocsConflictDetail,
  DocsConflictResolution,
  DocsConflictSummary,
  DocsDocument,
  DocsEditorDocument,
  DocsFolderResult,
  DocsManifest,
  DocsPropagationReport,
  DocsReconciliationResult,
  DocsRecoveryOperation,
  DocsSaveResult,
  DocsWatchKind,
} from "@/docs/model"

export interface DocsStore {
  readonly kind: "native" | "browser-unavailable"
  getManifest(projectId: string): Promise<DocsManifest>
  scanManifest(projectId: string): Promise<DocsManifest>
  readDocument(projectId: string, relativePath: string): Promise<DocsDocument>
  getBackupStatus(projectId: string): Promise<DocsBackupSummary>
  enrollBackup(projectId: string): Promise<DocsBackupReport>
  deferBackup(projectId: string): Promise<DocsBackupSummary>
  refreshBackup(projectId: string): Promise<DocsBackupReport>
  openDocument(projectId: string, relativePath: string): Promise<DocsEditorDocument>
  saveDocument(
    projectId: string,
    relativePath: string,
    side: DocsActiveSide,
    expectedHash: string,
    source: string,
  ): Promise<DocsSaveResult>
  createDocument(
    projectId: string,
    relativePath: string,
    source: string,
  ): Promise<DocsSaveResult>
  createFolder(projectId: string, relativePath: string): Promise<DocsFolderResult>
  reconcile(projectId: string): Promise<DocsReconciliationResult>
  propagate(projectId: string): Promise<DocsPropagationReport>
  listConflicts(projectId: string): Promise<DocsConflictSummary[]>
  getConflictDetail(projectId: string, conflictId: string): Promise<DocsConflictDetail>
  resolveConflict(
    projectId: string,
    conflictId: string,
    action: DocsConflictAction,
    expectedRepositoryHash: string | null,
    expectedBackupHash: string | null,
    resolvedSource?: string | null,
  ): Promise<DocsConflictResolution>
  listRecovery(projectId: string): Promise<DocsRecoveryOperation[]>
  discardRecovery(projectId: string, operationId: string): Promise<void>
  recoverSync(projectId: string): Promise<void>
  startWatcher(projectId: string): Promise<void>
  stopWatcher(): Promise<void>
  onWatcherHint(callback: (kind: DocsWatchKind) => void): Promise<() => void>
}

export function createDocsStore(): DocsStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      getManifest: (projectId) => invoke<DocsManifest>("docs_manifest_get", { projectId }),
      scanManifest: (projectId) => invoke<DocsManifest>("docs_manifest_scan", { projectId }),
      readDocument: (projectId, relativePath) =>
        invoke<DocsDocument>("docs_document_read", { projectId, relativePath }),
      getBackupStatus: (projectId) =>
        invoke<DocsBackupSummary>("docs_backup_status", { projectId }),
      enrollBackup: (projectId) => invoke<DocsBackupReport>("docs_backup_enroll", { projectId }),
      deferBackup: (projectId) => invoke<DocsBackupSummary>("docs_backup_defer", { projectId }),
      refreshBackup: (projectId) => invoke<DocsBackupReport>("docs_backup_refresh", { projectId }),
      openDocument: (projectId, relativePath) =>
        invoke<DocsEditorDocument>("docs_editor_open", { projectId, relativePath }),
      saveDocument: (projectId, relativePath, side, expectedHash, source) =>
        invoke<DocsSaveResult>("docs_editor_save", {
          projectId,
          relativePath,
          side,
          expectedHash,
          source,
        }),
      createDocument: (projectId, relativePath, source) =>
        invoke<DocsSaveResult>("docs_file_create", { projectId, relativePath, source }),
      createFolder: (projectId, relativePath) =>
        invoke<DocsFolderResult>("docs_folder_create", { projectId, relativePath }),
      reconcile: (projectId) =>
        invoke<DocsReconciliationResult>("docs_reconcile", { projectId }),
      propagate: (projectId) =>
        invoke<DocsPropagationReport>("docs_propagate", { projectId }),
      listConflicts: (projectId) =>
        invoke<DocsConflictSummary[]>("docs_conflicts_list", { projectId }),
      getConflictDetail: (projectId, conflictId) =>
        invoke<DocsConflictDetail>("docs_conflict_detail", { projectId, conflictId }),
      resolveConflict: (
        projectId,
        conflictId,
        action,
        expectedRepositoryHash,
        expectedBackupHash,
        resolvedSource = null,
      ) =>
        invoke<DocsConflictResolution>("docs_conflict_resolve", {
          projectId,
          conflictId,
          action,
          expectedRepositoryHash,
          expectedBackupHash,
          resolvedSource,
        }),
      listRecovery: (projectId) =>
        invoke<DocsRecoveryOperation[]>("docs_recovery_list", { projectId }),
      discardRecovery: (projectId, operationId) =>
        invoke<void>("docs_recovery_discard", { projectId, operationId }),
      recoverSync: (projectId) => invoke<void>("docs_sync_recover", { projectId }),
      startWatcher: (projectId) => invoke<void>("docs_watch_start", { projectId }),
      stopWatcher: () => invoke<void>("docs_watch_stop"),
      onWatcherHint: async (callback) => {
        const unlisten = await listen<{ projectId: string; kind: DocsWatchKind }>(
          "docs-changed",
          (event) => callback(event.payload.kind),
        )
        return unlisten
      },
    }
  }

  const unavailable = () =>
    Promise.reject(
      new Error("Docs browsing is only available in the Merlin desktop application"),
    )
  return {
    kind: "browser-unavailable",
    getManifest: unavailable,
    scanManifest: unavailable,
    readDocument: unavailable,
    getBackupStatus: unavailable,
    enrollBackup: unavailable,
    deferBackup: unavailable,
    refreshBackup: unavailable,
    openDocument: unavailable,
    saveDocument: unavailable,
    createDocument: unavailable,
    createFolder: unavailable,
    reconcile: unavailable,
    propagate: unavailable,
    listConflicts: unavailable,
    getConflictDetail: unavailable,
    resolveConflict: unavailable,
    listRecovery: unavailable,
    discardRecovery: unavailable,
    recoverSync: async () => {},
    startWatcher: async () => {},
    stopWatcher: async () => {},
    onWatcherHint: async () => () => {},
  }
}
