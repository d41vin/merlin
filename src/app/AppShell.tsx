import { Resizable, ResizableHandle, ResizablePanel } from "@ui-sdk/react/resizable"
import { useCallback, useEffect, useState } from "react"

import {
  DEFAULT_SIDEBAR_WIDTH,
  INITIAL_NAVIGATION,
  initialSidebarLayout,
  MAX_SIDEBAR_WIDTH,
  MIN_SIDEBAR_WIDTH,
  navigationForCreate,
  navigationForDestination,
  navigationForResource,
  withCreateIntentCleared,
  type CreateIntent,
  type DestinationId,
  type NavigationState,
} from "@/app/navigation"
import { StatusMessage } from "@/components/common/StatusMessage"
import { PAGE_HEADING_ID } from "@/components/shell/PageHeader"
import { PrimaryNavigation } from "@/components/shell/PrimaryNavigation"
import { OverviewPage } from "@/features/overview/OverviewPage"
import { ProjectsPage } from "@/features/projects/ProjectsPage"
import { ResourcesPage } from "@/features/resources/ResourcesPage"
import { applyApplicationSettings } from "@/settings/apply"
import { defaultApplicationSettings } from "@/settings/model"
import { createApplicationSettingsStore } from "@/settings/store"

export function AppShell() {
  const [settingsStore] = useState(createApplicationSettingsStore)
  const [settingsFailed, setSettingsFailed] = useState(false)
  const [navigation, setNavigation] = useState<NavigationState>(INITIAL_NAVIGATION)
  const [sidebarLayout] = useState(() => initialSidebarLayout(window.innerWidth))

  useEffect(() => {
    let active = true
    settingsStore
      .load()
      .then((stored) => {
        if (!active) return
        applyApplicationSettings(stored)
      })
      .catch(() => {
        if (!active) return
        applyApplicationSettings(defaultApplicationSettings())
        setSettingsFailed(true)
      })
    return () => {
      active = false
    }
  }, [settingsStore])

  const navigate = useCallback((destination: DestinationId) => {
    setNavigation(navigationForDestination(destination))
  }, [])

  const openResource = useCallback((resourceId: string) => {
    setNavigation(navigationForResource(resourceId))
  }, [])

  const requestCreate = useCallback((intent: CreateIntent) => {
    setNavigation(navigationForCreate(intent))
  }, [])

  const clearCreateIntent = useCallback(() => {
    setNavigation((current) => withCreateIntentCleared(current))
  }, [])

  return (
    <Resizable className="merlin-shell" defaultLayout={sidebarLayout}>
      <ResizablePanel
        id="merlin-sidebar"
        className="merlin-shell-sidebar-panel"
        defaultSize={`${DEFAULT_SIDEBAR_WIDTH}px`}
        minSize={`${MIN_SIDEBAR_WIDTH}px`}
        maxSize={`${MAX_SIDEBAR_WIDTH}px`}
      >
        <aside className="merlin-shell-sidebar" aria-label="Sidebar">
          <p className="merlin-metadata merlin-shell-brand">Merlin</p>
          <PrimaryNavigation activeDestination={navigation.destination} onNavigate={navigate} />
        </aside>
      </ResizablePanel>
      <ResizableHandle className="merlin-shell-resize-handle" aria-label="Resize sidebar" />
      <ResizablePanel className="merlin-shell-content-panel">
        <main className="merlin-shell-main" aria-labelledby={PAGE_HEADING_ID}>
          {settingsFailed ? <StatusMessage /> : null}
          {navigation.destination === "overview" ? (
            <OverviewPage
              onCreateProject={() => requestCreate("project")}
              onCreateResource={() => requestCreate("resource")}
            />
          ) : navigation.destination === "projects" ? (
            <ProjectsPage
              requestedCreateIntent={navigation.createIntent === "project"}
              onCreateIntentHandled={clearCreateIntent}
              onOpenResource={openResource}
            />
          ) : (
            <ResourcesPage
              requestedResourceId={navigation.selectedResourceId}
              requestedCreateIntent={navigation.createIntent === "resource"}
              onCreateIntentHandled={clearCreateIntent}
            />
          )}
        </main>
      </ResizablePanel>
    </Resizable>
  )
}
