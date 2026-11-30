import { describe, expect, it } from "vitest"

import {
  cloneLayout,
  DEFAULT_PANEL_LAYOUT,
  fromUiSdkLayout,
  isLegacyProofLayout,
  LEGACY_PROOF_PANEL_LAYOUT,
  ORDERED_PANEL_IDS,
  resolveLoadedLayout,
  toUiSdkLayout,
  validatePanelLayout,
  type PanelLayout,
} from "./model"

describe("panel layout serialization", () => {
  it("uses the Docs and Todos workbench default with matching restore sizes", () => {
    expect(DEFAULT_PANEL_LAYOUT.panels.map((panel) => panel.id)).toEqual(ORDERED_PANEL_IDS)
    expect(DEFAULT_PANEL_LAYOUT.panels.map((panel) => panel.size)).toEqual([35, 35, 15, 15])
    expect(DEFAULT_PANEL_LAYOUT.panels.map((panel) => panel.restoreSize)).toEqual([35, 35, 15, 15])
    expect(DEFAULT_PANEL_LAYOUT.panels.every((panel) => !panel.collapsed)).toBe(true)
    expect(DEFAULT_PANEL_LAYOUT.panels.reduce((sum, panel) => sum + panel.size, 0)).toBe(100)
  })

  it("round-trips validated UI SDK sizes and retains collapse restore sizes", () => {
    const layout = fromUiSdkLayout([40, 0, 35, 25], DEFAULT_PANEL_LAYOUT)
    expect(layout.panels.map((panel) => panel.id)).toEqual(ORDERED_PANEL_IDS)
    expect(layout.panels[1]).toEqual({
      id: "todos",
      size: 0,
      restoreSize: 35,
      collapsed: true,
    })
    expect(validatePanelLayout(JSON.parse(JSON.stringify(layout)))).toEqual(layout)
    expect(toUiSdkLayout(layout)).toEqual([40, 0, 35, 25])
  })

  it("does not mutate the default layout across resets", () => {
    const copy = cloneLayout(DEFAULT_PANEL_LAYOUT)
    copy.panels[0]!.size = 50
    expect(DEFAULT_PANEL_LAYOUT.panels[0]!.size).toBe(35)
    expect(fromUiSdkLayout([35, 35, 15, 15], copy)).toEqual(DEFAULT_PANEL_LAYOUT)
  })

  it("rejects malformed, non-finite, unknown, and inconsistent snapshots", () => {
    const invalid = [
      null,
      {},
      { ...DEFAULT_PANEL_LAYOUT, version: 2 },
      { ...DEFAULT_PANEL_LAYOUT, extra: true },
      { ...DEFAULT_PANEL_LAYOUT, panels: DEFAULT_PANEL_LAYOUT.panels.slice(1) },
      { ...DEFAULT_PANEL_LAYOUT, panels: [...DEFAULT_PANEL_LAYOUT.panels].reverse() },
      ...[
        (layout: PanelLayout) => {
          layout.panels[0]!.size = Number.NaN
        },
        (layout: PanelLayout) => {
          layout.panels[0]!.size = -1
        },
        (layout: PanelLayout) => {
          layout.panels[0]!.size = 24
        },
        (layout: PanelLayout) => {
          layout.panels[0]!.size = 0
        },
        (layout: PanelLayout) => {
          layout.panels[0]!.restoreSize = 0
        },
        (layout: PanelLayout) => {
          Object.assign(layout.panels[0]!, { unexpected: true })
        },
      ].map((mutate) => {
        const layout = cloneLayout(DEFAULT_PANEL_LAYOUT)
        mutate(layout)
        return layout
      }),
    ]

    for (const candidate of invalid) {
      expect(() => validatePanelLayout(candidate)).toThrow()
    }
  })
})

describe("stored panel layout recovery", () => {
  it("uses the default when no layout is stored", () => {
    expect(resolveLoadedLayout(null)).toEqual({
      layout: DEFAULT_PANEL_LAYOUT,
      source: "default",
      shouldPersist: false,
    })
    expect(resolveLoadedLayout(undefined)).toEqual({
      layout: DEFAULT_PANEL_LAYOUT,
      source: "default",
      shouldPersist: false,
    })
  })

  it("preserves a custom valid layout", () => {
    const custom = fromUiSdkLayout([45, 0, 30, 25], DEFAULT_PANEL_LAYOUT)
    expect(resolveLoadedLayout(custom)).toEqual({
      layout: custom,
      source: "stored",
      shouldPersist: false,
    })
    expect(isLegacyProofLayout(custom)).toBe(false)
  })

  it("migrates exactly the old even proof snapshot once", () => {
    const resolved = resolveLoadedLayout(LEGACY_PROOF_PANEL_LAYOUT)
    expect(resolved.source).toBe("migrated")
    expect(resolved.shouldPersist).toBe(true)
    expect(resolved.layout).toEqual(DEFAULT_PANEL_LAYOUT)

    const touched = cloneLayout(LEGACY_PROOF_PANEL_LAYOUT)
    touched.panels[0]!.size = 26
    touched.panels[1]!.size = 24
    expect(resolveLoadedLayout(touched)).toEqual({
      layout: touched,
      source: "stored",
      shouldPersist: false,
    })
  })

  it("falls back in memory for malformed values without persisting", () => {
    for (const malformed of [
      "{broken",
      {},
      { version: 1, panels: [] },
      { version: 1, panels: [...LEGACY_PROOF_PANEL_LAYOUT.panels].reverse() },
      { version: 2, panels: DEFAULT_PANEL_LAYOUT.panels },
      { version: 1, panels: DEFAULT_PANEL_LAYOUT.panels, extra: true },
    ]) {
      expect(resolveLoadedLayout(malformed)).toEqual({
        layout: DEFAULT_PANEL_LAYOUT,
        source: "fallback",
        shouldPersist: false,
      })
    }
  })
})
