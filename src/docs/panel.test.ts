import { describe, expect, it } from "vitest"

import { selectDocsPanelState, type DocsPanelLoadState } from "@/docs/panel"
import type { DocsRootSummary, ProjectStatus } from "@/projects/model"

const activeRoot: DocsRootSummary = {
  kind: "repository",
  relativePath: "docs",
  path: "C:/dev/project/docs",
  status: "active",
  available: true,
}

function input(overrides: {
  projectStatus?: ProjectStatus
  docsRoot?: DocsRootSummary | null
  repositoryAvailable?: boolean | null
  loadState?: DocsPanelLoadState
  entryCount?: number | null
}) {
  return {
    projectStatus: overrides.projectStatus ?? ("active" as ProjectStatus),
    docsRoot: overrides.docsRoot === undefined ? activeRoot : overrides.docsRoot,
    repositoryAvailable:
      overrides.repositoryAvailable === undefined ? true : overrides.repositoryAvailable,
    loadState: overrides.loadState ?? ("ready" as DocsPanelLoadState),
    entryCount: overrides.entryCount === undefined ? 2 : overrides.entryCount,
  }
}

describe("docs panel state selection", () => {
  it("selects the ready browsing state with create and workspace actions", () => {
    const state = selectDocsPanelState(input({}))
    expect(state.mode).toBe("ready")
    expect(state.canBrowse).toBe(true)
    expect(state.canCreate).toBe(true)
    expect(state.canOpenWorkspace).toBe(true)
    expect(state.canConfigure).toBe(false)
  })

  it("reports an archived project as read-only without loading or creating", () => {
    const state = selectDocsPanelState(input({ projectStatus: "archived" }))
    expect(state.mode).toBe("archived")
    expect(state.message).toMatch(/read-only/)
    expect(state.canBrowse).toBe(false)
    expect(state.canCreate).toBe(false)
    expect(state.canOpenWorkspace).toBe(false)
  })

  it("distinguishes no root from a skipped root", () => {
    const noRoot = selectDocsPanelState(input({ docsRoot: null }))
    expect(noRoot.mode).toBe("no-root")
    expect(noRoot.canConfigure).toBe(true)
    expect(noRoot.canBrowse).toBe(false)

    const skipped = selectDocsPanelState(
      input({ docsRoot: { ...activeRoot, status: "skipped", available: true } }),
    )
    expect(skipped.mode).toBe("skipped")
    expect(skipped.canConfigure).toBe(true)
    expect(skipped.canOpenWorkspace).toBe(false)
  })

  it("reports a missing root without treating absence as deletion", () => {
    const state = selectDocsPanelState(
      input({ docsRoot: { ...activeRoot, status: "missing", available: false } }),
    )
    expect(state.mode).toBe("root-missing")
    expect(state.message).toMatch(/does not treat absence as deletion/)
    expect(state.canBrowse).toBe(false)
    expect(state.canCreate).toBe(false)
    expect(state.canOpenWorkspace).toBe(true)
  })

  it("reports an unavailable repository as distinct from a missing root", () => {
    const state = selectDocsPanelState(
      input({
        docsRoot: { ...activeRoot, available: false, status: "active" },
        repositoryAvailable: false,
      }),
    )
    expect(state.mode).toBe("repository-unavailable")
    expect(state.message).toMatch(/repository is unavailable/)
    expect(state.canOpenWorkspace).toBe(true)
  })

  it("keeps a project-store Docs root available without a repository", () => {
    const state = selectDocsPanelState(
      input({
        docsRoot: {
          kind: "project_store",
          relativePath: "",
          path: "C:/data/project-store/docs",
          status: "active",
          available: true,
        },
        repositoryAvailable: null,
      }),
    )
    expect(state.mode).toBe("ready")
  })

  it("distinguishes loading, empty, and error states", () => {
    expect(selectDocsPanelState(input({ loadState: "loading" })).mode).toBe("loading")
    expect(selectDocsPanelState(input({ loadState: "idle" })).mode).toBe("loading")

    const empty = selectDocsPanelState(input({ entryCount: 0 }))
    expect(empty.mode).toBe("empty")
    expect(empty.canCreate).toBe(true)
    expect(empty.canBrowse).toBe(true)

    const error = selectDocsPanelState(input({ loadState: "error" }))
    expect(error.mode).toBe("error")
    expect(error.kind).toBe("error")
    expect(error.canBrowse).toBe(false)
  })
})
