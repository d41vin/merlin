export const ORDERED_PANEL_IDS = ["docs", "todos", "activity", "resources"] as const

export type PanelId = (typeof ORDERED_PANEL_IDS)[number]

export interface PanelState {
  id: PanelId
  size: number
  restoreSize: number
  collapsed: boolean
}

export interface PanelLayout {
  version: 1
  panels: PanelState[]
}

export const PANEL_LABELS: Record<PanelId, string> = {
  docs: "Docs",
  todos: "Todos",
  activity: "Activity",
  resources: "Resources",
}

export const DEFAULT_PANEL_SIZES = [35, 35, 15, 15] as const

export const DEFAULT_PANEL_LAYOUT: PanelLayout = {
  version: 1,
  panels: ORDERED_PANEL_IDS.map((id, index) => ({
    id,
    size: DEFAULT_PANEL_SIZES[index],
    restoreSize: DEFAULT_PANEL_SIZES[index],
    collapsed: false,
  })),
}

export const LEGACY_PROOF_PANEL_LAYOUT: PanelLayout = {
  version: 1,
  panels: ORDERED_PANEL_IDS.map((id) => ({
    id,
    size: 25,
    restoreSize: 25,
    collapsed: false,
  })),
}

export function cloneLayout(layout: PanelLayout): PanelLayout {
  return {
    version: 1,
    panels: layout.panels.map((panel) => ({ ...panel })),
  }
}

export function isLegacyProofLayout(layout: PanelLayout): boolean {
  return layout.panels.every(
    (panel) => panel.size === 25 && panel.restoreSize === 25 && !panel.collapsed,
  )
}

export function validatePanelLayout(value: unknown): PanelLayout {
  if (!value || typeof value !== "object") throw new Error("Layout must be an object")
  const candidate = value as Partial<PanelLayout>
  const rootKeys = Object.keys(value).sort()
  if (rootKeys.join(",") !== "panels,version") {
    throw new Error("Layout contains unknown fields")
  }
  if (candidate.version !== 1) throw new Error("Layout version must be 1")
  if (!Array.isArray(candidate.panels) || candidate.panels.length !== ORDERED_PANEL_IDS.length) {
    throw new Error("Layout must contain exactly four panels")
  }

  const panels = candidate.panels.map((panel, index) => {
    if (!panel || typeof panel !== "object") throw new Error("Panel must be an object")
    const panelKeys = Object.keys(panel).sort()
    if (panelKeys.join(",") !== "collapsed,id,restoreSize,size") {
      throw new Error("Panel contains unknown fields")
    }
    const expectedId = ORDERED_PANEL_IDS[index]
    if (panel.id !== expectedId) {
      throw new Error(`Panel ${index} must be ${expectedId}`)
    }
    if (!Number.isFinite(panel.size) || panel.size < 0 || panel.size > 100) {
      throw new Error(`Panel ${expectedId} has an invalid size`)
    }
    if (!Number.isFinite(panel.restoreSize) || panel.restoreSize <= 0 || panel.restoreSize > 100) {
      throw new Error(`Panel ${expectedId} has an invalid restore size`)
    }
    if (typeof panel.collapsed !== "boolean" || panel.collapsed !== (panel.size === 0)) {
      throw new Error(`Panel ${expectedId} has inconsistent collapse state`)
    }
    return { ...panel }
  })

  const total = panels.reduce((sum, panel) => sum + panel.size, 0)
  if (!Number.isFinite(total) || Math.abs(total - 100) > 0.01) {
    throw new Error("Panel sizes must sum to 100 within 0.01")
  }
  return { version: 1, panels }
}

export type PanelLayoutLoadSource = "default" | "stored" | "migrated" | "fallback"

export interface ResolvedPanelLayout {
  layout: PanelLayout
  source: PanelLayoutLoadSource
  shouldPersist: boolean
}

/**
 * Decides what a workbench should show for a stored value. Malformed values fall
 * back in memory and are left untouched until an explicit save or reset.
 */
export function resolveLoadedLayout(stored: unknown): ResolvedPanelLayout {
  if (stored === null || stored === undefined) {
    return { layout: cloneLayout(DEFAULT_PANEL_LAYOUT), source: "default", shouldPersist: false }
  }

  try {
    const layout = validatePanelLayout(stored)
    if (isLegacyProofLayout(layout)) {
      return {
        layout: cloneLayout(DEFAULT_PANEL_LAYOUT),
        source: "migrated",
        shouldPersist: true,
      }
    }
    return { layout, source: "stored", shouldPersist: false }
  } catch {
    return { layout: cloneLayout(DEFAULT_PANEL_LAYOUT), source: "fallback", shouldPersist: false }
  }
}

export function fromUiSdkLayout(sizes: number[], previous: PanelLayout): PanelLayout {
  if (sizes.length !== ORDERED_PANEL_IDS.length) {
    throw new Error("UI SDK returned an unexpected panel count")
  }

  const layout = {
    version: 1 as const,
    panels: ORDERED_PANEL_IDS.map((id, index) => {
      const size = sizes[index]
      if (size === undefined) throw new Error(`Missing UI SDK size for ${id}`)
      const oldPanel = previous.panels[index]
      if (oldPanel === undefined) throw new Error(`Missing prior panel ${id}`)
      return {
        id,
        size,
        restoreSize: size > 0 ? size : oldPanel.restoreSize,
        collapsed: size === 0,
      }
    }),
  }
  return validatePanelLayout(layout)
}

export function toUiSdkLayout(layout: PanelLayout): number[] {
  const valid = validatePanelLayout(layout)
  return valid.panels.map((panel) => panel.size)
}
