import { createResizableController, type ResizableController } from "@ui-sdk/react/resizable"
import { useCallback, useEffect, useRef, useState } from "react"

import {
  cloneLayout,
  DEFAULT_PANEL_LAYOUT,
  fromUiSdkLayout,
  resolveLoadedLayout,
  toUiSdkLayout,
  type PanelLayout,
  type PanelLayoutLoadSource,
} from "./model"
import type { LayoutStore } from "./store"

export type PanelLayoutLoadOutcome = "loading" | PanelLayoutLoadSource | "load-error"

export type PanelLayoutSaveOutcome = "idle" | "saving" | "saved" | "error"

export interface PanelLayoutSaveState {
  status: PanelLayoutSaveOutcome
  message: string | null
}

export interface PanelLayoutState {
  controller: ResizableController
  layout: PanelLayout
  loaded: boolean
  loadOutcome: PanelLayoutLoadOutcome
  loadError: string | null
  saveState: PanelLayoutSaveState
  onLayoutChange(sizes: number[]): void
  onLayoutCommit(sizes: number[]): void
  resetLayout(): void
}

function contentFreeError(error: unknown, fallback: string): string {
  return error instanceof Error && error.message ? error.message : fallback
}

/**
 * Shared workbench/proof panel behavior: load once, validate, migrate the old
 * proof default once, keep undo-free in-memory state when a save fails, and
 * persist through the existing layout store only.
 */
export function usePanelLayout(store: LayoutStore): PanelLayoutState {
  const [controller] = useState(() => createResizableController())
  const [layout, setLayout] = useState<PanelLayout>(() => cloneLayout(DEFAULT_PANEL_LAYOUT))
  const layoutRef = useRef(layout)
  const saveSequence = useRef(0)
  const [loaded, setLoaded] = useState(false)
  const [loadOutcome, setLoadOutcome] = useState<PanelLayoutLoadOutcome>("loading")
  const [loadError, setLoadError] = useState<string | null>(null)
  const [saveState, setSaveState] = useState<PanelLayoutSaveState>({
    status: "idle",
    message: null,
  })

  const persistLayout = useCallback(
    async (next: PanelLayout) => {
      const sequence = ++saveSequence.current
      setSaveState({ status: "saving", message: null })
      try {
        await store.save(next)
        if (sequence !== saveSequence.current) return
        setSaveState({ status: "saved", message: null })
      } catch (error) {
        if (sequence !== saveSequence.current) return
        setSaveState({
          status: "error",
          message: contentFreeError(error, "Panel layout save failed"),
        })
      }
    },
    [store],
  )

  useEffect(() => {
    let active = true
    store
      .load()
      .then((stored) => {
        if (!active) return
        const resolved = resolveLoadedLayout(stored)
        layoutRef.current = resolved.layout
        setLayout(resolved.layout)
        setLoaded(true)
        setLoadOutcome(resolved.source)
        setLoadError(null)
        if (resolved.shouldPersist) void persistLayout(resolved.layout)
      })
      .catch((error: unknown) => {
        if (!active) return
        const fallback = cloneLayout(DEFAULT_PANEL_LAYOUT)
        layoutRef.current = fallback
        setLayout(fallback)
        setLoaded(true)
        setLoadOutcome("load-error")
        setLoadError(contentFreeError(error, "Panel layout load failed"))
      })
    return () => {
      active = false
      saveSequence.current += 1
    }
  }, [store, persistLayout])

  const updateFromSizes = useCallback((sizes: number[]) => {
    const next = fromUiSdkLayout(sizes, layoutRef.current)
    layoutRef.current = next
    setLayout(next)
    return next
  }, [])

  const onLayoutChange = useCallback(
    (sizes: number[]) => {
      updateFromSizes(sizes)
    },
    [updateFromSizes],
  )

  const onLayoutCommit = useCallback(
    (sizes: number[]) => {
      void persistLayout(updateFromSizes(sizes))
    },
    [persistLayout, updateFromSizes],
  )

  const resetLayout = useCallback(() => {
    const next = cloneLayout(DEFAULT_PANEL_LAYOUT)
    controller.setLayout(toUiSdkLayout(next), { reason: "imperative" })
    layoutRef.current = next
    setLayout(next)
    void persistLayout(next)
  }, [controller, persistLayout])

  return {
    controller,
    layout,
    loaded,
    loadOutcome,
    loadError,
    saveState,
    onLayoutChange,
    onLayoutCommit,
    resetLayout,
  }
}
