export type ActivitySource = "git" | "merlin"

export type ActivityEventType =
  | "git_commit"
  | "todo_completed"
  | "milestone_status_changed"
  | "document_changed"
  | "project_archived"
  | "project_restored"
  | "resource_allocated"

export type ActivityGitStatus = "available" | "unavailable" | "no_repository"

export interface ActivityEvent {
  id: string
  projectId: string
  source: ActivitySource
  eventType: ActivityEventType
  summary: string
  occurredAt: string
  externalId: string | null
  createdAt: string
  metadata: Record<string, unknown>
}

export interface ActivityRefreshResult {
  gitStatus: ActivityGitStatus
  importedCount: number
  firstCommitAt: string | null
}

export const ACTIVITY_SOURCE_LABELS: Record<ActivitySource, string> = {
  git: "Git",
  merlin: "Merlin",
}

export const ACTIVITY_EVENT_TYPE_LABELS: Record<ActivityEventType, string> = {
  git_commit: "Commit",
  todo_completed: "Todo completed",
  milestone_status_changed: "Milestone status changed",
  document_changed: "Document changed",
  project_archived: "Project archived",
  project_restored: "Project restored",
  resource_allocated: "Resource allocated",
}

/**
 * Mirrors the native ordering contract: occurred_at DESC, created_at DESC,
 * id DESC. Activity is never re-sorted by summary, source, or render order.
 */
export function sortActivityEvents(events: ActivityEvent[]): ActivityEvent[] {
  return [...events].sort((left, right) => {
    if (left.occurredAt !== right.occurredAt) return left.occurredAt < right.occurredAt ? 1 : -1
    if (left.createdAt !== right.createdAt) return left.createdAt < right.createdAt ? 1 : -1
    if (left.id !== right.id) return left.id < right.id ? 1 : -1
    return 0
  })
}

export function shortCommitId(externalId: string | null): string | null {
  return externalId ? externalId.slice(0, 7) : null
}
