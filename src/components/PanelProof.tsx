import { Resizable, ResizableHandle, ResizablePanel } from "@ui-sdk/react/resizable"
import { Fragment } from "react"

import { Button } from "@/components/ui/button"
import { ORDERED_PANEL_IDS, PANEL_LABELS, toUiSdkLayout, type PanelId } from "@/layout/model"
import type { LayoutStore } from "@/layout/store"
import { usePanelLayout, type PanelLayoutState } from "@/layout/usePanelLayout"

interface PanelProofProps {
  store: LayoutStore
}

function proofStatus(layout: PanelLayoutState, store: LayoutStore) {
  if (!layout.loaded) {
    return { message: "Loading layout", kind: "pending" as const }
  }
  if (layout.loadOutcome === "load-error") {
    return {
      message: layout.loadError ?? "Layout load failed",
      kind: "error" as const,
    }
  }
  if (layout.loadOutcome === "fallback") {
    return {
      message: "Saved layout is invalid; using the default layout for this session",
      kind: "warning" as const,
    }
  }
  if (layout.saveState.status === "error") {
    return {
      message: layout.saveState.message ?? "Layout save failed",
      kind: "error" as const,
    }
  }
  if (layout.loadOutcome === "migrated") {
    return {
      message: "Panel layout migrated to the Docs and Todos workbench default",
      kind: "success" as const,
    }
  }
  if (layout.saveState.status === "saving") {
    return { message: "Saving layout", kind: "pending" as const }
  }
  if (layout.saveState.status === "saved") {
    return { message: "Layout saved to SQLite", kind: "success" as const }
  }
  return {
    message: store.kind === "sqlite" ? "SQLite layout ready" : "Browser-only interaction proof",
    kind: "success" as const,
  }
}

export function PanelProof({ store }: PanelProofProps) {
  const layout = usePanelLayout(store)
  const status = proofStatus(layout, store)

  return (
    <section className="merlin-surface" aria-labelledby="panel-proof-title">
      <h2 className="merlin-section-title" id="panel-proof-title">
        UI SDK panel interaction
      </h2>
      <p className="merlin-reading">
        Four controlled panels expose pointer, keyboard, collapse, restore, and reset behavior.
        Layout commits use typed Tauri commands; browser localStorage is never configured.
      </p>
      <div className="merlin-toolbar">
        <Button
          type="button"
          variant="outline"
          onClick={layout.resetLayout}
          disabled={!layout.loaded}
        >
          Reset panel layout
        </Button>
      </div>
      <div
        className="merlin-status"
        role="status"
        data-kind={status.kind}
        data-testid="layout-status"
      >
        {status.message}
      </div>
      <div className="merlin-panel-proof" data-testid="panel-proof">
        <Resizable
          controller={layout.controller}
          layout={toUiSdkLayout(layout.layout)}
          onLayoutChange={layout.onLayoutChange}
          onLayoutCommit={layout.onLayoutCommit}
          role="group"
          aria-label="Phase 0 panel proof"
        >
          {ORDERED_PANEL_IDS.map((id: PanelId, index) => {
            const panel = layout.layout.panels[index]
            if (!panel) throw new Error(`Missing panel state: ${id}`)
            return (
              <Fragment key={id}>
                <ResizablePanel
                  id={id}
                  defaultSize={panel.restoreSize}
                  minSize={10}
                  collapsible
                  collapsedSize={0}
                  data-testid={`panel-${id}`}
                  role="region"
                  aria-label={PANEL_LABELS[id]}
                >
                  <div className="merlin-panel-heading">
                    <h3>{PANEL_LABELS[id]}</h3>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      className="merlin-panel-collapse"
                      aria-label={`${panel.collapsed ? "Restore" : "Collapse"} ${PANEL_LABELS[id]}`}
                      onClick={() => {
                        if (layout.controller.isCollapsed(id)) layout.controller.expand(id)
                        else layout.controller.collapse(id)
                      }}
                    >
                      {panel.collapsed ? "Restore" : "Collapse"}
                    </Button>
                  </div>
                  <div className="merlin-metadata" data-testid={`panel-size-${id}`}>
                    {panel.size.toFixed(1)}% · restore {panel.restoreSize.toFixed(1)}%
                  </div>
                  <button type="button" className="merlin-link-button" tabIndex={0}>
                    Focus sentinel {PANEL_LABELS[id]}
                  </button>
                </ResizablePanel>
                {index < ORDERED_PANEL_IDS.length - 1 ? (
                  <ResizableHandle
                    aria-label={`Resize ${PANEL_LABELS[id]} and ${
                      PANEL_LABELS[ORDERED_PANEL_IDS[index + 1] ?? "resources"]
                    }`}
                  />
                ) : null}
              </Fragment>
            )
          })}
        </Resizable>
      </div>
      <output className="merlin-result" data-testid="layout-json" aria-label="Current layout">
        {JSON.stringify(layout.layout)}
      </output>
    </section>
  )
}
