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
  | "reference_added"
  | "reference_removed"
  | "account_created"
  | "account_updated"
  | "account_status_changed"
  | "allowance_created"
  | "allowance_updated"
  | "allowance_status_changed"

export const RESOURCE_HISTORY_EVENT_LABELS: Record<ResourceHistoryEventType, string> = {
  resource_created: "Created",
  resource_updated: "Details updated",
  resource_claimed: "Claimed",
  reference_added: "Reference added",
  reference_removed: "Reference removed",
  account_created: "Account added",
  account_updated: "Account updated",
  account_status_changed: "Account status changed",
  allowance_created: "Allowance added",
  allowance_updated: "Allowance updated",
  allowance_status_changed: "Allowance status changed",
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
  sharedAllowances: AllowanceSummary[]
  accountAllowances: AllowanceSummary[]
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

export const RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION =
  "Resource records are only available in the Merlin desktop application. No browser storage is used."
