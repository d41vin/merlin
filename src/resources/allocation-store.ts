import { invoke } from "@tauri-apps/api/core"

import type {
  ProjectResourceAllocationSummary,
  ResourceProjectAllocationSummary,
} from "@/resources/model"

export interface ResourceAllocationStore {
  readonly kind: "native" | "browser-unavailable"
  listProject(projectId: string): Promise<ProjectResourceAllocationSummary[]>
  listResource(resourceId: string): Promise<ResourceProjectAllocationSummary[]>
  allocate(
    projectId: string,
    resourceId: string,
    notes: string,
  ): Promise<ProjectResourceAllocationSummary>
  unallocate(projectId: string, resourceId: string): Promise<void>
}

export function createResourceAllocationStore(): ResourceAllocationStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      listProject: (projectId) =>
        invoke<ProjectResourceAllocationSummary[]>("project_resource_allocations_list", {
          projectId,
        }),
      listResource: (resourceId) =>
        invoke<ResourceProjectAllocationSummary[]>("resource_project_allocations_list", {
          resourceId,
        }),
      allocate: (projectId, resourceId, notes) =>
        invoke<ProjectResourceAllocationSummary>("resource_allocation_allocate", {
          projectId,
          resourceId,
          notes,
        }),
      unallocate: (projectId, resourceId) =>
        invoke<void>("resource_allocation_remove", { projectId, resourceId }),
    }
  }

  const unavailable = () =>
    Promise.reject(
      new Error("Resource allocation is only available in the Merlin desktop application"),
    )
  return {
    kind: "browser-unavailable",
    listProject: unavailable,
    listResource: unavailable,
    allocate: unavailable,
    unallocate: unavailable,
  }
}
