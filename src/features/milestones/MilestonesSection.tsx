import { useEffect, useMemo, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import {
  groupMilestones,
  MILESTONE_STATUS_LABELS,
  MILESTONE_STATUS_ORDER,
  milestoneDisplayTitle,
  milestoneTargetLabel,
  type MilestoneStatus,
  type MilestoneSummary,
} from "@/milestones/model"
import type { MilestoneStore } from "@/milestones/store"

interface MilestonesSectionProps {
  store: MilestoneStore
  projectId: string
  readOnly: boolean
  onChanged(): void
}

type LoadState = "loading" | "ready" | "error"
type FormMode = "create" | "edit" | null

export function MilestonesSection(props: MilestonesSectionProps) {
  if (props.store.kind === "browser-unavailable") {
    return (
      <section className="merlin-milestones" data-testid="milestones-panel">
        <h3 className="merlin-label">Milestones</h3>
        <p className="merlin-status" data-kind="warning" role="status">
          Milestones are only available in the Merlin desktop application. No browser storage is
          used.
        </p>
      </section>
    )
  }
  return <NativeMilestonesSection {...props} />
}

function NativeMilestonesSection({
  store,
  projectId,
  readOnly,
  onChanged,
}: MilestonesSectionProps) {
  const [milestones, setMilestones] = useState<MilestoneSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [reloadKey, setReloadKey] = useState(0)
  const [formMode, setFormMode] = useState<FormMode>(null)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [formTitle, setFormTitle] = useState("")
  const [formTargetDate, setFormTargetDate] = useState("")
  const [formDescription, setFormDescription] = useState("")
  const [formError, setFormError] = useState<string | null>(null)
  const [actionError, setActionError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const groups = useMemo(() => groupMilestones(milestones ?? []), [milestones])

  useEffect(() => {
    let active = true
    setLoadState("loading")
    setMilestones(null)
    store
      .list(projectId)
      .then((list) => {
        if (!active) return
        setMilestones(list)
        setLoadState("ready")
      })
      .catch(() => {
        if (active) setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [store, projectId, reloadKey])

  useEffect(() => {
    setFormMode(null)
    setEditingId(null)
    setActionError(null)
  }, [projectId])

  function refreshList() {
    setReloadKey((key) => key + 1)
  }

  function openCreateForm() {
    setFormMode("create")
    setEditingId(null)
    setFormTitle("")
    setFormTargetDate("")
    setFormDescription("")
    setFormError(null)
  }

  function openEditForm(milestone: MilestoneSummary) {
    setFormMode("edit")
    setEditingId(milestone.id)
    setFormTitle(milestone.title)
    setFormTargetDate(milestone.targetDate ?? "")
    setFormDescription(milestone.description)
    setFormError(null)
  }

  async function handleSaveForm() {
    setBusy(true)
    setFormError(null)
    setActionError(null)
    try {
      const targetDate = formTargetDate.trim() ? formTargetDate.trim() : null
      if (formMode === "create") {
        await store.create(projectId, formTitle, formDescription, targetDate)
      } else {
        await store.update(editingId ?? "", formTitle, formDescription, targetDate)
      }
      setFormMode(null)
      setEditingId(null)
      refreshList()
      onChanged()
    } catch {
      setFormError("Milestone could not be saved. Check the target date and try again.")
    } finally {
      setBusy(false)
    }
  }

  async function changeStatus(milestone: MilestoneSummary, status: MilestoneStatus) {
    if (milestone.status === status) return
    setBusy(true)
    setActionError(null)
    try {
      await store.setStatus(milestone.id, status)
      refreshList()
      onChanged()
    } catch {
      setActionError("Milestone status could not be updated.")
    } finally {
      setBusy(false)
    }
  }

  return (
    <section
      className="merlin-milestones"
      data-testid="milestones-panel"
      aria-labelledby="project-milestones-title"
    >
      <div className="merlin-milestones-header">
        <div>
          <h3 className="merlin-label" id="project-milestones-title">
            Milestones
          </h3>
          <p className="merlin-metadata">
            Optional title and target date. Upcoming, completed, and cancelled statuses are
            informational and never create Git activity.
          </p>
        </div>
        {!readOnly ? (
          <Button type="button" size="sm" onClick={openCreateForm}>
            New milestone
          </Button>
        ) : null}
      </div>

      {readOnly ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This project is archived. Milestones are read-only until the project is restored; nothing
          is deleted.
        </p>
      ) : null}
      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading milestones
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Milestones could not be loaded.
        </p>
      ) : milestones && milestones.length === 0 ? (
        <p className="merlin-metadata">
          {readOnly ? "No milestones are recorded for this project." : "No milestones yet."}
        </p>
      ) : (
        <div className="merlin-milestone-groups">
          {groups.map((group) =>
            group.milestones.length === 0 ? null : (
              <div className="merlin-milestone-group" key={group.status} data-status={group.status}>
                <h4 className="merlin-milestone-group-title">
                  {group.label}
                  <span className="merlin-milestone-count"> · {group.milestones.length}</span>
                </h4>
                <ul className="merlin-milestone-list" aria-label={`${group.label} milestones`}>
                  {group.milestones.map((milestone) => {
                    const displayTitle = milestoneDisplayTitle(milestone)
                    return (
                      <li
                        className="merlin-milestone-row"
                        key={milestone.id}
                        data-status={milestone.status}
                      >
                        <div className="merlin-milestone-summary">
                          <span className="merlin-milestone-title">{displayTitle}</span>
                          <span className="merlin-milestone-target">
                            {milestoneTargetLabel(milestone)}
                          </span>
                          <span className="merlin-milestone-status" data-status={milestone.status}>
                            {MILESTONE_STATUS_LABELS[milestone.status]}
                          </span>
                        </div>
                        {milestone.description ? (
                          <p className="merlin-milestone-description">{milestone.description}</p>
                        ) : null}
                        <div className="merlin-milestone-actions">
                          <select
                            className="merlin-select merlin-milestone-status-select"
                            aria-label={`Status for ${displayTitle}`}
                            value={milestone.status}
                            disabled={readOnly || busy}
                            onChange={(event) =>
                              void changeStatus(milestone, event.target.value as MilestoneStatus)
                            }
                          >
                            {MILESTONE_STATUS_ORDER.map((status) => (
                              <option key={status} value={status}>
                                {MILESTONE_STATUS_LABELS[status]}
                              </option>
                            ))}
                          </select>
                          {!readOnly ? (
                            <Button
                              type="button"
                              size="sm"
                              variant="ghost"
                              onClick={() => openEditForm(milestone)}
                              disabled={busy}
                              aria-label={`Edit ${displayTitle}`}
                            >
                              Edit
                            </Button>
                          ) : null}
                        </div>
                      </li>
                    )
                  })}
                </ul>
              </div>
            ),
          )}
        </div>
      )}

      <Dialog
        open={formMode !== null}
        onOpenChange={(open) => {
          if (!open) {
            setFormMode(null)
            setEditingId(null)
            setFormError(null)
          }
        }}
        title={formMode === "edit" ? "Edit milestone" : "New milestone"}
        description="Milestone titles and target dates are optional. Status changes are recorded only in Merlin."
        footer={
          <Button type="button" onClick={() => void handleSaveForm()} disabled={busy}>
            Save milestone
          </Button>
        }
      >
        <div>
          <Label htmlFor="milestone-form-title">Title (optional)</Label>
          <Input
            id="milestone-form-title"
            value={formTitle}
            onChange={(event) => setFormTitle(event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor="milestone-form-target">Target date (optional)</Label>
          <Input
            id="milestone-form-target"
            type="date"
            value={formTargetDate}
            onChange={(event) => setFormTargetDate(event.target.value)}
          />
        </div>
        <div>
          <Label htmlFor="milestone-form-description">Description</Label>
          <Textarea
            id="milestone-form-description"
            rows={4}
            value={formDescription}
            onChange={(event) => setFormDescription(event.target.value)}
          />
        </div>
        {formError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {formError}
          </p>
        ) : null}
      </Dialog>
    </section>
  )
}
