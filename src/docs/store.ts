import { invoke } from "@tauri-apps/api/core"

import type { DocsBackupReport, DocsBackupSummary, DocsDocument, DocsManifest } from "@/docs/model"

export interface DocsStore {
  readonly kind: "native" | "browser-unavailable"
  getManifest(projectId: string): Promise<DocsManifest>
  scanManifest(projectId: string): Promise<DocsManifest>
  readDocument(projectId: string, relativePath: string): Promise<DocsDocument>
  getBackupStatus(projectId: string): Promise<DocsBackupSummary>
  enrollBackup(projectId: string): Promise<DocsBackupReport>
  deferBackup(projectId: string): Promise<DocsBackupSummary>
  refreshBackup(projectId: string): Promise<DocsBackupReport>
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
  }
}
