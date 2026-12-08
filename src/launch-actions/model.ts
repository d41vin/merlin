export type LaunchActionKind = "application" | "terminal" | "url" | "folder"

export type LaunchActionOwnerType = "project" | "resource"

export type LaunchArgument = { kind: "literal"; value: string } | { kind: "repository_path" }

export interface LaunchActionSummary {
  id: string
  ownerType: LaunchActionOwnerType
  ownerId: string
  name: string
  actionKind: LaunchActionKind
  enabled: boolean
  executablePath: string | null
  arguments: LaunchArgument[]
  workingDirectory: string | null
  url: string | null
  folderPath: string | null
  createdAt: string
  updatedAt: string
}

export interface LaunchActionInput {
  name: string
  actionKind: LaunchActionKind
  executablePath: string | null
  arguments: LaunchArgument[]
  workingDirectory: string | null
  url: string | null
  folderPath: string | null
}

export interface LaunchExecutionResult {
  actionId: string
  actionKind: LaunchActionKind
}

export const LAUNCH_ACTION_KIND_LABELS: Record<LaunchActionKind, string> = {
  application: "Application",
  terminal: "Terminal",
  url: "URL",
  folder: "Folder",
}

export const LAUNCH_ACTION_KINDS: LaunchActionKind[] = ["application", "terminal", "url", "folder"]

export function actionRequiresRepository(action: LaunchActionSummary): boolean {
  return action.arguments.some((argument) => argument.kind === "repository_path")
}

export function launchArgumentLabel(argument: LaunchArgument): string {
  return argument.kind === "repository_path" ? "Repository path token" : argument.value
}

export function launchActionConfigurationLabel(action: LaunchActionSummary): string {
  switch (action.actionKind) {
    case "application":
    case "terminal":
      return action.executablePath ?? "No executable recorded"
    case "url":
      return action.url ?? "No URL recorded"
    case "folder":
      return action.folderPath ?? "No folder recorded"
  }
}
