import { useEffect, useRef, useState } from "react"

import {
  ACTIVITY_EVENT_TYPE_LABELS,
  ACTIVITY_SOURCE_LABELS,
  shortCommitId,
  sortActivityEvents,
  type ActivityEvent,
  type ActivityRefreshResult,
} from "@/activity/model"
import type { ActivityStore } from "@/activity/store"
import { Button } from "@/components/ui/button"

interface ActivityPanelProps {
  store: ActivityStore
  projectId: string
  readOnly: boolean
}

type LoadState = "loading" | "ready" | "error"

function formatTimestamp(value: string): string {
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return "Time unavailable"
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed)
}

function refreshMessage(
  result: ActivityRefreshResult | null,
  failed: boolean,
  refreshing: boolean,
): { kind: "pending" | "warning" | "success" | "error"; message: string } | null {
  if (refreshing) return { kind: "pending", message: "Refreshing activity" }
  if (failed) {
    return {
      kind: "error",
      message: "Activity refresh failed. Previously imported events are preserved.",
    }
  }
  if (!result) return null
  if (result.gitStatus === "no_repository") {
    return {
      kind: "warning",
      message:
        "No repository is connected. Git activity is unavailable; previously imported events are preserved.",
    }
  }
  if (result.gitStatus === "unavailable") {
    return {
      kind: "warning",
      message:
        "Git activity is unavailable. Previously imported events are preserved; no new commits were fabricated.",
    }
  }
  if (result.importedCount > 0) {
    return {
      kind: "success",
      message: `Imported ${result.importedCount} new Git ${
        result.importedCount === 1 ? "commit" : "commits"
      }.`,
    }
  }
  return { kind: "success", message: "No new Git commits." }
}

export function ActivityPanel({ store, projectId, readOnly }: ActivityPanelProps) {
  const [events, setEvents] = useState<ActivityEvent[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [refreshResult, setRefreshResult] = useState<ActivityRefreshResult | null>(null)
  const [refreshFailed, setRefreshFailed] = useState(false)
  const [refreshing, setRefreshing] = useState(false)
  const autoRefreshed = useRef(new Set<string>())

  useEffect(() => {
    let active = true
    setEvents(null)
    setLoadState("loading")
    setRefreshResult(null)
    setRefreshFailed(false)
    setRefreshing(false)

    async function load() {
      if (store.kind !== "native") {
        if (active) setLoadState("error")
        return
      }
      if (!readOnly && !autoRefreshed.current.has(projectId)) {
        autoRefreshed.current.add(projectId)
        if (active) setRefreshing(true)
        try {
          const result = await store.refresh(projectId)
          if (active) setRefreshResult(result)
        } catch {
          if (active) setRefreshFailed(true)
        } finally {
          if (active) setRefreshing(false)
        }
      }
      try {
        const list = await store.list(projectId)
        if (active) {
          setEvents(list)
          setLoadState("ready")
        }
      } catch {
        if (active) setLoadState("error")
      }
    }

    void load()
    return () => {
      active = false
    }
  }, [store, projectId, readOnly])

  async function handleRefresh() {
    setRefreshing(true)
    setRefreshFailed(false)
    setRefreshResult(null)
    try {
      setRefreshResult(await store.refresh(projectId))
    } catch {
      setRefreshFailed(true)
    }
    try {
      setEvents(await store.list(projectId))
      setLoadState("ready")
    } catch {
      setLoadState("error")
    }
    setRefreshing(false)
  }

  if (store.kind !== "native") {
    return (
      <p className="merlin-status" data-kind="error" role="alert">
        Activity is only available in the Merlin desktop application.
      </p>
    )
  }

  const status = refreshMessage(refreshResult, refreshFailed, refreshing)
  const ordered = events ? sortActivityEvents(events) : null
  const firstCommitAt = readOnly ? null : (refreshResult?.firstCommitAt ?? null)

  return (
    <section className="merlin-activity-panel" aria-label="Activity events">
      <div className="merlin-activity-toolbar">
        {status ? (
          <p className="merlin-status merlin-activity-status" data-kind={status.kind} role="status">
            {status.message}
          </p>
        ) : (
          <span />
        )}
        {readOnly ? null : (
          <Button
            type="button"
            size="sm"
            variant="outline"
            aria-label="Refresh activity"
            onClick={() => void handleRefresh()}
            disabled={refreshing}
          >
            Refresh
          </Button>
        )}
      </div>

      <p className="merlin-activity-first-commit">
        <span>Earliest Git commit</span>{" "}
        {firstCommitAt ? (
          <time dateTime={firstCommitAt}>{formatTimestamp(firstCommitAt)}</time>
        ) : (
          <span>
            {readOnly
              ? "unavailable in this archived read-only view"
              : refreshing
                ? "loading"
                : "unavailable"}
          </span>
        )}
      </p>

      {readOnly ? (
        <p className="merlin-metadata">
          This project is archived. Activity stays visible and read-only; no Git import runs until
          the project is restored.
        </p>
      ) : null}

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading activity
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Activity could not be loaded.
        </p>
      ) : ordered && ordered.length === 0 ? (
        <p className="merlin-metadata">No activity yet.</p>
      ) : (
        <ol className="merlin-activity-list" aria-label="Project activity events">
          {ordered?.map((event) => {
            const shortHash = shortCommitId(event.externalId)
            return (
              <li
                key={event.id}
                className="merlin-activity-event"
                data-source={event.source}
                data-event-type={event.eventType}
              >
                <div className="merlin-activity-event-header">
                  <span className="merlin-activity-source">
                    {ACTIVITY_SOURCE_LABELS[event.source]}
                  </span>
                  <span aria-hidden="true">·</span>
                  <span className="merlin-activity-type">
                    {ACTIVITY_EVENT_TYPE_LABELS[event.eventType]}
                  </span>
                  {shortHash ? <code className="merlin-activity-hash">{shortHash}</code> : null}
                </div>
                <p className="merlin-activity-summary">{event.summary}</p>
                <time className="merlin-activity-time" dateTime={event.occurredAt}>
                  {formatTimestamp(event.occurredAt)}
                </time>
              </li>
            )
          })}
        </ol>
      )}

      {firstCommitAt === null && refreshResult ? (
        <p className="merlin-metadata">
          Git did not report a complete earliest commit history, so Merlin does not claim one.
        </p>
      ) : null}
    </section>
  )
}
