import { invoke } from "@tauri-apps/api/core"

import type {
  LaunchActionInput,
  LaunchActionSummary,
  LaunchExecutionResult,
} from "@/launch-actions/model"

export interface LaunchActionStore {
  readonly kind: "native" | "browser-unavailable"
  list(projectId: string): Promise<LaunchActionSummary[]>
  create(projectId: string, input: LaunchActionInput): Promise<LaunchActionSummary>
  update(actionId: string, input: LaunchActionInput): Promise<LaunchActionSummary>
  delete(actionId: string): Promise<void>
  execute(actionId: string): Promise<LaunchExecutionResult>
  openChatgptProject(projectId: string): Promise<void>
}

export function createLaunchActionStore(): LaunchActionStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      list: (projectId) => invoke<LaunchActionSummary[]>("launch_actions_list", { projectId }),
      create: (projectId, input) =>
        invoke<LaunchActionSummary>("launch_action_create", { projectId, input }),
      update: (actionId, input) =>
        invoke<LaunchActionSummary>("launch_action_update", { actionId, input }),
      delete: (actionId) => invoke<void>("launch_action_delete", { actionId }),
      execute: (actionId) => invoke<LaunchExecutionResult>("launch_action_execute", { actionId }),
      openChatgptProject: (projectId) => invoke<void>("project_open_chatgpt_url", { projectId }),
    }
  }

  const unavailable = () =>
    Promise.reject(new Error("Launch actions are only available in the Merlin desktop application"))
  return {
    kind: "browser-unavailable",
    list: unavailable,
    create: unavailable,
    update: unavailable,
    delete: unavailable,
    execute: unavailable,
    openChatgptProject: unavailable,
  }
}
