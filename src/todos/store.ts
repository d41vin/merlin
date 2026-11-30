import { invoke } from "@tauri-apps/api/core"

import type { TodoDetail, TodoStatus, TodoSummary } from "@/todos/model"

export interface TodoStore {
  readonly kind: "native" | "browser-unavailable"
  list(projectId: string | null): Promise<TodoSummary[]>
  get(todoId: string): Promise<TodoDetail>
  create(
    projectId: string | null,
    title: string,
    description: string,
    dueAt: string | null,
  ): Promise<TodoDetail>
  update(
    todoId: string,
    title: string,
    description: string,
    dueAt: string | null,
  ): Promise<TodoDetail>
  setStatus(todoId: string, status: TodoStatus): Promise<TodoDetail>
  linkDoc(todoId: string, projectId: string, relativePath: string): Promise<TodoDetail>
  unlinkDoc(todoId: string, linkId: string): Promise<TodoDetail>
}

export function createTodoStore(): TodoStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      list: (projectId) => invoke<TodoSummary[]>("todos_list", { projectId }),
      get: (todoId) => invoke<TodoDetail>("todo_get", { todoId }),
      create: (projectId, title, description, dueAt) =>
        invoke<TodoDetail>("todo_create", { projectId, title, description, dueAt }),
      update: (todoId, title, description, dueAt) =>
        invoke<TodoDetail>("todo_update", { todoId, title, description, dueAt }),
      setStatus: (todoId, status) => invoke<TodoDetail>("todo_set_status", { todoId, status }),
      linkDoc: (todoId, projectId, relativePath) =>
        invoke<TodoDetail>("todo_link_doc", { todoId, projectId, relativePath }),
      unlinkDoc: (todoId, linkId) => invoke<TodoDetail>("todo_unlink_doc", { todoId, linkId }),
    }
  }

  const unavailable = () =>
    Promise.reject(new Error("Todos are only available in the Merlin desktop application"))
  return {
    kind: "browser-unavailable",
    list: unavailable,
    get: unavailable,
    create: unavailable,
    update: unavailable,
    setStatus: unavailable,
    linkDoc: unavailable,
    unlinkDoc: unavailable,
  }
}
