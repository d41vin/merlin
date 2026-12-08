import { invoke } from "@tauri-apps/api/core"

import type { OverviewSnapshot } from "@/overview/model"

export interface OverviewStore {
  readonly kind: "native" | "browser-unavailable"
  load(today: string): Promise<OverviewSnapshot>
}

export function createOverviewStore(): OverviewStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      load: (today) => invoke<OverviewSnapshot>("overview_snapshot", { today }),
    }
  }

  return {
    kind: "browser-unavailable",
    load: () =>
      Promise.reject(new Error("Overview is only available in the Merlin desktop application")),
  }
}
