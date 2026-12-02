import {
  RESOURCE_CATEGORIES,
  type AllowanceStatusFilter,
  type ResourceCategory,
  type ResourceListQuery,
  type ResourceSummary,
} from "@/resources/model"

export type ResourceCategoryCounts = Record<"all" | ResourceCategory, number>

function normalizedSearch(value: string): string {
  return value.trim().toLowerCase()
}

function matchesAllowanceStatus(resource: ResourceSummary, filter: AllowanceStatusFilter): boolean {
  const summary = resource.allowanceSummary
  if (!summary) return false
  if (filter === "expiring") return summary.expiring
  return summary.statuses.includes(filter)
}

export function matchesResourceFilters(
  resource: ResourceSummary,
  query: ResourceListQuery,
): boolean {
  if (query.category !== "all" && resource.category !== query.category) return false
  if (query.ownership !== "all" && resource.ownership !== query.ownership) return false
  if (query.readiness !== "all" && resource.readiness !== query.readiness) return false
  if (query.allowanceStatus !== "all" && !matchesAllowanceStatus(resource, query.allowanceStatus)) {
    return false
  }
  const search = normalizedSearch(query.search)
  if (!search) return true
  return [resource.name, resource.description, resource.productInfo].some((value) =>
    value.toLowerCase().includes(search),
  )
}

export function filterResources(
  resources: ResourceSummary[],
  query: ResourceListQuery,
): ResourceSummary[] {
  return resources.filter((resource) => matchesResourceFilters(resource, query))
}

export function resourceCategoryCounts(
  resources: ResourceSummary[],
  query: ResourceListQuery,
): ResourceCategoryCounts {
  const base = resources.filter((resource) =>
    matchesResourceFilters(resource, { ...query, category: "all" }),
  )
  const counts: ResourceCategoryCounts = {
    all: base.length,
    ai_coding: 0,
    llm_api: 0,
    other_developer: 0,
  }
  for (const category of RESOURCE_CATEGORIES) {
    counts[category] = base.filter((resource) => resource.category === category).length
  }
  return counts
}
