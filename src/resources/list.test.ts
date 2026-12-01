import { describe, expect, it } from "vitest"

import { filterResources, matchesResourceFilters, resourceCategoryCounts } from "@/resources/list"
import {
  EMPTY_RESOURCE_LIST_QUERY,
  type OwnershipStatus,
  type ReadinessState,
  type ResourceCategory,
  type ResourceSummary,
} from "@/resources/model"

function resource(
  name: string,
  category: ResourceCategory,
  ownership: OwnershipStatus,
  description = "",
  productInfo = "",
): ResourceSummary {
  return {
    id: `id-${name}`,
    name,
    description,
    category,
    ownership,
    readiness:
      ownership === "owned" ? ("unknown" as ReadinessState) : ("unavailable" as ReadinessState),
    productInfo,
    sourceUrl: null,
    claimedAt: null,
    archivedAt: null,
    archiveReason: null,
    statusBeforeArchive: null,
    createdAt: "2026-12-02T00:00:00Z",
    updatedAt: "2026-12-02T00:00:00Z",
  }
}

const RESOURCES = [
  resource("GitHub Copilot", "ai_coding", "owned", "Inline coding assistant"),
  resource("OpenAI API", "llm_api", "potential", "Credit-based API access", "Provider docs"),
  resource("Local tooling", "other_developer", "owned", "Developer utility"),
]

describe("resource list predicates", () => {
  it("matches search case-insensitively across name, description, and product information", () => {
    const byName = filterResources(RESOURCES, {
      ...EMPTY_RESOURCE_LIST_QUERY,
      search: "  COPILOT ",
    })
    expect(byName.map((item) => item.name)).toEqual(["GitHub Copilot"])

    const byDescription = filterResources(RESOURCES, {
      ...EMPTY_RESOURCE_LIST_QUERY,
      search: "credit-based",
    })
    expect(byDescription.map((item) => item.name)).toEqual(["OpenAI API"])

    const byProductInfo = filterResources(RESOURCES, {
      ...EMPTY_RESOURCE_LIST_QUERY,
      search: "provider docs",
    })
    expect(byProductInfo.map((item) => item.name)).toEqual(["OpenAI API"])
  })

  it("applies fixed category, ownership, and derived readiness filters independently", () => {
    expect(
      matchesResourceFilters(RESOURCES[0]!, {
        ...EMPTY_RESOURCE_LIST_QUERY,
        category: "ai_coding",
      }),
    ).toBe(true)
    expect(
      matchesResourceFilters(RESOURCES[0]!, {
        ...EMPTY_RESOURCE_LIST_QUERY,
        category: "llm_api",
      }),
    ).toBe(false)
    expect(
      matchesResourceFilters(RESOURCES[0]!, {
        ...EMPTY_RESOURCE_LIST_QUERY,
        ownership: "potential",
      }),
    ).toBe(false)
    expect(
      matchesResourceFilters(RESOURCES[1]!, {
        ...EMPTY_RESOURCE_LIST_QUERY,
        readiness: "unavailable",
      }),
    ).toBe(true)
    expect(
      matchesResourceFilters(RESOURCES[0]!, {
        ...EMPTY_RESOURCE_LIST_QUERY,
        readiness: "unknown",
      }),
    ).toBe(true)
    expect(
      matchesResourceFilters(RESOURCES[0]!, {
        ...EMPTY_RESOURCE_LIST_QUERY,
        readiness: "available",
      }),
    ).toBe(false)
  })

  it("combines filters and reports category counts from the other active filters", () => {
    expect(
      filterResources(RESOURCES, {
        search: "coding",
        category: "ai_coding",
        ownership: "owned",
        readiness: "unknown",
      }).map((item) => item.name),
    ).toEqual(["GitHub Copilot"])

    const counts = resourceCategoryCounts(RESOURCES, {
      ...EMPTY_RESOURCE_LIST_QUERY,
      ownership: "owned",
    })
    expect(counts).toEqual({
      all: 2,
      ai_coding: 1,
      llm_api: 0,
      other_developer: 1,
    })

    const empty = resourceCategoryCounts(RESOURCES, {
      ...EMPTY_RESOURCE_LIST_QUERY,
      search: "nothing matches",
    })
    expect(empty).toEqual({
      all: 0,
      ai_coding: 0,
      llm_api: 0,
      other_developer: 0,
    })
  })
})
