import { invoke } from "@tauri-apps/api/core"

import type { ActivityEvent, ActivityRefreshResult } from "@/activity/model"

export interface ActivityStore {
  readonly kind: "native" | "browser-unavailable"
  list(projectId: string): Promise<ActivityEvent[]>
  refresh(projectId: string): Promise<ActivityRefreshResult>
}

export function createActivityStore(): ActivityStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      list: (projectId) => invoke<ActivityEvent[]>("activity_list", { projectId }),
      refresh: (projectId) => invoke<ActivityRefreshResult>("activity_refresh", { projectId }),
    }
  }

  const unavailable = () =>
    Promise.reject(new Error("Activity is only available in the Merlin desktop application"))
  return {
    kind: "browser-unavailable",
    list: unavailable,
    refresh: unavailable,
  }
}
