export type TodoStatus = "todo" | "in_progress" | "done"

export interface TodoSummary {
  id: string
  projectId: string | null
  title: string
  status: TodoStatus
  dueAt: string | null
  createdAt: string
  updatedAt: string
  completedAt: string | null
}

export interface TodoLink {
  id: string
  projectId: string
  projectName: string
  relativePath: string
  available: boolean
}

export interface TodoDetail extends TodoSummary {
  description: string
  links: TodoLink[]
}

export const TODO_STATUS_LABELS: Record<TodoStatus, string> = {
  todo: "To do",
  in_progress: "In progress",
  done: "Done",
}

export const TODO_STATUS_ORDER: TodoStatus[] = ["todo", "in_progress", "done"]

export interface TodoGroup {
  status: TodoStatus
  label: string
  todos: TodoSummary[]
}

function compareTodos(left: TodoSummary, right: TodoSummary): number {
  if (left.dueAt !== right.dueAt) {
    if (left.dueAt === null) return 1
    if (right.dueAt === null) return -1
    return left.dueAt < right.dueAt ? -1 : 1
  }
  if (left.createdAt !== right.createdAt) {
    return left.createdAt < right.createdAt ? -1 : 1
  }
  return left.id < right.id ? -1 : left.id > right.id ? 1 : 0
}

/**
 * One group per state, in the fixed To do / In progress / Done order. Within a
 * group, dated todos sort by due date, undated todos last, then by creation.
 */
export function groupTodos(todos: TodoSummary[]): TodoGroup[] {
  const sorted = [...todos].sort(compareTodos)
  return TODO_STATUS_ORDER.map((status) => ({
    status,
    label: TODO_STATUS_LABELS[status],
    todos: sorted.filter((todo) => todo.status === status),
  }))
}
