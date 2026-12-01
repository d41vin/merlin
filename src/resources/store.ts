import { invoke } from "@tauri-apps/api/core"

import type {
  ResourceCreateInput,
  ResourceCreateResult,
  ResourceDetail,
  ResourceListFilters,
  ResourceReferenceSummary,
  ResourceSummary,
  ResourceUpdateInput,
} from "@/resources/model"

export interface ResourceStore {
  readonly kind: "native" | "browser-unavailable"
  list(filters?: ResourceListFilters): Promise<ResourceSummary[]>
  get(resourceId: string): Promise<ResourceDetail>
  create(input: ResourceCreateInput): Promise<ResourceCreateResult>
  update(resourceId: string, input: ResourceUpdateInput): Promise<ResourceSummary>
  claim(resourceId: string): Promise<ResourceSummary>
  addReference(resourceId: string, label: string, url: string): Promise<ResourceReferenceSummary>
  removeReference(resourceId: string, referenceId: string): Promise<void>
}

export function createResourceStore(): ResourceStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      list: (filters) => invoke<ResourceSummary[]>("resources_list", { filters: filters ?? null }),
      get: (resourceId) => invoke<ResourceDetail>("resource_get", { resourceId }),
      create: (input) => invoke<ResourceCreateResult>("resource_create", { input }),
      update: (resourceId, input) =>
        invoke<ResourceSummary>("resource_update", { resourceId, input }),
      claim: (resourceId) => invoke<ResourceSummary>("resource_claim", { resourceId }),
      addReference: (resourceId, label, url) =>
        invoke<ResourceReferenceSummary>("resource_reference_add", { resourceId, label, url }),
      removeReference: (resourceId, referenceId) =>
        invoke<void>("resource_reference_remove", { resourceId, referenceId }),
    }
  }

  const unavailable = () =>
    Promise.reject(new Error("Resources are only available in the Merlin desktop application"))
  return {
    kind: "browser-unavailable",
    list: unavailable,
    get: unavailable,
    create: unavailable,
    update: unavailable,
    claim: unavailable,
    addReference: unavailable,
    removeReference: unavailable,
  }
}
