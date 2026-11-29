import type { MarkdownFeature } from "@/markdown/fixtures"
import type { DocsRootKind } from "@/projects/model"

export type DocsFileKind = "markdown" | "mdx" | "file"

export type DocsEncoding = "utf-8" | "utf-8-bom" | "unsupported" | "unreadable"

export type DocsFileStatus =
  | "present"
  | "missing"
  | "too_large"
  | "invalid_encoding"
  | "unsupported_link"
  | "unreadable"

export interface DocsFileSummary {
  relativePath: string
  kind: DocsFileKind
  sizeBytes: number
  modifiedAt: string | null
  fileIdentity: string | null
  contentHash: string | null
  encoding: DocsEncoding
  features: MarkdownFeature[]
  status: DocsFileStatus
  lastSeenAt: string
}

export interface DocsManifest {
  projectId: string
  docsRootKind: DocsRootKind
  docsRootRelativePath: string
  files: DocsFileSummary[]
  folders: string[]
  scannedAt: string | null
}

export interface DocsDocument {
  relativePath: string
  kind: DocsFileKind
  source: string
  sizeBytes: number
  modifiedAt: string | null
  contentHash: string
  encoding: DocsEncoding
  features: MarkdownFeature[]
}

export type DocsBackupState =
  | "not_created"
  | "store_only"
  | "deferred"
  | "current"
  | "stale"
  | "unavailable"
  | "recovery_required"

export interface DocsBackupSummary {
  projectId: string
  state: DocsBackupState
  backupRootPath: string
  backupRootAvailable: boolean
  docsRootConfigured: boolean
  docsRootChanged: boolean
  repositoryConnected: boolean
  repositoryBacked: boolean
  repositoryAvailable: boolean
  fileCount: number
  baselineCount: number
  missingSourceCount: number
  divergentCount: number
  pendingEditCount: number
  enrolledAt: string | null
  lastRefreshedAt: string | null
  lastVerifiedAt: string | null
}

export interface DocsBackupReport {
  summary: DocsBackupSummary
  copied: number
  unchanged: number
  preserved: number
  missing: number
  skipped: number
}

export type DocsActiveSide = "repository" | "backup" | "project_store"

export interface DocsEditorDocument {
  projectId: string
  relativePath: string
  activeSide: DocsActiveSide
  source: string
  contentHash: string
  sizeBytes: number
  encoding: DocsEncoding
  features: MarkdownFeature[]
  baselineHash: string | null
  backupPending: boolean
  blockedSaveCount: number
  lastSavedAt: string | null
}

export interface DocsSaveResult {
  relativePath: string
  activeSide: DocsActiveSide
  contentHash: string
  savedAt: string
  revisionCreated: boolean
  backupPending: boolean
  baselineHash: string | null
}

export interface DocsFolderResult {
  relativePath: string
  activeSide: DocsActiveSide
}

export type DocsContextStatus = "available" | "detached" | "unavailable" | "not_applicable"

export type DocsPendingChangeKind = "added" | "modified" | "missing"

export interface DocsPendingChange {
  relativePath: string
  kind: DocsPendingChangeKind
  referenceHash: string | null
  currentHash: string | null
}

export interface DocsReconciliationStatus {
  projectId: string
  docsRootId: string
  docsRootAvailable: boolean
  currentHead: string | null
  currentBranch: string | null
  lastObservedHead: string | null
  lastObservedBranch: string | null
  contextStatus: DocsContextStatus
  contextChanged: boolean
  contextPaused: boolean
  pendingAdded: number
  pendingModified: number
  pendingMissing: number
  items: DocsPendingChange[]
  lastReconciledAt: string | null
}

export interface DocsReconciliationResult {
  status: DocsReconciliationStatus
  manifest: DocsManifest | null
}

export interface DocsConflictSummary {
  id: string
  relativePath: string
  repositoryHash: string | null
  backupHash: string | null
  baseHash: string | null
  repositoryHead: string | null
  repositoryBranch: string | null
  status: string
  createdAt: string
}

export type DocsConflictAction =
  | "keep_repository"
  | "keep_backup"
  | "save_both"
  | "resolved_content"

export type DocsConflictSide = "repository" | "backup" | "base"

export interface DocsConflictVersion {
  side: DocsConflictSide
  present: boolean
  matchesConflict: boolean
  contentHash: string | null
  sizeBytes: number | null
  encoding: DocsEncoding | null
  source: string | null
  reason: string | null
}

export interface DocsConflictDetail {
  id: string
  relativePath: string
  status: string
  repositoryHash: string | null
  backupHash: string | null
  baseHash: string | null
  repositoryHead: string | null
  repositoryBranch: string | null
  createdAt: string
  currentHead: string | null
  currentBranch: string | null
  currentContextStatus: DocsContextStatus
  docsRootAvailable: boolean
  contextMatches: boolean
  recoveryRequired: boolean
  contextReason: string | null
  repository: DocsConflictVersion
  backup: DocsConflictVersion
  base: DocsConflictVersion
  availableActions: DocsConflictAction[]
}

export interface DocsConflictResolution {
  conflictId: string
  relativePath: string
  action: DocsConflictAction
  resolvedHash: string
  savedPath: string | null
  baselineAdvanced: boolean
  resolvedAt: string
}

export interface DocsRecoveryOperation {
  operationId: string
  relativePath: string | null
  state: string
  operationKind: string
  sourceSide: string
  destinationSide: string
  recoveryDetail: string | null
  explanation: string
  snapshotAvailable: boolean
  stagingAvailable: boolean
  canRetry: boolean
  canDiscard: boolean
  updatedAt: string
}

export interface DocsTrashEntry {
  id: string
  relativePath: string
  contentHash: string
  sizeBytes: number
  sourceSide: DocsActiveSide
  deletedAt: string
  purgeAfter: string
  expired: boolean
  payloadAvailable: boolean
}

export interface DocsDeleteResult {
  relativePath: string
  trash: DocsTrashEntry
  removedRepository: boolean
  removedBackup: boolean
}

export interface DocsRestoreResult {
  relativePath: string
  contentHash: string
  restoredSides: string[]
  baselineAdvanced: boolean
}

export interface DocsTrashExportResult {
  relativePath: string
  exportPath: string
  contentHash: string
}

export interface DocsPurgeResult {
  trashId: string
  relativePath: string
  purged: boolean
}

export interface DocsPropagationReport {
  status: DocsReconciliationStatus
  conflicts: DocsConflictSummary[]
  propagatedToBackup: number
  propagatedToRepository: number
  synchronized: number
  conflictsCreated: number
  skippedAmbiguous: number
  failed: number
  paused: boolean
  pausedReason: string | null
}

export type AttachmentClassification = "shared" | "private"

export type AttachmentState = "available" | "missing" | "removed"

export type AttachmentPreviewKind = "image" | "markdown" | "text" | "unsupported"

export type AttachmentQuarantineState = "none" | "quarantined"

export type AttachmentSecretCategory =
  | "api_key"
  | "private_key"
  | "password"
  | "recovery_code"

export interface AttachmentSecretFinding {
  category: AttachmentSecretCategory
  count: number
}

export interface AttachmentSummary {
  id: string
  classification: AttachmentClassification
  displayName: string
  contentHash: string
  sizeBytes: number
  mediaType: string
  state: AttachmentState
  encrypted: boolean
  previewKind: AttachmentPreviewKind
  previewable: boolean
  referenceCount: number
  documentReferences: string[]
  referenceMarkdown: string
  quarantineState: AttachmentQuarantineState
  quarantinedAt: string | null
  purgedAt: string | null
  createdAt: string
}

export type AttachmentImportOutcome =
  | {
      status: "imported"
      attachment: AttachmentSummary
      deduplicated: boolean
    }
  | {
      status: "refused"
      findings: AttachmentSecretFinding[]
      reasons: string[]
    }

export interface AttachmentQuarantineResult {
  attachment: AttachmentSummary
  findings: AttachmentSecretFinding[]
  reasons: string[]
}

export interface AttachmentPurgeResult {
  attachmentId: string
  displayName: string
  affectedAttachments: number
  derivativesRemoved: number
  payloadRemoved: boolean
  externalLocations: string[]
  secureDeletionLimited: boolean
}

export interface AttachmentReferenceResult {
  attachmentId: string
  documentPath: string
  referenceMarkdown: string
  referenceCount: number
  created: boolean
}

export interface AttachmentExportResult {
  attachmentId: string
  exportPath: string
  contentHash: string
  sizeBytes: number
}

export interface AttachmentRemovalResult {
  attachmentId: string
  displayName: string
  payloadRemoved: boolean
  payloadRemoval: "deleted" | "retained" | "missing" | "not_applicable"
  sharedFilePreserved: boolean
}

export type DocsWatchKind = "changed" | "error"

export interface DocsFolderNode {
  kind: "folder"
  path: string
  name: string
  children: DocsTreeNode[]
}

export interface DocsFileNode {
  kind: "file"
  path: string
  name: string
  file: DocsFileSummary
}

export type DocsTreeNode = DocsFolderNode | DocsFileNode

export function compareDocsNames(left: string, right: string): number {
  const normalizedLeft = left.toLocaleLowerCase("en")
  const normalizedRight = right.toLocaleLowerCase("en")
  if (normalizedLeft !== normalizedRight) return normalizedLeft < normalizedRight ? -1 : 1
  if (left === right) return 0
  return left < right ? -1 : 1
}

export function buildDocsTree(
  files: DocsFileSummary[],
  folderPaths: string[] = [],
): DocsTreeNode[] {
  const root: DocsFolderNode = { kind: "folder", path: "", name: "", children: [] }
  const folders = new Map<string, DocsFolderNode>([["", root]])

  const ensureFolder = (segments: string[]): DocsFolderNode => {
    let parent = root
    let prefix = ""
    for (const segment of segments) {
      prefix = prefix ? `${prefix}/${segment}` : segment
      let folder = folders.get(prefix)
      if (!folder) {
        folder = { kind: "folder", path: prefix, name: segment, children: [] }
        folders.set(prefix, folder)
        parent.children.push(folder)
      }
      parent = folder
    }
    return parent
  }

  for (const folderPath of folderPaths) {
    const segments = folderPath.split("/").filter(Boolean)
    if (segments.length > 0) ensureFolder(segments)
  }
  for (const file of files) {
    const segments = file.relativePath.split("/").filter(Boolean)
    if (segments.length === 0) continue
    const parent = ensureFolder(segments.slice(0, -1))
    parent.children.push({
      kind: "file",
      path: file.relativePath,
      name: segments.at(-1) ?? file.relativePath,
      file,
    })
  }

  const sortChildren = (node: DocsFolderNode) => {
    node.children.sort((left, right) => {
      if (left.kind !== right.kind) return left.kind === "folder" ? -1 : 1
      return compareDocsNames(left.name, right.name)
    })
    for (const child of node.children) {
      if (child.kind === "folder") sortChildren(child)
    }
  }
  sortChildren(root)
  return root.children
}

export function collectFolderPaths(nodes: DocsTreeNode[]): string[] {
  const paths: string[] = []
  const visit = (node: DocsTreeNode) => {
    if (node.kind !== "folder") return
    paths.push(node.path)
    for (const child of node.children) visit(child)
  }
  for (const node of nodes) visit(node)
  return paths
}

export function folderAncestors(relativePath: string): string[] {
  const segments = relativePath.split("/").filter(Boolean)
  const paths: string[] = []
  for (let index = 1; index < segments.length; index += 1) {
    paths.push(segments.slice(0, index).join("/"))
  }
  return paths
}

export function isMarkdownFamily(file: DocsFileSummary): boolean {
  return file.kind === "markdown" || file.kind === "mdx"
}

export function recentDocuments(files: DocsFileSummary[], limit = 5): DocsFileSummary[] {
  return files
    .filter(
      (file) => isMarkdownFamily(file) && file.status === "present" && file.modifiedAt !== null,
    )
    .sort((left, right) => {
      const leftTime = left.modifiedAt ?? ""
      const rightTime = right.modifiedAt ?? ""
      if (leftTime !== rightTime) return leftTime < rightTime ? 1 : -1
      return compareDocsNames(left.relativePath, right.relativePath)
    })
    .slice(0, limit)
}

export function formatFileSize(sizeBytes: number): string {
  if (sizeBytes < 1024) return `${sizeBytes} B`
  if (sizeBytes < 1024 * 1024) return `${(sizeBytes / 1024).toFixed(1)} KB`
  return `${(sizeBytes / (1024 * 1024)).toFixed(1)} MB`
}
