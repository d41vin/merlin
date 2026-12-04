import { useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import type { ProjectResourceAllocationSummary } from "@/resources/model"
import {
  ACCOUNT_STATUS_LABELS,
  OWNERSHIP_STATUS_LABELS,
  RESOURCE_CATEGORY_LABELS,
  type ResourceSummary,
} from "@/resources/model"
import type { ResourceAllocationStore } from "@/resources/allocation-store"
import type { ResourceStore } from "@/resources/store"

type LoadState = "loading" | "ready" | "error" | "unavailable"

interface ProjectResourcesPanelProps {
  projectId: string
  projectName: string
  readOnly: boolean
  allocationStore: ResourceAllocationStore
  resourceStore: ResourceStore
  onOpenResource(resourceId: string): void
}

export function ProjectResourcesPanel({
  projectId,
  projectName,
  readOnly,
  allocationStore,
  resourceStore,
  onOpenResource,
}: ProjectResourcesPanelProps) {
  const [allocations, setAllocations] = useState<ProjectResourceAllocationSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [resources, setResources] = useState<ResourceSummary[] | null>(null)
  const [resourcesUnavailable, setResourcesUnavailable] = useState(false)
  const [selectedResourceId, setSelectedResourceId] = useState("")
  const [notes, setNotes] = useState("")
  const [busy, setBusy] = useState(false)
  const [statusMessage, setStatusMessage] = useState<string | null>(null)
  const [actionError, setActionError] = useState<string | null>(null)
  const selectRef = useRef<HTMLSelectElement | null>(null)

  useEffect(() => {
    setSelectedResourceId("")
    setNotes("")
    setStatusMessage(null)
    setActionError(null)
  }, [projectId])

  useEffect(() => {
    if (allocationStore.kind !== "native") {
      setAllocations(null)
      setLoadState("unavailable")
      return
    }
    let active = true
    setLoadState("loading")
    setAllocations(null)
    allocationStore
      .listProject(projectId)
      .then((list) => {
        if (!active) return
        setAllocations(list)
        setLoadState("ready")
      })
      .catch(() => {
        if (!active) return
        setAllocations(null)
        setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [allocationStore, projectId])

  useEffect(() => {
    if (resourceStore.kind !== "native") {
      setResources(null)
      setResourcesUnavailable(true)
      return
    }
    let active = true
    setResourcesUnavailable(false)
    resourceStore
      .list()
      .then((list) => {
        if (!active) return
        setResources(list)
        setResourcesUnavailable(false)
      })
      .catch(() => {
        if (!active) return
        setResources(null)
        setResourcesUnavailable(true)
      })
    return () => {
      active = false
    }
  }, [resourceStore])

  const allocatedIds = new Set((allocations ?? []).map((allocation) => allocation.resource.id))
  const allocatable = (resources ?? []).filter(
    (resource) => resource.ownership === "owned" && !allocatedIds.has(resource.id),
  )

  async function refreshAllocations() {
    const list = await allocationStore.listProject(projectId)
    setAllocations(list)
    setLoadState("ready")
  }

  async function handleAllocate() {
    if (!selectedResourceId) {
      setActionError("Choose an owned resource to allocate.")
      return
    }
    const chosen = allocatable.find((resource) => resource.id === selectedResourceId)
    if (!chosen) {
      setActionError("The selected resource is no longer available to allocate.")
      return
    }
    setBusy(true)
    setActionError(null)
    setStatusMessage(null)
    let created: ProjectResourceAllocationSummary
    try {
      created = await allocationStore.allocate(projectId, chosen.id, notes)
    } catch {
      setActionError(
        "Resource could not be allocated. Only owned, non-archived resources can be allocated to an active project.",
      )
      setBusy(false)
      return
    }
    setSelectedResourceId("")
    setNotes("")
    try {
      await refreshAllocations()
    } catch {
      setAllocations((current) => [...(current ?? []), created])
      setActionError(
        "The allocation was recorded, but the allocated resource list could not be refreshed.",
      )
    }
    setStatusMessage(
      `Allocated ${created.resource.name}. Allocation records no usage, balance, or consumption.`,
    )
    setBusy(false)
  }

  async function handleRemove(allocation: ProjectResourceAllocationSummary) {
    setBusy(true)
    setActionError(null)
    setStatusMessage(null)
    try {
      await allocationStore.unallocate(projectId, allocation.resource.id)
    } catch {
      setActionError("The allocation could not be removed. The resource and project were kept.")
      setBusy(false)
      return
    }
    try {
      await refreshAllocations()
    } catch {
      setActionError(
        "The allocation was removed, but the allocated resource list could not be refreshed.",
      )
    }
    setStatusMessage(
      `Removed the allocation for ${allocation.resource.name}. The resource, account, and project were kept.`,
    )
    setBusy(false)
    window.requestAnimationFrame(() => selectRef.current?.focus())
  }

  return (
    <div className="merlin-project-resources">
      {statusMessage ? (
        <p className="merlin-status" data-kind="success" role="status">
          {statusMessage}
        </p>
      ) : null}
      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading allocated resources
        </p>
      ) : loadState === "unavailable" ? (
        <p className="merlin-reading">
          Resource allocation is only available in the Merlin desktop application. No allocations,
          accounts, usage, or balances are shown.
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Allocated resources could not be loaded.
        </p>
      ) : allocations && allocations.length === 0 ? (
        <p className="merlin-reading">
          No resources are allocated to this project. Allocation links a resource to the project; it
          records no usage, balance, or consumption.
        </p>
      ) : (
        <ul className="merlin-project-resource-list" aria-label="Allocated resources">
          {(allocations ?? []).map((allocation) => (
            <li className="merlin-project-resource" key={allocation.id}>
              <div className="merlin-project-resource-main">
                <Button
                  type="button"
                  variant="link"
                  className="merlin-resource-name"
                  aria-label={`Open resource details for ${allocation.resource.name}`}
                  onClick={() => onOpenResource(allocation.resource.id)}
                >
                  {allocation.resource.name}
                </Button>
                <span className="merlin-resource-badge" data-kind="category">
                  {RESOURCE_CATEGORY_LABELS[allocation.resource.category]}
                </span>
                <span
                  className="merlin-resource-badge"
                  data-kind="ownership"
                  data-value={allocation.resource.ownership}
                >
                  {OWNERSHIP_STATUS_LABELS[allocation.resource.ownership]}
                </span>
              </div>
              <p className="merlin-metadata">
                Allocated {allocation.allocatedAt}
                {allocation.notes ? ` · ${allocation.notes}` : ""}
              </p>
              {allocation.accounts.length === 0 ? (
                <p className="merlin-metadata">No accounts recorded for this resource.</p>
              ) : (
                <div>
                  <h4 className="merlin-label">Accounts</h4>
                  <ul
                    className="merlin-project-resource-accounts"
                    aria-label={`Accounts for ${allocation.resource.name}`}
                  >
                    {allocation.accounts.map((account) => (
                      <li key={account.id}>
                        {account.label} · {ACCOUNT_STATUS_LABELS[account.status]}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              {readOnly ? null : (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  aria-label={`Remove ${allocation.resource.name} allocation from ${projectName}`}
                  disabled={busy}
                  onClick={() => void handleRemove(allocation)}
                >
                  Remove allocation
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}

      {readOnly ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This project is archived. Allocations are read-only until it is restored; nothing is
          deleted.
        </p>
      ) : (
        <form
          className="merlin-project-resource-allocation-form"
          aria-label="Allocate a resource"
          onSubmit={(event) => {
            event.preventDefault()
            void handleAllocate()
          }}
        >
          <h4 className="merlin-label">Allocate a resource</h4>
          <p className="merlin-metadata">
            Only owned, non-archived resources can be allocated. Allocation is not usage,
            consumption, readiness, or a balance.
          </p>
          {resourcesUnavailable ? (
            <p className="merlin-status" data-kind="warning" role="status">
              Owned resources could not be loaded, so no new resource can be allocated here.
            </p>
          ) : resources === null ? (
            <p className="merlin-status" data-kind="pending" role="status">
              Loading owned resources
            </p>
          ) : allocatable.length === 0 ? (
            <p className="merlin-reading">
              No owned resources are available to allocate. Claim a potential resource or create an
              owned resource on the Resources page.
            </p>
          ) : (
            <div>
              <Label htmlFor="project-resource-allocation">Resource</Label>
              <select
                id="project-resource-allocation"
                ref={selectRef}
                className="merlin-select"
                value={selectedResourceId}
                onChange={(event) => setSelectedResourceId(event.target.value)}
              >
                <option value="">Choose a resource</option>
                {allocatable.map((resource) => (
                  <option key={resource.id} value={resource.id}>
                    {resource.name}
                  </option>
                ))}
              </select>
            </div>
          )}
          <div>
            <Label htmlFor="project-resource-allocation-notes">Allocation notes (optional)</Label>
            <Textarea
              id="project-resource-allocation-notes"
              rows={2}
              value={notes}
              onChange={(event) => setNotes(event.target.value)}
            />
          </div>
          <div>
            <Button type="submit" disabled={busy || !selectedResourceId || resourcesUnavailable}>
              Allocate resource
            </Button>
          </div>
        </form>
      )}
    </div>
  )
}
