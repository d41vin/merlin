import type { DocsRootSummary, ProjectStatus } from "@/projects/model"

export type DocsPanelLoadState = "idle" | "loading" | "ready" | "error"

export type DocsPanelMode =
  | "archived"
  | "no-root"
  | "skipped"
  | "repository-unavailable"
  | "root-missing"
  | "loading"
  | "error"
  | "empty"
  | "ready"

export interface DocsPanelState {
  mode: DocsPanelMode
  message: string
  kind: "pending" | "warning" | "error" | "success"
  canConfigure: boolean
  canBrowse: boolean
  canCreate: boolean
  canOpenWorkspace: boolean
}

export interface DocsPanelStateInput {
  projectStatus: ProjectStatus
  docsRoot: DocsRootSummary | null
  repositoryAvailable: boolean | null
  loadState: DocsPanelLoadState
  entryCount: number | null
}

/**
 * Selects the honest workbench Docs state without inventing entries, activity, or
 * availability. Loading is distinct from empty, and absence is never deletion.
 */
export function selectDocsPanelState(input: DocsPanelStateInput): DocsPanelState {
  const { projectStatus, docsRoot, repositoryAvailable, loadState, entryCount } = input

  if (projectStatus === "archived") {
    return {
      mode: "archived",
      message:
        "This project is archived. Docs are read-only until it is restored; nothing is deleted.",
      kind: "warning",
      canConfigure: false,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: false,
    }
  }

  if (!docsRoot) {
    return {
      mode: "no-root",
      message: "No Docs root is configured. Configure or skip Docs in project details.",
      kind: "warning",
      canConfigure: true,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: false,
    }
  }

  if (docsRoot.status === "skipped") {
    return {
      mode: "skipped",
      message: "Docs are skipped for this project. Configure a Docs root in project details.",
      kind: "warning",
      canConfigure: true,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: false,
    }
  }

  if (docsRoot.kind === "repository" && repositoryAvailable === false) {
    return {
      mode: "repository-unavailable",
      message:
        "The repository is unavailable for this Docs root. Merlin does not treat absence as deletion; restore access before browsing or creating Docs.",
      kind: "warning",
      canConfigure: false,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: true,
    }
  }

  if (docsRoot.status === "missing" || !docsRoot.available) {
    return {
      mode: "root-missing",
      message:
        "The Docs root is missing at its registered location. Merlin does not treat absence as deletion; review it in project details.",
      kind: "warning",
      canConfigure: true,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: true,
    }
  }

  if (loadState === "idle" || loadState === "loading") {
    return {
      mode: "loading",
      message: "Loading Docs navigation.",
      kind: "pending",
      canConfigure: false,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: true,
    }
  }

  if (loadState === "error") {
    return {
      mode: "error",
      message: "Docs could not be loaded. Merlin did not change any file.",
      kind: "error",
      canConfigure: false,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: true,
    }
  }

  if (entryCount === null) {
    return {
      mode: "loading",
      message: "Loading Docs navigation.",
      kind: "pending",
      canConfigure: false,
      canBrowse: false,
      canCreate: false,
      canOpenWorkspace: true,
    }
  }

  if (entryCount === 0) {
    return {
      mode: "empty",
      message:
        "No entries in this Docs root yet. Create a Markdown file or folder, or add files in the Docs root itself.",
      kind: "success",
      canConfigure: false,
      canBrowse: true,
      canCreate: true,
      canOpenWorkspace: true,
    }
  }

  return {
    mode: "ready",
    message: "Select a Markdown document to open it in the full-size editor.",
    kind: "success",
    canConfigure: false,
    canBrowse: true,
    canCreate: true,
    canOpenWorkspace: true,
  }
}
