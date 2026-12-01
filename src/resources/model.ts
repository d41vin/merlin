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

export const RESOURCE_HISTORY_EVENT_LABELS: Record<ResourceHistoryEventType, string> = {
  resource_created: "Created",
  resource_updated: "Details updated",
  resource_claimed: "Claimed",
  reference_added: "Reference added",
  reference_removed: "Reference removed",
}

export interface ResourceSummary {
  id: string
  name: string
  description: string
  category: ResourceCategory
  ownership: OwnershipStatus
  readiness: ReadinessState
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
}

export interface ResourceListQuery {
  search: string
  category: ResourceCategory | "all"
  ownership: OwnershipStatus | "all"
  readiness: ReadinessState | "all"
}

export const EMPTY_RESOURCE_LIST_QUERY: ResourceListQuery = {
  search: "",
  category: "all",
  ownership: "all",
  readiness: "all",
}

export const RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION =
  "Resource records are only available in the Merlin desktop application. No browser storage is used."
