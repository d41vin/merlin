import { useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { isMarkdownFamily, type DocsFileSummary, type DocsManifest } from "@/docs/model"
import { selectDocsPanelState, type DocsPanelLoadState } from "@/docs/panel"
import type { DocsStore } from "@/docs/store"
import { DocsCreateActions, type DocsCreateResult } from "@/features/docs/DocsCreateActions"
import { DocsNavigation, type DocsFocusRequest } from "@/features/docs/DocsNavigation"
import type { ProjectSummary } from "@/projects/model"

interface DocsPanelProps {
  project: ProjectSummary
  store: DocsStore
  revision: number
  focusRequest: DocsFocusRequest | null
  onOpenDocument(relativePath: string): void
  onOpenWorkspace(): void
  onOpenProjectDetails(): void
}

/**
 * Workbench Docs navigation. It reuses the Phase 2 manifest commands, tree,
 * recent documents, and create controls; the full editor and recovery
 * workspace stay dedicated full-size views.
 */
export function DocsPanel({
  project,
  store,
  revision,
  focusRequest,
  onOpenDocument,
  onOpenWorkspace,
  onOpenProjectDetails,
}: DocsPanelProps) {
  if (store.kind === "browser-unavailable") {
    return (
      <p className="merlin-status" data-kind="warning" role="status">
        Docs browsing is only available in the Merlin desktop application.
      </p>
    )
  }
  return (
    <NativeDocsPanel
      project={project}
      store={store}
      revision={revision}
      focusRequest={focusRequest}
      onOpenDocument={onOpenDocument}
      onOpenWorkspace={onOpenWorkspace}
      onOpenProjectDetails={onOpenProjectDetails}
    />
  )
}

function NativeDocsPanel({
  project,
  store,
  revision,
  focusRequest,
  onOpenDocument,
  onOpenWorkspace,
  onOpenProjectDetails,
}: DocsPanelProps & { store: DocsStore }) {
  const docsRoot = project.docsRoot
  const loadable =
    project.status !== "archived" &&
    docsRoot !== null &&
    docsRoot.status === "active" &&
    docsRoot.available
  const docsRootKey = docsRoot
    ? `${docsRoot.kind}:${docsRoot.status}:${docsRoot.path}:${docsRoot.available}`
    : "none"
  const [manifest, setManifest] = useState<DocsManifest | null>(null)
  const [loadState, setLoadState] = useState<DocsPanelLoadState>(loadable ? "loading" : "idle")
  const [reloadKey, setReloadKey] = useState(0)
  const [notice, setNotice] = useState<string | null>(null)
  const [openMessage, setOpenMessage] = useState<string | null>(null)
  const workspaceButtonRef = useRef<HTMLButtonElement | null>(null)
  const handledFocusNonce = useRef<number>(-1)

  useEffect(() => {
    if (!loadable) {
      setManifest(null)
      setLoadState("idle")
      return
    }
    let active = true
    setLoadState("loading")
    setOpenMessage(null)
    void (async () => {
      try {
        await store.recoverSync(project.id).catch(() => {})
        let next: DocsManifest | null = null
        try {
          const result = await store.reconcile(project.id)
          next = result.manifest
        } catch {
          next = await store.getManifest(project.id)
        }
        if (!active) return
        setManifest(next)
        setLoadState("ready")
      } catch {
        if (!active) return
        setManifest(null)
        setLoadState("error")
      }
    })()
    return () => {
      active = false
    }
  }, [store, project.id, loadable, docsRootKey, revision, reloadKey])

  const entryCount = manifest ? manifest.files.length + manifest.folders.length : null
  const state = selectDocsPanelState({
    projectStatus: project.status,
    docsRoot,
    repositoryAvailable: project.repository?.available ?? null,
    loadState,
    entryCount,
  })

  useEffect(() => {
    if (!focusRequest || focusRequest.path !== null) return
    if (focusRequest.nonce === handledFocusNonce.current) return
    if (!state.canOpenWorkspace) return
    handledFocusNonce.current = focusRequest.nonce
    window.requestAnimationFrame(() => workspaceButtonRef.current?.focus())
  }, [focusRequest, state.canOpenWorkspace])

  function handleOpenFile(file: DocsFileSummary) {
    setOpenMessage(null)
    setNotice(null)
    if (!isMarkdownFamily(file)) {
      setOpenMessage("This entry is not a Markdown document, so Merlin does not open it in the editor.")
      return
    }
    if (file.status !== "present") {
      setOpenMessage(
        "This document is not available in the current Docs manifest. Merlin does not treat absence as deletion.",
      )
      return
    }
    onOpenDocument(file.relativePath)
  }

  function handleCreated(result: DocsCreateResult) {
    setNotice(
      `Created ${result.kind} ${result.relativePath} in the ${result.activeSide.replaceAll("_", " ")}.`,
    )
    if (result.kind === "file") {
      onOpenDocument(result.relativePath)
      return
    }
    setReloadKey((key) => key + 1)
  }

  return (
    <div className="merlin-workbench-docs" data-testid="workbench-docs-panel">
      <p
        className="merlin-status"
        data-kind={state.kind}
        role={state.mode === "error" ? "alert" : "status"}
        data-testid="docs-panel-state"
      >
        {state.message}
      </p>
      {openMessage ? (
        <p className="merlin-status" data-kind="warning" role="status">
          {openMessage}
        </p>
      ) : null}
      {notice ? (
        <p className="merlin-status" data-kind="success" role="status">
          {notice}
        </p>
      ) : null}

      {state.canBrowse && manifest ? (
        <DocsNavigation
          manifest={manifest}
          onOpenFile={handleOpenFile}
          focusRequest={focusRequest}
        />
      ) : null}

      <div className="merlin-workbench-docs-actions">
        {state.canCreate ? (
          <DocsCreateActions projectId={project.id} store={store} onCreated={handleCreated} />
        ) : null}
        {state.canOpenWorkspace ? (
          <Button
            type="button"
            size="sm"
            variant="outline"
            ref={workspaceButtonRef}
            onClick={onOpenWorkspace}
          >
            Open Docs workspace
          </Button>
        ) : null}
        {state.canConfigure ? (
          <Button type="button" size="sm" variant="outline" onClick={onOpenProjectDetails}>
            Open project details
          </Button>
        ) : null}
        {state.mode === "error" ? (
          <Button type="button" size="sm" variant="outline" onClick={() => setReloadKey((key) => key + 1)}>
            Retry Docs
          </Button>
        ) : null}
      </div>
    </div>
  )
}
