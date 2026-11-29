import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

import type {
  AttachmentExportResult,
  AttachmentImportOutcome,
  AttachmentPurgeResult,
  AttachmentQuarantineResult,
  AttachmentReferenceResult,
  AttachmentRemovalResult,
  AttachmentSummary,
  DocsActiveSide,
  DocsBackupReport,
  DocsBackupSummary,
  DocsConflictAction,
  DocsConflictDetail,
  DocsConflictResolution,
  DocsConflictSummary,
  DocsDeleteResult,
  DocsDocument,
  DocsEditorDocument,
  DocsFolderResult,
  DocsManifest,
  DocsPropagationReport,
  DocsPurgeResult,
  DocsReconciliationResult,
  DocsRecoveryOperation,
  DocsRestoreResult,
  DocsSaveResult,
  DocsTrashEntry,
  DocsTrashExportResult,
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
  acknowledgeContext(projectId: string): Promise<DocsReconciliationResult>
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
  listTrash(projectId: string): Promise<DocsTrashEntry[]>
  deleteDocument(
    projectId: string,
    relativePath: string,
    expectedHash: string | null,
  ): Promise<DocsDeleteResult>
  restoreTrash(projectId: string, trashId: string): Promise<DocsRestoreResult>
  exportTrash(projectId: string, trashId: string): Promise<DocsTrashExportResult>
  purgeTrash(projectId: string, trashId: string): Promise<DocsPurgeResult>
  listAttachments(projectId: string): Promise<AttachmentSummary[]>
  importAttachment(
    projectId: string,
    sourcePath: string,
    displayName: string | null,
    redactionConfirmed: boolean,
  ): Promise<AttachmentImportOutcome>
  registerSharedAttachment(
    projectId: string,
    relativePath: string,
  ): Promise<AttachmentSummary>
  addAttachmentReference(
    projectId: string,
    attachmentId: string,
    documentPath: string,
  ): Promise<AttachmentReferenceResult>
  removeAttachmentReference(
    projectId: string,
    attachmentId: string,
    documentPath: string,
  ): Promise<AttachmentReferenceResult>
  removeAttachment(
    projectId: string,
    attachmentId: string,
  ): Promise<AttachmentRemovalResult>
  quarantineAttachment(
    projectId: string,
    attachmentId: string,
  ): Promise<AttachmentQuarantineResult>
  purgeAttachment(
    projectId: string,
    attachmentId: string,
  ): Promise<AttachmentPurgeResult>
  exportAttachment(
    projectId: string,
    attachmentId: string,
    destinationDirectory: string,
  ): Promise<AttachmentExportResult>
  readAttachment(projectId: string, attachmentId: string): Promise<ArrayBuffer>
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
      acknowledgeContext: (projectId) =>
        invoke<DocsReconciliationResult>("docs_context_acknowledge", { projectId }),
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
      listTrash: (projectId) => invoke<DocsTrashEntry[]>("docs_trash_list", { projectId }),
      deleteDocument: (projectId, relativePath, expectedHash) =>
        invoke<DocsDeleteResult>("docs_file_delete", {
          projectId,
          relativePath,
          expectedHash,
        }),
      restoreTrash: (projectId, trashId) =>
        invoke<DocsRestoreResult>("docs_trash_restore", { projectId, trashId }),
      exportTrash: (projectId, trashId) =>
        invoke<DocsTrashExportResult>("docs_trash_export", { projectId, trashId }),
      purgeTrash: (projectId, trashId) =>
        invoke<DocsPurgeResult>("docs_trash_purge", { projectId, trashId }),
      listAttachments: (projectId) =>
        invoke<AttachmentSummary[]>("docs_attachments_list", { projectId }),
      importAttachment: (projectId, sourcePath, displayName, redactionConfirmed) =>
        invoke<AttachmentImportOutcome>("docs_attachment_import", {
          projectId,
          sourcePath,
          displayName,
          redactionConfirmed,
        }),
      registerSharedAttachment: (projectId, relativePath) =>
        invoke<AttachmentSummary>("docs_attachment_shared_register", {
          projectId,
          relativePath,
        }),
      addAttachmentReference: (projectId, attachmentId, documentPath) =>
        invoke<AttachmentReferenceResult>("docs_attachment_reference_add", {
          projectId,
          attachmentId,
          documentPath,
        }),
      removeAttachmentReference: (projectId, attachmentId, documentPath) =>
        invoke<AttachmentReferenceResult>("docs_attachment_reference_remove", {
          projectId,
          attachmentId,
          documentPath,
        }),
      removeAttachment: (projectId, attachmentId) =>
        invoke<AttachmentRemovalResult>("docs_attachment_remove", {
          projectId,
          attachmentId,
        }),
      quarantineAttachment: (projectId, attachmentId) =>
        invoke<AttachmentQuarantineResult>("docs_attachment_quarantine", {
          projectId,
          attachmentId,
        }),
      purgeAttachment: (projectId, attachmentId) =>
        invoke<AttachmentPurgeResult>("docs_attachment_purge", {
          projectId,
          attachmentId,
        }),
      exportAttachment: (projectId, attachmentId, destinationDirectory) =>
        invoke<AttachmentExportResult>("docs_attachment_export", {
          projectId,
          attachmentId,
          destinationDirectory,
        }),
      readAttachment: (projectId, attachmentId) =>
        invoke<ArrayBuffer>("docs_attachment_read", { projectId, attachmentId }),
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
    acknowledgeContext: unavailable,
    propagate: unavailable,
    listConflicts: unavailable,
    getConflictDetail: unavailable,
    resolveConflict: unavailable,
    listRecovery: unavailable,
    discardRecovery: unavailable,
    listTrash: unavailable,
    deleteDocument: unavailable,
    restoreTrash: unavailable,
    exportTrash: unavailable,
    purgeTrash: unavailable,
    listAttachments: unavailable,
    importAttachment: unavailable,
    registerSharedAttachment: unavailable,
    addAttachmentReference: unavailable,
    removeAttachmentReference: unavailable,
    removeAttachment: unavailable,
    quarantineAttachment: unavailable,
    purgeAttachment: unavailable,
    exportAttachment: unavailable,
    readAttachment: unavailable,
    recoverSync: async () => {},
    startWatcher: async () => {},
    stopWatcher: async () => {},
    onWatcherHint: async () => () => {},
  }
}
