import { invoke } from "@tauri-apps/api/core"

import type { MilestoneStatus, MilestoneSummary } from "@/milestones/model"

export interface MilestoneStore {
  readonly kind: "native" | "browser-unavailable"
  list(projectId: string): Promise<MilestoneSummary[]>
  create(
    projectId: string,
    title: string,
    description: string,
    targetDate: string | null,
  ): Promise<MilestoneSummary>
  update(
    milestoneId: string,
    title: string,
    description: string,
    targetDate: string | null,
  ): Promise<MilestoneSummary>
  setStatus(milestoneId: string, status: MilestoneStatus): Promise<MilestoneSummary>
}

export function createMilestoneStore(): MilestoneStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      list: (projectId) => invoke<MilestoneSummary[]>("milestones_list", { projectId }),
      create: (projectId, title, description, targetDate) =>
        invoke<MilestoneSummary>("milestone_create", {
          projectId,
          title,
          description,
          targetDate,
        }),
      update: (milestoneId, title, description, targetDate) =>
        invoke<MilestoneSummary>("milestone_update", {
          milestoneId,
          title,
          description,
          targetDate,
        }),
      setStatus: (milestoneId, status) =>
        invoke<MilestoneSummary>("milestone_set_status", { milestoneId, status }),
    }
  }

  const unavailable = () =>
    Promise.reject(new Error("Milestones are only available in the Merlin desktop application"))
  return {
    kind: "browser-unavailable",
    list: unavailable,
    create: unavailable,
    update: unavailable,
    setStatus: unavailable,
  }
}
