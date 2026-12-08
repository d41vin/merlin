import type { LaunchActionSummary } from "../launch-actions/model"

export const RESOURCE_CATEGORIES = ["ai_coding", "llm_api", "other_developer"] as const

export type ResourceCategory = (typeof RESOURCE_CATEGORIES)[number]

export const RESOURCE_CATEGORY_LABELS: Record<ResourceCategory, string> = {
  ai_coding: "AI Coding",
  llm_api: "LLM & API Access",
  other_developer: "Other Developer Resources",
}

export const OWNERSHIP_STATUSES = ["potential", "owned", "archived"] as const

export type OwnershipStatus = (typeof OWNERSHIP_STATUSES)[number]

export const OWNERSHIP_STATUS_LABELS: Record<OwnershipStatus, string> = {
  potential: "Potential",
  owned: "Owned",
  archived: "Archived",
}

export const READINESS_STATES = ["available", "unavailable", "unknown"] as const

export type ReadinessState = (typeof READINESS_STATES)[number]

export const READINESS_LABELS: Record<ReadinessState, string> = {
  available: "Available",
  unavailable: "Unavailable",
  unknown: "Unknown",
}

export type ResourceHistoryEventType =
  | "resource_created"
  | "resource_updated"
  | "resource_claimed"
  | "resource_archived"
  | "resource_restored"
  | "resource_allocated"
  | "resource_unallocated"
  | "reference_added"
  | "reference_removed"
  | "account_created"
  | "account_updated"
  | "account_status_changed"
  | "account_archived"
  | "account_restored"
  | "allowance_created"
  | "allowance_updated"
  | "allowance_status_changed"
  | "allowance_trashed"
  | "allowance_restored"
  | "usage_recorded"
  | "allowance_verified"
  | "credential_created"
  | "credential_updated"
  | "credential_archived"
  | "model_created"
  | "model_updated"
  | "model_active_changed"
  | "model_association_added"
  | "model_association_updated"
  | "model_association_removed"

export const RESOURCE_HISTORY_EVENT_LABELS: Record<ResourceHistoryEventType, string> = {
  resource_created: "Created",
  resource_updated: "Details updated",
  resource_claimed: "Claimed",
  resource_archived: "Archived",
  resource_restored: "Restored",
  resource_allocated: "Project allocation added",
  resource_unallocated: "Project allocation removed",
  reference_added: "Reference added",
  reference_removed: "Reference removed",
  account_created: "Account added",
  account_updated: "Account updated",
  account_status_changed: "Account status changed",
  account_archived: "Account archived",
  account_restored: "Account restored",
  allowance_created: "Allowance added",
  allowance_updated: "Allowance updated",
  allowance_status_changed: "Allowance status changed",
  allowance_trashed: "Allowance moved to Trash",
  allowance_restored: "Allowance restored",
  usage_recorded: "Manual usage recorded",
  allowance_verified: "Allowance verified",
  credential_created: "API key added",
  credential_updated: "API key label updated",
  credential_archived: "API key archived",
  model_created: "Model added",
  model_updated: "Model updated",
  model_active_changed: "Model active state changed",
  model_association_added: "Project association added",
  model_association_updated: "Project association updated",
  model_association_removed: "Project association removed",
}

export const ACCOUNT_STATUSES = ["active", "idle", "unassigned", "archived"] as const

export type AccountStatus = (typeof ACCOUNT_STATUSES)[number]

export const ACCOUNT_STATUS_LABELS: Record<AccountStatus, string> = {
  active: "Active",
  idle: "Idle",
  unassigned: "Unassigned",
  archived: "Archived",
}

export const ALLOWANCE_SCOPES = ["resource_shared", "account_specific"] as const

export type AllowanceScope = (typeof ALLOWANCE_SCOPES)[number]

export const ALLOWANCE_SCOPE_LABELS: Record<AllowanceScope, string> = {
  resource_shared: "Resource-shared",
  account_specific: "Account-specific",
}

export const ALLOWANCE_STATUSES = ["verified", "expected", "stale", "unknown", "expired"] as const

export type AllowanceStatus = (typeof ALLOWANCE_STATUSES)[number]

export const ALLOWANCE_STATUS_LABELS: Record<AllowanceStatus, string> = {
  verified: "Verified",
  expected: "Expected",
  stale: "Stale",
  unknown: "Unknown",
  expired: "Expired",
}

export const WRITABLE_ALLOWANCE_BASE_STATUSES = ["expected", "stale", "unknown"] as const

export type AllowanceBaseStatus = (typeof WRITABLE_ALLOWANCE_BASE_STATUSES)[number]

export const ALLOWANCE_STATUS_FILTERS = [
  "expiring",
  "expired",
  "expected",
  "stale",
  "unknown",
] as const

export type AllowanceStatusFilter = (typeof ALLOWANCE_STATUS_FILTERS)[number]

export const ALLOWANCE_STATUS_FILTER_LABELS: Record<AllowanceStatusFilter, string> = {
  expiring: "Expiring within 7 days",
  expired: "Expired",
  expected: "Expected",
  stale: "Stale",
  unknown: "Unknown",
}

export const RESET_TYPES = [
  "none",
  "daily",
  "weekly",
  "monthly",
  "fixed_date",
  "rolling_window",
  "custom_date",
] as const

export type ResetType = (typeof RESET_TYPES)[number]

export const RESET_TYPE_LABELS: Record<ResetType, string> = {
  none: "No reset",
  daily: "Daily",
  weekly: "Weekly",
  monthly: "Monthly",
  fixed_date: "Fixed date",
  rolling_window: "Rolling window",
  custom_date: "Custom date",
}

export const AGGREGATION_BASES = ["provider_confirmed", "manually_declared"] as const

export type AggregationBasis = (typeof AGGREGATION_BASES)[number]

export const AGGREGATION_BASIS_LABELS: Record<AggregationBasis, string> = {
  provider_confirmed: "Provider confirmed",
  manually_declared: "Manually declared",
}

export const USAGE_SOURCES = ["manual", "imported"] as const

export type UsageSource = (typeof USAGE_SOURCES)[number]

export const USAGE_SOURCE_LABELS: Record<UsageSource, string> = {
  manual: "Manual",
  imported: "Imported",
}

export const BALANCE_SOURCES = [
  "verified",
  "manual",
  "declared",
  "stale",
  "unknown",
  "expired",
] as const

export type BalanceSource = (typeof BALANCE_SOURCES)[number]

export const BALANCE_SOURCE_LABELS: Record<BalanceSource, string> = {
  verified: "Verified balance",
  manual: "Manual balance",
  declared: "Expected (declared)",
  stale: "Stale balance",
  unknown: "Unknown balance",
  expired: "Expired balance",
}

export const AGGREGATE_EXCLUSION_LABELS = {
  different_resource: "Different resource",
  different_unit: "Different unit",
  different_scope: "Different scope",
  different_account: "Different account",
  different_basis: "Different aggregation basis",
  unknown: "Unknown balance",
  stale: "Stale balance",
  expired: "Expired balance",
  missing_amount: "No remaining amount",
  amount_overflow: "Amount cannot be represented",
} as const

export type AggregateExclusionReason = keyof typeof AGGREGATE_EXCLUSION_LABELS

export interface UsageRecordSummary {
  id: string
  resourceId: string
  allowanceId: string
  amount: string
  unit: string
  statedRemainingAmount: string | null
  recordedAt: string
  source: UsageSource
  notes: string
  createdAt: string
}

export interface AllowanceAggregateMember {
  allowanceId: string
  name: string
  remainingAmount: string | null
  status: AllowanceStatus
}

export interface AllowanceAggregateExclusion {
  allowanceId: string
  name: string
  reason: AggregateExclusionReason
}

export interface AllowanceAggregate {
  group: string
  unit: string
  scope: AllowanceScope
  accountId: string | null
  accountLabel: string | null
  basis: AggregationBasis
  complete: boolean
  totalRemaining: string | null
  included: AllowanceAggregateMember[]
  excluded: AllowanceAggregateExclusion[]
}

export interface ResourceAccountSummary {
  id: string
  resourceId: string
  label: string
  email: string | null
  notes: string
  status: AccountStatus
  createdAt: string
  updatedAt: string
}

export interface ApiKeySummary {
  id: string
  resourceId: string
  accountId: string
  label: string
  maskedIdentifier: string | null
  lastUsedAt: string | null
  archivedAt: string | null
  createdAt: string
  updatedAt: string
}

export interface ApiKeyCreateInput {
  label: string
  maskedIdentifier: string | null
  secret: string
}

export interface ApiKeyReveal {
  key: ApiKeySummary
  secret: string
}

export const MODEL_RELATIONSHIPS = ["uses", "prefers"] as const

export type ModelRelationship = (typeof MODEL_RELATIONSHIPS)[number]

export const MODEL_RELATIONSHIP_LABELS: Record<ModelRelationship, string> = {
  uses: "Uses",
  prefers: "Prefers",
}

export interface ModelProjectAssociationSummary {
  id: string
  modelId: string
  projectId: string
  projectName: string
  relationship: ModelRelationship
  notes: string
  createdAt: string
  updatedAt: string
}

export interface ResourceModelSummary {
  id: string
  resourceId: string
  name: string
  description: string
  pricingNote: string
  active: boolean
  associations: ModelProjectAssociationSummary[]
  createdAt: string
  updatedAt: string
}

export interface ModelProjectChoice {
  id: string
  name: string
}

export interface ResourceModelCreateInput {
  name: string
  description: string
  pricingNote: string
  active: boolean
}

export interface ResourceModelUpdateInput {
  name: string
  description: string
  pricingNote: string
}

export interface ModelAssociationCreateInput {
  projectId: string
  relationship: ModelRelationship
  notes: string
}

export interface ModelAssociationUpdateInput {
  relationship: ModelRelationship
  notes: string
}

export type ModelAssociationOutcome = "created" | "existing"

export interface ModelAssociationResult {
  outcome: ModelAssociationOutcome
  association: ModelProjectAssociationSummary
}

export interface AllocatedResourceSummary {
  id: string
  name: string
  category: ResourceCategory
  ownership: OwnershipStatus
}

export interface ProjectResourceAllocationSummary {
  id: string
  projectId: string
  allocatedAt: string
  notes: string
  resource: AllocatedResourceSummary
  accounts: ResourceAccountSummary[]
}

export interface ResourceProjectAllocationSummary {
  id: string
  resourceId: string
  projectId: string
  projectName: string
  allocatedAt: string
  notes: string
}

export const TRASH_ENTRY_KINDS = ["resource", "account", "allowance"] as const

export type TrashEntryKind = (typeof TRASH_ENTRY_KINDS)[number]

export const TRASH_ENTRY_KIND_LABELS: Record<TrashEntryKind, string> = {
  resource: "Resource",
  account: "Account",
  allowance: "Allowance",
}

export interface ResourceTrashEntry {
  kind: TrashEntryKind
  id: string
  resourceId: string
  resourceName: string
  label: string
  trashedAt: string
  purgeAfter: string
  purgeEligible: boolean
  blockedReason: string | null
}

export interface PurgeCounts {
  credentials: number
  accounts: number
  allowances: number
  usageRecords: number
  models: number
  allocations: number
  references: number
  historyEvents: number
  attachments: number
  attachmentRevisions: number
  attachmentTrash: number
  attachmentPendingExports: number
  attachmentExternalExports: number
  launchActions: number
}

export interface PurgeResult {
  kind: TrashEntryKind
  id: string
  resourceId: string
  label: string
  counts: PurgeCounts
  externalLocations: string[]
}

export interface AllowanceSummary {
  id: string
  resourceId: string
  accountId: string | null
  overridesAllowanceId: string | null
  overridesAllowanceName: string | null
  name: string
  scope: AllowanceScope
  initialAmount: string | null
  consumedAmount: string | null
  remainingAmount: string | null
  unit: string
  resetType: ResetType
  resetAt: string | null
  expiresAt: string | null
  status: AllowanceStatus
  baseStatus: AllowanceStatus
  lastVerifiedAt: string | null
  verificationSource: "user" | null
  balanceSource: BalanceSource
  aggregationGroup: string | null
  aggregationBasis: AggregationBasis | null
  expiring: boolean
  notes: string
  createdAt: string
  updatedAt: string
}

export interface ResourceAllowanceListSummary {
  sharedCount: number
  accountSpecificCount: number
  statuses: AllowanceStatus[]
  expiring: boolean
}

export interface ResourceSummary {
  id: string
  name: string
  description: string
  category: ResourceCategory
  ownership: OwnershipStatus
  readiness: ReadinessState
  allowanceSummary: ResourceAllowanceListSummary | null
  productInfo: string
  sourceUrl: string | null
  claimedAt: string | null
  archivedAt: string | null
  archiveReason: string | null
  statusBeforeArchive: OwnershipStatus | null
  createdAt: string
  updatedAt: string
}

export interface ResourceReferenceSummary {
  id: string
  label: string
  url: string
  createdAt: string
}

export interface ResourceHistorySummary {
  id: string
  eventType: ResourceHistoryEventType
  summary: string
  occurredAt: string
}

export interface ResourceDetail {
  resource: ResourceSummary
  references: ResourceReferenceSummary[]
  accounts: ResourceAccountSummary[]
  apiKeys: ApiKeySummary[]
  sharedAllowances: AllowanceSummary[]
  accountAllowances: AllowanceSummary[]
  usageRecords: UsageRecordSummary[]
  allowanceAggregates: AllowanceAggregate[]
  models: ResourceModelSummary[]
  projects: ModelProjectChoice[]
  launchActions: LaunchActionSummary[]
  history: ResourceHistorySummary[]
}

export type ResourceCreateOutcome = "created" | "existing"

export interface ResourceCreateResult {
  outcome: ResourceCreateOutcome
  resource: ResourceSummary
}

export interface ResourceCreateInput {
  name: string
  description: string
  category: ResourceCategory
  ownership: Exclude<OwnershipStatus, "archived">
  productInfo: string
  sourceUrl: string | null
}

export interface ResourceUpdateInput {
  name: string
  description: string
  category: ResourceCategory
  productInfo: string
  sourceUrl: string | null
}

export interface ResourceListFilters {
  search?: string
  category?: ResourceCategory
  ownership?: OwnershipStatus
  readiness?: ReadinessState
  allowanceStatus?: AllowanceStatusFilter
}

export interface ResourceListQuery {
  search: string
  category: ResourceCategory | "all"
  ownership: OwnershipStatus | "all"
  readiness: ReadinessState | "all"
  allowanceStatus: AllowanceStatusFilter | "all"
}

export const EMPTY_RESOURCE_LIST_QUERY: ResourceListQuery = {
  search: "",
  category: "all",
  ownership: "all",
  readiness: "all",
  allowanceStatus: "all",
}

export interface ResourceAccountCreateInput {
  label: string
  email: string | null
  notes: string
  status: AccountStatus
}

export interface ResourceAccountUpdateInput {
  label: string
  email: string | null
  notes: string
}

export interface AllowanceCreateInput {
  name: string
  scope: AllowanceScope
  accountId: string | null
  overridesAllowanceId: string | null
  initialAmount: string | null
  consumedAmount: string | null
  remainingAmount: string | null
  unit: string
  resetType: ResetType
  resetAt: string | null
  expiresAt: string | null
  status: AllowanceBaseStatus
  aggregationGroup: string | null
  aggregationBasis: AggregationBasis | null
  notes: string
}

export type AllowanceUpdateInput = Omit<AllowanceCreateInput, "status">

export interface UsageRecordCreateInput {
  amount: string
  recordedAt: string | null
  statedRemainingAmount: string | null
  notes: string
}

export interface AllowanceVerifyInput {
  verifiedAt: string | null
  initialAmount: string | null
  consumedAmount: string | null
  remainingAmount: string | null
}

export type ResourceAttachmentOwnerType = "resource" | "account"

export type ResourceAttachmentState = "available" | "missing" | "removed"

export const RESOURCE_ATTACHMENT_STATE_LABELS: Record<ResourceAttachmentState, string> = {
  available: "Available",
  missing: "Payload missing",
  removed: "Removed",
}

export type ResourceAttachmentPreviewKind = "image" | "markdown" | "text" | "unsupported"

export type ResourceAttachmentQuarantineState = "none" | "quarantined"

export interface ResourceAttachmentReferenceSummary {
  ownerType: ResourceAttachmentOwnerType
  ownerId: string
  label: string
  isOrigin: boolean
  removable: boolean
}

export interface ResourceAttachmentSummary {
  id: string
  displayName: string
  contentHash: string
  sizeBytes: number
  mediaType: string
  state: ResourceAttachmentState
  encrypted: boolean
  previewKind: ResourceAttachmentPreviewKind
  previewable: boolean
  quarantineState: ResourceAttachmentQuarantineState
  quarantinedAt: string | null
  purgedAt: string | null
  createdAt: string
  originLabel: string
  ownedHere: boolean
  referenceCount: number
  references: ResourceAttachmentReferenceSummary[]
}

export interface ResourceAttachmentShareCandidate {
  id: string
  displayName: string
  sizeBytes: number
  mediaType: string
  previewKind: ResourceAttachmentPreviewKind
  originLabel: string
}

export interface SecretFinding {
  category: "api_key" | "private_key" | "password" | "recovery_code"
  count: number
}

export type ResourceAttachmentImportOutcome =
  | {
      status: "imported"
      attachment: ResourceAttachmentSummary
      deduplicated: boolean
    }
  | {
      status: "refused"
      findings: SecretFinding[]
      reasons: string[]
    }

export type ResourceAttachmentReplaceOutcome =
  | {
      status: "replaced"
      attachment: ResourceAttachmentSummary
      revisionCreated: boolean
    }
  | {
      status: "refused"
      findings: SecretFinding[]
      reasons: string[]
    }

export interface ResourceAttachmentRevisionSummary {
  id: string
  contentHash: string
  sizeBytes: number
  mediaType: string
  createdAt: string
}

export interface ResourceAttachmentRevisionRestoreResult {
  attachment: ResourceAttachmentSummary
  restoredRevisionId: string
  revisionCreated: boolean
}

export interface ResourceAttachmentTrashResult {
  attachmentId: string
  trashId: string
  trashedAt: string
  purgeAfter: string
  revisionsRetained: number
}

export interface ResourceAttachmentTrashEntry {
  id: string
  attachmentId: string
  displayName: string
  sizeBytes: number
  mediaType: string
  ownerLabel: string
  trashedAt: string
  purgeAfter: string
  purgeEligible: boolean
  restoreEligible: boolean
  revisionCount: number
}

export interface ResourceAttachmentTrashRestoreResult {
  attachment: ResourceAttachmentSummary
  trashId: string
}

export interface ResourceAttachmentQuarantineResult {
  attachment: ResourceAttachmentSummary
  findings: SecretFinding[]
  reasons: string[]
}

export interface ResourceAttachmentReferenceResult {
  attachmentId: string
  changed: boolean
  referenceCount: number
}

export interface ResourceAttachmentExportResult {
  attachmentId: string
  exportPath: string
  contentHash: string
  sizeBytes: number
}

export interface ResourceAttachmentPurgeResult {
  attachmentId: string
  displayName: string
  affectedAttachments: number
  payloadRemoved: boolean
  derivativesRemoved: number
  revisionsRemoved: number
  trashEntriesRemoved: number
  pendingExportsRemoved: number
  externalLocations: string[]
  secureDeletionLimited: boolean
}

export function formatAttachmentSize(sizeBytes: number): string {
  if (sizeBytes < 1024) return `${sizeBytes} B`
  if (sizeBytes < 1024 * 1024) return `${(sizeBytes / 1024).toFixed(1)} KB`
  return `${(sizeBytes / (1024 * 1024)).toFixed(1)} MB`
}

export const RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION =
  "Resource records are only available in the Merlin desktop application. No browser storage is used."
