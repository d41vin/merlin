import { useEffect, useMemo, useRef, useState, type RefObject } from "react"

import { PageHeader } from "@/components/shell/PageHeader"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import { AccountsSection, ResourceAccountsPreview } from "@/features/resources/AccountsSection"
import { AllowancesSection } from "@/features/resources/AllowancesSection"
import type { ApiKeyActions } from "@/features/resources/ApiKeysSection"
import {
  ModelCreateDialog,
  ModelsSection,
  type ModelActions,
} from "@/features/resources/ModelsSection"
import { ResourceAttachmentsSection } from "@/features/resources/ResourceAttachmentsSection"
import { ResourceLaunchActionsSection } from "@/features/resources/ResourceLaunchActionsSection"
import type { LaunchActionInput } from "@/launch-actions/model"
import { filterResources, resourceCategoryCounts } from "@/resources/list"
import {
  ALLOWANCE_STATUS_FILTERS,
  ALLOWANCE_STATUS_FILTER_LABELS,
  ALLOWANCE_STATUS_LABELS,
  ACCOUNT_STATUS_LABELS,
  OWNERSHIP_STATUSES,
  OWNERSHIP_STATUS_LABELS,
  READINESS_LABELS,
  READINESS_STATES,
  RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION,
  RESOURCE_CATEGORIES,
  RESOURCE_CATEGORY_LABELS,
  RESOURCE_HISTORY_EVENT_LABELS,
  TRASH_ENTRY_KIND_LABELS,
  type AccountStatus,
  type AllowanceCreateInput,
  type AllowanceStatus,
  type AllowanceUpdateInput,
  type AllowanceVerifyInput,
  type ApiKeyCreateInput,
  type ModelAssociationCreateInput,
  type ModelAssociationUpdateInput,
  type OwnershipStatus,
  type PurgeCounts,
  type ResourceAccountCreateInput,
  type ResourceAccountUpdateInput,
  type ResourceCategory,
  type ResourceAllowanceListSummary,
  type ResourceCreateInput,
  type ResourceDetail,
  type ResourceListQuery,
  type ResourceModelCreateInput,
  type ResourceModelUpdateInput,
  type ResourceSummary,
  type ResourceTrashEntry,
  type ResourceUpdateInput,
  type UsageRecordCreateInput,
} from "@/resources/model"
import { createResourceStore, type ResourceStore } from "@/resources/store"

type LoadState = "loading" | "ready" | "error"
type DetailState = "idle" | "loading" | "ready" | "error"

interface AccountActions {
  onCreate: (input: ResourceAccountCreateInput) => Promise<void>
  onUpdate: (accountId: string, input: ResourceAccountUpdateInput) => Promise<void>
  onStatus: (accountId: string, status: AccountStatus) => Promise<void>
}

interface AllowanceActions {
  onCreate: (input: AllowanceCreateInput) => Promise<void>
  onUpdate: (allowanceId: string, input: AllowanceUpdateInput) => Promise<void>
  onStatus: (allowanceId: string, status: AllowanceCreateInput["status"]) => Promise<void>
  onRecordUsage: (allowanceId: string, input: UsageRecordCreateInput) => Promise<void>
  onVerify: (allowanceId: string, input: AllowanceVerifyInput) => Promise<void>
  onTrash: (allowanceId: string) => Promise<void>
}

interface LaunchActionActions {
  onCreate: (input: LaunchActionInput) => Promise<void>
  onUpdate: (actionId: string, input: LaunchActionInput) => Promise<void>
  onSetEnabled: (actionId: string, enabled: boolean) => Promise<void>
  onDelete: (actionId: string) => Promise<void>
  onExecute: (actionId: string) => Promise<void>
}

const PAGE_DESCRIPTION =
  "Track products and services by fixed category, ownership, accounts, and allowances. Readiness is derived from real route, account, and allowance data and is never stored."

export function ResourcesPage({
  store,
  requestedResourceId,
  requestedCreateIntent = false,
  onCreateIntentHandled,
}: {
  store?: ResourceStore
  requestedResourceId?: string | null
  requestedCreateIntent?: boolean
  onCreateIntentHandled?: () => void
} = {}) {
  const [resourceStore] = useState(() => store ?? createResourceStore())
  if (resourceStore.kind === "browser-unavailable") {
    return (
      <div className="merlin-shell-page merlin-resources-page">
        <PageHeader title="Resources" description={PAGE_DESCRIPTION} />
        <section className="merlin-surface" aria-label="Resources unavailable in the browser">
          <h2 className="merlin-section-title">Desktop only</h2>
          <p className="merlin-reading">{RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION}</p>
        </section>
      </div>
    )
  }
  return (
    <NativeResourcesPage
      store={resourceStore}
      requestedResourceId={requestedResourceId}
      requestedCreateIntent={requestedCreateIntent}
      onCreateIntentHandled={onCreateIntentHandled}
    />
  )
}

function NativeResourcesPage({
  store,
  requestedResourceId,
  requestedCreateIntent,
  onCreateIntentHandled,
}: {
  store: ResourceStore
  requestedResourceId?: string | null
  requestedCreateIntent: boolean
  onCreateIntentHandled?: () => void
}) {
  const [resources, setResources] = useState<ResourceSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [listReloadKey, setListReloadKey] = useState(0)
  const [search, setSearch] = useState("")
  const [categoryFilter, setCategoryFilter] = useState<ResourceCategory | "all">("all")
  const [ownershipFilter, setOwnershipFilter] = useState<OwnershipStatus | "all">("all")
  const [readinessFilter, setReadinessFilter] = useState<ResourceListQuery["readiness"]>("all")
  const [allowanceFilter, setAllowanceFilter] =
    useState<ResourceListQuery["allowanceStatus"]>("all")
  const [expanded, setExpanded] = useState<string[]>([])
  const [selectedId, setSelectedId] = useState<string | null>(requestedResourceId ?? null)
  const [detail, setDetail] = useState<ResourceDetail | null>(null)
  const [detailState, setDetailState] = useState<DetailState>("idle")
  const [statusMessage, setStatusMessage] = useState<string | null>(null)
  const [actionError, setActionError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [trash, setTrash] = useState<ResourceTrashEntry[] | null>(null)
  const [trashState, setTrashState] = useState<LoadState>("loading")
  const [trashReloadKey, setTrashReloadKey] = useState(0)

  const [createOpen, setCreateOpen] = useState(false)
  const [newName, setNewName] = useState("")
  const [newDescription, setNewDescription] = useState("")
  const [newCategory, setNewCategory] = useState<ResourceCategory>("ai_coding")
  const [newOwnership, setNewOwnership] =
    useState<Exclude<OwnershipStatus, "archived">>("potential")
  const [newProductInfo, setNewProductInfo] = useState("")
  const [newSourceUrl, setNewSourceUrl] = useState("")
  const [createError, setCreateError] = useState<string | null>(null)
  const [duplicate, setDuplicate] = useState<ResourceSummary | null>(null)

  const [editName, setEditName] = useState("")
  const [editDescription, setEditDescription] = useState("")
  const [editCategory, setEditCategory] = useState<ResourceCategory>("ai_coding")
  const [editProductInfo, setEditProductInfo] = useState("")
  const [editSourceUrl, setEditSourceUrl] = useState("")
  const [editError, setEditError] = useState<string | null>(null)

  const [referenceLabel, setReferenceLabel] = useState("")
  const [referenceUrl, setReferenceUrl] = useState("")
  const [referenceError, setReferenceError] = useState<string | null>(null)

  const rowButtons = useRef(new Map<string, HTMLButtonElement>())
  const detailRegion = useRef<HTMLElement | null>(null)
  const statusRegion = useRef<HTMLParagraphElement | null>(null)
  const focusStatusOnUpdate = useRef(false)
  const focusDetailOnReady = useRef(false)
  const draftResourceId = useRef<string | null>(null)

  useEffect(() => {
    if (!requestedCreateIntent) return
    setCreateOpen(true)
    onCreateIntentHandled?.()
  }, [requestedCreateIntent, onCreateIntentHandled])

  useEffect(() => {
    if (focusStatusOnUpdate.current) {
      focusStatusOnUpdate.current = false
      statusRegion.current?.focus()
    }
  }, [statusMessage])

  function announce(message: string) {
    focusStatusOnUpdate.current = true
    setStatusMessage(message)
  }

  const listQuery = useMemo<ResourceListQuery>(
    () => ({
      search,
      category: categoryFilter,
      ownership: ownershipFilter,
      readiness: readinessFilter,
      allowanceStatus: allowanceFilter,
    }),
    [search, categoryFilter, ownershipFilter, readinessFilter, allowanceFilter],
  )
  const visibleResources = useMemo(
    () => filterResources(resources ?? [], listQuery),
    [resources, listQuery],
  )
  const categoryCounts = useMemo(
    () => resourceCategoryCounts(resources ?? [], listQuery),
    [resources, listQuery],
  )

  useEffect(() => {
    if (!requestedResourceId) {
      setSelectedId(null)
      return
    }
    focusDetailOnReady.current = true
    setStatusMessage(null)
    setActionError(null)
    setSelectedId(requestedResourceId)
  }, [requestedResourceId])

  useEffect(() => {
    let active = true
    setLoadState("loading")
    const filters: { ownership?: OwnershipStatus } | undefined =
      ownershipFilter === "archived" ? { ownership: "archived" } : undefined
    store
      .list(filters)
      .then((list) => {
        if (!active) return
        setResources(list)
        setLoadState("ready")
      })
      .catch(() => {
        if (!active) return
        setResources(null)
        setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [store, listReloadKey, ownershipFilter])

  useEffect(() => {
    let active = true
    setTrashState("loading")
    store
      .listTrash()
      .then((entries) => {
        if (!active) return
        setTrash(entries)
        setTrashState("ready")
      })
      .catch(() => {
        if (!active) return
        setTrash(null)
        setTrashState("error")
      })
    return () => {
      active = false
    }
  }, [store, trashReloadKey])

  useEffect(() => {
    if (!selectedId) {
      setDetail(null)
      setDetailState("idle")
      return
    }
    let active = true
    setDetailState("loading")
    setDetail(null)
    store
      .get(selectedId)
      .then((loaded) => {
        if (!active) return
        setDetail(loaded)
        setDetailState("ready")
      })
      .catch(() => {
        if (!active) return
        setDetailState("error")
      })
    return () => {
      active = false
    }
  }, [store, selectedId])

  useEffect(() => {
    if (!detail) return
    if (draftResourceId.current === detail.resource.id) return
    draftResourceId.current = detail.resource.id
    setEditName(detail.resource.name)
    setEditDescription(detail.resource.description)
    setEditCategory(detail.resource.category)
    setEditProductInfo(detail.resource.productInfo)
    setEditSourceUrl(detail.resource.sourceUrl ?? "")
    setEditError(null)
    setReferenceLabel("")
    setReferenceUrl("")
    setReferenceError(null)
  }, [detail])

  useEffect(() => {
    if (detailState !== "ready" || !focusDetailOnReady.current) return
    focusDetailOnReady.current = false
    window.requestAnimationFrame(() => detailRegion.current?.focus())
  }, [detailState])

  function openResource(resourceId: string) {
    focusDetailOnReady.current = true
    setStatusMessage(null)
    setActionError(null)
    setSelectedId(resourceId)
  }

  function closeDetail() {
    const previousId = selectedId
    setSelectedId(null)
    setStatusMessage(null)
    setActionError(null)
    window.requestAnimationFrame(() => {
      if (previousId) rowButtons.current.get(previousId)?.focus()
    })
  }

  function reloadList() {
    setListReloadKey((key) => key + 1)
  }

  function reloadTrash() {
    setTrashReloadKey((key) => key + 1)
  }

  function resetCreateForm() {
    setNewName("")
    setNewDescription("")
    setNewCategory("ai_coding")
    setNewOwnership("potential")
    setNewProductInfo("")
    setNewSourceUrl("")
    setCreateError(null)
    setDuplicate(null)
  }

  function changeCreateField(update: () => void) {
    setDuplicate(null)
    setCreateError(null)
    update()
  }

  async function handleCreate() {
    if (!newName.trim()) {
      setCreateError("Enter a resource name.")
      return
    }
    const sourceUrl = newSourceUrl.trim()
    if (sourceUrl && !looksLikeHttpsUrl(sourceUrl)) {
      setCreateError("Enter a valid HTTPS source URL, or leave it empty.")
      return
    }
    const input: ResourceCreateInput = {
      name: newName,
      description: newDescription,
      category: newCategory,
      ownership: newOwnership,
      productInfo: newProductInfo,
      sourceUrl: sourceUrl || null,
    }
    setBusy(true)
    setCreateError(null)
    setStatusMessage(null)
    setActionError(null)
    try {
      const result = await store.create(input)
      if (result.outcome === "existing") {
        setDuplicate(result.resource)
        return
      }
      setCreateOpen(false)
      resetCreateForm()
      reloadList()
      openResource(result.resource.id)
      setStatusMessage("Resource created.")
    } catch {
      setCreateError("Resource could not be created. Check the name, category, and URL.")
    } finally {
      setBusy(false)
    }
  }

  function openDuplicate() {
    if (!duplicate) return
    const existingName = duplicate.name
    setCreateOpen(false)
    resetCreateForm()
    reloadList()
    openResource(duplicate.id)
    setStatusMessage(
      `Opened the existing resource ${existingName} instead of creating a duplicate.`,
    )
  }

  async function handleUpdate() {
    if (!detail) return
    if (!editName.trim()) {
      setEditError("Enter a resource name.")
      return
    }
    const sourceUrl = editSourceUrl.trim()
    if (sourceUrl && !looksLikeHttpsUrl(sourceUrl)) {
      setEditError("Enter a valid HTTPS source URL, or leave it empty.")
      return
    }
    const input: ResourceUpdateInput = {
      name: editName,
      description: editDescription,
      category: editCategory,
      productInfo: editProductInfo,
      sourceUrl: sourceUrl || null,
    }
    setBusy(true)
    setEditError(null)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.update(detail.resource.id, input)
      const refreshed = await store.get(detail.resource.id)
      setDetail(refreshed)
      reloadList()
      setStatusMessage("Resource updated.")
    } catch {
      setEditError("Resource could not be updated. Check the name, category, and URL.")
    } finally {
      setBusy(false)
    }
  }

  async function handleClaim() {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.claim(detail.resource.id)
      const refreshed = await store.get(detail.resource.id)
      setDetail(refreshed)
      reloadList()
      setStatusMessage("Resource claimed. Ownership is now Owned.")
    } catch {
      setActionError("Resource could not be claimed.")
    } finally {
      setBusy(false)
    }
  }

  async function handleArchiveResource(reason: string) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.archiveResource(detail.resource.id, reason.trim() || null)
      const refreshed = await store.get(detail.resource.id)
      setDetail(refreshed)
      reloadList()
      reloadTrash()
      announce(
        "Resource archived and moved to Trash. Accounts, allowances, usage records, API key metadata, models, references, allocations, and history were retained.",
      )
    } catch {
      setActionError("Resource could not be archived.")
      throw new Error("archive failed")
    } finally {
      setBusy(false)
    }
  }

  async function handleRestoreResource() {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      const restored = await store.restoreResource(detail.resource.id)
      const refreshed = await store.get(detail.resource.id)
      setDetail(refreshed)
      reloadList()
      reloadTrash()
      announce(`Resource restored to ${OWNERSHIP_STATUS_LABELS[restored.ownership]}.`)
    } catch {
      setActionError("Resource could not be restored.")
    } finally {
      setBusy(false)
    }
  }

  async function handleAddReference() {
    if (!detail) return
    if (!referenceLabel.trim()) {
      setReferenceError("Enter a reference label.")
      return
    }
    if (!looksLikeHttpsUrl(referenceUrl.trim())) {
      setReferenceError("Enter a valid HTTPS reference URL.")
      return
    }
    setBusy(true)
    setReferenceError(null)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.addReference(detail.resource.id, referenceLabel, referenceUrl)
      const refreshed = await store.get(detail.resource.id)
      setDetail(refreshed)
      setReferenceLabel("")
      setReferenceUrl("")
      setStatusMessage("Reference added.")
    } catch {
      setReferenceError("Reference could not be added. Check the label and HTTPS URL.")
    } finally {
      setBusy(false)
    }
  }

  async function handleRemoveReference(referenceId: string) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.removeReference(detail.resource.id, referenceId)
      const refreshed = await store.get(detail.resource.id)
      setDetail(refreshed)
      setStatusMessage("Reference removed.")
    } catch {
      setActionError("Reference could not be removed.")
    } finally {
      setBusy(false)
    }
  }

  async function handleCreateLaunchAction(input: LaunchActionInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.createLaunchAction(detail.resource.id, input)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateLaunchAction(actionId: string, input: LaunchActionInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.updateLaunchAction(actionId, input)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleSetLaunchActionEnabled(actionId: string, enabled: boolean) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.setLaunchActionEnabled(actionId, enabled)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleDeleteLaunchAction(actionId: string) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.deleteLaunchAction(actionId)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleExecuteLaunchAction(actionId: string) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.executeLaunchAction(actionId)
      reloadList()
    } finally {
      setBusy(false)
    }
  }

  async function refreshSelectedResource() {
    if (!selectedId) return
    const refreshed = await store.get(selectedId)
    setDetail(refreshed)
    reloadList()
    reloadTrash()
  }

  async function handleCreateAccount(input: ResourceAccountCreateInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.createAccount(detail.resource.id, input)
      await refreshSelectedResource()
      setStatusMessage("Account created.")
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateAccount(accountId: string, input: ResourceAccountUpdateInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.updateAccount(detail.resource.id, accountId, input)
      await refreshSelectedResource()
      setStatusMessage("Account updated.")
    } finally {
      setBusy(false)
    }
  }

  async function handleAccountStatus(accountId: string, status: AccountStatus) {
    if (!detail) return
    const previous = detail.accounts.find((account) => account.id === accountId)
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      const updated = await store.setAccountStatus(detail.resource.id, accountId, status)
      await refreshSelectedResource()
      if (status === "archived") {
        announce(
          "Account archived and moved to Trash. Its allowances, usage records, and API key metadata were retained.",
        )
      } else if (previous?.status === "archived") {
        announce(`Account restored to ${ACCOUNT_STATUS_LABELS[updated.status]}.`)
      } else {
        setStatusMessage(`Account status changed to ${ACCOUNT_STATUS_LABELS[updated.status]}.`)
      }
    } catch {
      setActionError("Account status could not be changed.")
    } finally {
      setBusy(false)
    }
  }

  async function handleCreateAllowance(input: AllowanceCreateInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.createAllowance(detail.resource.id, input)
      await refreshSelectedResource()
      setStatusMessage("Allowance created.")
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateAllowance(allowanceId: string, input: AllowanceUpdateInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.updateAllowance(detail.resource.id, allowanceId, input)
      await refreshSelectedResource()
      setStatusMessage("Allowance updated.")
    } finally {
      setBusy(false)
    }
  }

  async function handleAllowanceStatus(
    allowanceId: string,
    status: AllowanceCreateInput["status"],
  ) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.setAllowanceStatus(detail.resource.id, allowanceId, status)
      await refreshSelectedResource()
      setStatusMessage(`Allowance status changed to ${status}.`)
    } finally {
      setBusy(false)
    }
  }

  async function handleRecordUsage(allowanceId: string, input: UsageRecordCreateInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.createUsage(detail.resource.id, allowanceId, input)
      await refreshSelectedResource()
      setStatusMessage("Manual usage recorded. The allowance is still not provider-verified.")
    } finally {
      setBusy(false)
    }
  }

  async function handleVerifyAllowance(allowanceId: string, input: AllowanceVerifyInput) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.verifyAllowance(detail.resource.id, allowanceId, input)
      await refreshSelectedResource()
      setStatusMessage("Verification recorded from your explicit action.")
    } finally {
      setBusy(false)
    }
  }

  async function handleTrashAllowance(allowanceId: string) {
    if (!detail) return
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.trashAllowance(detail.resource.id, allowanceId, null)
      await refreshSelectedResource()
      announce("Allowance moved to Trash. Its source values and usage records were retained.")
    } finally {
      setBusy(false)
    }
  }

  async function handleCreateApiKey(accountId: string, input: ApiKeyCreateInput) {
    if (!detail) return
    setBusy(true)
    try {
      await store.createApiKey(detail.resource.id, accountId, input)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateApiKeyLabel(accountId: string, keyId: string, label: string) {
    if (!detail) return
    setBusy(true)
    try {
      await store.updateApiKeyLabel(detail.resource.id, accountId, keyId, label)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleArchiveApiKey(accountId: string, keyId: string) {
    if (!detail) return
    setBusy(true)
    try {
      await store.archiveApiKey(detail.resource.id, accountId, keyId)
      await refreshSelectedResource()
    } finally {
      setBusy(false)
    }
  }

  async function handleRevealApiKey(accountId: string, keyId: string) {
    if (!detail) throw new Error("resource detail is unavailable")
    return store.revealApiKey(detail.resource.id, accountId, keyId)
  }

  async function handleHideApiKey(accountId: string, keyId: string) {
    if (!detail) throw new Error("resource detail is unavailable")
    return store.hideApiKey(detail.resource.id, accountId, keyId)
  }

  async function handleCopyApiKey(accountId: string, keyId: string) {
    if (!detail) throw new Error("resource detail is unavailable")
    await store.copyApiKey(detail.resource.id, accountId, keyId)
  }

  async function handleCreateModel(input: ResourceModelCreateInput) {
    if (!detail) throw new Error("resource detail is unavailable")
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.createModel(detail.resource.id, input)
      await refreshSelectedResource()
      setStatusMessage("Model created.")
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateModel(modelId: string, input: ResourceModelUpdateInput) {
    if (!detail) throw new Error("resource detail is unavailable")
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.updateModel(detail.resource.id, modelId, input)
      await refreshSelectedResource()
      setStatusMessage("Model updated.")
    } finally {
      setBusy(false)
    }
  }

  async function handleSetModelActive(modelId: string, active: boolean) {
    if (!detail) throw new Error("resource detail is unavailable")
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.setModelActive(detail.resource.id, modelId, active)
      await refreshSelectedResource()
      setStatusMessage(active ? "Model marked active." : "Model marked inactive.")
    } finally {
      setBusy(false)
    }
  }

  async function handleAddModelAssociation(modelId: string, input: ModelAssociationCreateInput) {
    if (!detail) throw new Error("resource detail is unavailable")
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      const result = await store.addModelAssociation(detail.resource.id, modelId, input)
      await refreshSelectedResource()
      setStatusMessage(
        result.outcome === "existing"
          ? "That descriptive project association already exists."
          : "Descriptive project association added.",
      )
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateModelAssociation(
    modelId: string,
    associationId: string,
    input: ModelAssociationUpdateInput,
  ) {
    if (!detail) throw new Error("resource detail is unavailable")
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.updateModelAssociation(detail.resource.id, modelId, associationId, input)
      await refreshSelectedResource()
      setStatusMessage("Descriptive project association updated.")
    } finally {
      setBusy(false)
    }
  }

  async function handleRemoveModelAssociation(modelId: string, associationId: string) {
    if (!detail) throw new Error("resource detail is unavailable")
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      await store.removeModelAssociation(detail.resource.id, modelId, associationId)
      await refreshSelectedResource()
      setStatusMessage("Descriptive project association removed.")
    } finally {
      setBusy(false)
    }
  }

  async function handleRestoreTrashEntry(entry: ResourceTrashEntry) {
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      if (entry.kind === "resource") {
        await store.restoreResource(entry.resourceId)
      } else if (entry.kind === "account") {
        await store.restoreAccount(entry.resourceId, entry.id)
      } else {
        await store.restoreAllowance(entry.resourceId, entry.id)
      }
      reloadList()
      reloadTrash()
      announce(`${entry.label} restored from Trash.`)
    } catch {
      setActionError(`${entry.label} could not be restored.`)
    } finally {
      setBusy(false)
    }
  }

  async function handlePurgeTrashEntry(entry: ResourceTrashEntry) {
    setBusy(true)
    setStatusMessage(null)
    setActionError(null)
    try {
      const result =
        entry.kind === "resource"
          ? await store.purgeResource(entry.resourceId, true)
          : entry.kind === "account"
            ? await store.purgeAccount(entry.resourceId, entry.id, true)
            : await store.purgeAllowance(entry.resourceId, entry.id, true)
      reloadList()
      reloadTrash()
      announce(purgeAnnouncement(entry, result.counts, result.externalLocations))
    } catch {
      setActionError(`${entry.label} could not be permanently deleted.`)
      throw new Error("purge failed")
    } finally {
      setBusy(false)
    }
  }

  function toggleExpanded(resourceId: string) {
    setExpanded((current) =>
      current.includes(resourceId)
        ? current.filter((id) => id !== resourceId)
        : [...current, resourceId],
    )
  }

  const filtersVisible = resources !== null && resources.length > 0

  const pageHeader = <PageHeader title="Resources" description={PAGE_DESCRIPTION} />

  if (selectedId) {
    return (
      <div className="merlin-shell-page merlin-resources-page">
        {pageHeader}
        <div className="merlin-resources-toolbar">
          <Button type="button" variant="outline" onClick={closeDetail}>
            Back to resources
          </Button>
          {detailState === "ready" && detail && detail.resource.ownership !== "archived" ? (
            <ModelCreateDialog
              resourceName={detail.resource.name}
              disabled={busy}
              onCreate={handleCreateModel}
            />
          ) : null}
          {detailState === "ready" && detail ? (
            detail.resource.ownership === "archived" ? (
              <Button
                type="button"
                variant="outline"
                onClick={() => void handleRestoreResource()}
                disabled={busy}
              >
                Restore resource
              </Button>
            ) : (
              <ArchiveResourceDialog
                resourceName={detail.resource.name}
                disabled={busy}
                onArchive={handleArchiveResource}
              />
            )
          ) : null}
        </div>
        {statusMessage ? (
          <p
            ref={statusRegion}
            tabIndex={-1}
            className="merlin-status"
            data-kind="success"
            role="status"
          >
            {statusMessage}
          </p>
        ) : null}
        {actionError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {actionError}
          </p>
        ) : null}
        {detailState === "loading" ? (
          <p className="merlin-status" data-kind="pending" role="status">
            Loading resource
          </p>
        ) : detailState === "error" ? (
          <p className="merlin-status" data-kind="error" role="alert">
            Resource could not be loaded.
          </p>
        ) : detail ? (
          <ResourceDetailView
            detail={detail}
            store={store}
            regionRef={detailRegion}
            busy={busy}
            editName={editName}
            editDescription={editDescription}
            editCategory={editCategory}
            editProductInfo={editProductInfo}
            editSourceUrl={editSourceUrl}
            editError={editError}
            referenceLabel={referenceLabel}
            referenceUrl={referenceUrl}
            referenceError={referenceError}
            accountActions={{
              onCreate: handleCreateAccount,
              onUpdate: handleUpdateAccount,
              onStatus: handleAccountStatus,
            }}
            apiKeyActions={{
              onCreate: handleCreateApiKey,
              onUpdateLabel: handleUpdateApiKeyLabel,
              onArchive: handleArchiveApiKey,
              onReveal: handleRevealApiKey,
              onHide: handleHideApiKey,
              onCopy: handleCopyApiKey,
            }}
            allowanceActions={{
              onCreate: handleCreateAllowance,
              onUpdate: handleUpdateAllowance,
              onStatus: handleAllowanceStatus,
              onRecordUsage: handleRecordUsage,
              onVerify: handleVerifyAllowance,
              onTrash: handleTrashAllowance,
            }}
            modelActions={{
              onUpdate: handleUpdateModel,
              onSetActive: handleSetModelActive,
              onAddAssociation: handleAddModelAssociation,
              onUpdateAssociation: handleUpdateModelAssociation,
              onRemoveAssociation: handleRemoveModelAssociation,
            }}
            launchActionActions={{
              onCreate: handleCreateLaunchAction,
              onUpdate: handleUpdateLaunchAction,
              onSetEnabled: handleSetLaunchActionEnabled,
              onDelete: handleDeleteLaunchAction,
              onExecute: handleExecuteLaunchAction,
            }}
            onEditName={setEditName}
            onEditDescription={setEditDescription}
            onEditCategory={setEditCategory}
            onEditProductInfo={setEditProductInfo}
            onEditSourceUrl={setEditSourceUrl}
            onSave={() => void handleUpdate()}
            onClaim={() => void handleClaim()}
            onReferenceLabel={setReferenceLabel}
            onReferenceUrl={setReferenceUrl}
            onAddReference={() => void handleAddReference()}
            onRemoveReference={(referenceId) => void handleRemoveReference(referenceId)}
          />
        ) : null}
      </div>
    )
  }

  return (
    <div className="merlin-shell-page merlin-resources-page">
      {pageHeader}
      <div className="merlin-resources-toolbar">
        <Dialog
          open={createOpen}
          onOpenChange={(open) => {
            setCreateOpen(open)
            if (!open) {
              resetCreateForm()
              onCreateIntentHandled?.()
            }
          }}
          trigger={<Button type="button">New resource</Button>}
          title="New resource"
          description="A resource is one canonical product or service. Access methods never create a second resource."
          footer={
            duplicate ? (
              <Button type="button" onClick={openDuplicate} disabled={busy}>
                Open existing resource
              </Button>
            ) : (
              <Button type="button" onClick={() => void handleCreate()} disabled={busy}>
                Create resource
              </Button>
            )
          }
        >
          <div>
            <Label htmlFor="new-resource-name">Name</Label>
            <Input
              id="new-resource-name"
              value={newName}
              onChange={(event) => changeCreateField(() => setNewName(event.target.value))}
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor="new-resource-category">Category</Label>
            <select
              id="new-resource-category"
              className="merlin-select"
              value={newCategory}
              onChange={(event) =>
                changeCreateField(() => setNewCategory(event.target.value as ResourceCategory))
              }
            >
              {RESOURCE_CATEGORIES.map((category) => (
                <option key={category} value={category}>
                  {RESOURCE_CATEGORY_LABELS[category]}
                </option>
              ))}
            </select>
          </div>
          <div>
            <Label htmlFor="new-resource-ownership">Ownership</Label>
            <select
              id="new-resource-ownership"
              className="merlin-select"
              value={newOwnership}
              onChange={(event) =>
                changeCreateField(() =>
                  setNewOwnership(event.target.value as Exclude<OwnershipStatus, "archived">),
                )
              }
            >
              <option value="potential">Potential</option>
              <option value="owned">Owned</option>
            </select>
            <p className="merlin-metadata" id="new-resource-ownership-help">
              Claiming later moves a potential resource to owned. The archive workflow is not
              available yet.
            </p>
          </div>
          <div>
            <Label htmlFor="new-resource-description">Description</Label>
            <Textarea
              id="new-resource-description"
              rows={3}
              value={newDescription}
              onChange={(event) => changeCreateField(() => setNewDescription(event.target.value))}
            />
          </div>
          <div>
            <Label htmlFor="new-resource-product-info">Product information</Label>
            <Textarea
              id="new-resource-product-info"
              rows={3}
              value={newProductInfo}
              onChange={(event) => changeCreateField(() => setNewProductInfo(event.target.value))}
            />
          </div>
          <div>
            <Label htmlFor="new-resource-source-url">Source URL (optional)</Label>
            <Input
              id="new-resource-source-url"
              value={newSourceUrl}
              onChange={(event) => changeCreateField(() => setNewSourceUrl(event.target.value))}
              placeholder="https://..."
              autoComplete="off"
            />
            <p className="merlin-metadata">
              HTTPS only. Merlin stores the link and never fetches it.
            </p>
          </div>
          {createError ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {createError}
            </p>
          ) : null}
          {duplicate ? (
            <p className="merlin-status" data-kind="warning" role="alert">
              A resource named {duplicate.name} already exists. Open it instead of creating a
              duplicate record.
            </p>
          ) : null}
        </Dialog>
      </div>

      {statusMessage ? (
        <p
          ref={statusRegion}
          tabIndex={-1}
          className="merlin-status"
          data-kind="success"
          role="status"
        >
          {statusMessage}
        </p>
      ) : null}
      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}

      <section className="merlin-surface" aria-label="Resource list">
        {loadState === "loading" ? (
          <p className="merlin-status" data-kind="pending" role="status">
            Loading resources
          </p>
        ) : loadState === "error" ? (
          <p className="merlin-status" data-kind="error" role="alert">
            Resources could not be loaded.
          </p>
        ) : resources && resources.length === 0 ? (
          <p className="merlin-reading">
            No resources yet. Create a resource to track a product or service.
          </p>
        ) : (
          <>
            {filtersVisible ? (
              <>
                <div className="merlin-resource-filters">
                  <div>
                    <Label htmlFor="resource-search">Search resources</Label>
                    <Input
                      id="resource-search"
                      type="search"
                      value={search}
                      onChange={(event) => setSearch(event.target.value)}
                      placeholder="Search by name, description, or product information"
                      autoComplete="off"
                    />
                  </div>
                  <div>
                    <Label htmlFor="resource-ownership-filter">Filter by ownership</Label>
                    <select
                      id="resource-ownership-filter"
                      className="merlin-select"
                      value={ownershipFilter}
                      onChange={(event) =>
                        setOwnershipFilter(event.target.value as OwnershipStatus | "all")
                      }
                    >
                      <option value="all">All ownership states</option>
                      {OWNERSHIP_STATUSES.map((ownership) => (
                        <option key={ownership} value={ownership}>
                          {OWNERSHIP_STATUS_LABELS[ownership]}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <Label htmlFor="resource-readiness-filter">Filter by readiness</Label>
                    <select
                      id="resource-readiness-filter"
                      className="merlin-select"
                      value={readinessFilter}
                      onChange={(event) =>
                        setReadinessFilter(event.target.value as ResourceListQuery["readiness"])
                      }
                    >
                      <option value="all">All readiness states</option>
                      {READINESS_STATES.map((readiness) => (
                        <option key={readiness} value={readiness}>
                          {READINESS_LABELS[readiness]}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <Label htmlFor="resource-allowance-filter">Filter by allowance status</Label>
                    <select
                      id="resource-allowance-filter"
                      className="merlin-select"
                      value={allowanceFilter}
                      onChange={(event) =>
                        setAllowanceFilter(
                          event.target.value as ResourceListQuery["allowanceStatus"],
                        )
                      }
                    >
                      <option value="all">All allowance states</option>
                      {ALLOWANCE_STATUS_FILTERS.map((status) => (
                        <option key={status} value={status}>
                          {ALLOWANCE_STATUS_FILTER_LABELS[status]}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
                <div
                  className="merlin-resource-category-filters"
                  role="group"
                  aria-label="Filter by category"
                >
                  <CategoryFilterButton
                    label="All resources"
                    count={categoryCounts.all}
                    active={categoryFilter === "all"}
                    onClick={() => setCategoryFilter("all")}
                  />
                  {RESOURCE_CATEGORIES.map((category) => (
                    <CategoryFilterButton
                      key={category}
                      label={RESOURCE_CATEGORY_LABELS[category]}
                      count={categoryCounts[category]}
                      active={categoryFilter === category}
                      onClick={() => setCategoryFilter(category)}
                    />
                  ))}
                </div>
              </>
            ) : null}

            {visibleResources.length === 0 ? (
              <p className="merlin-reading">No resources match the current search and filters.</p>
            ) : (
              <ul className="merlin-resource-list" aria-label="Resources">
                {visibleResources.map((resource) => {
                  const isExpanded = expanded.includes(resource.id)
                  const accountsPanelId = `resource-accounts-${resource.id}`
                  return (
                    <li
                      key={resource.id}
                      className="merlin-resource-row"
                      data-ownership={resource.ownership}
                      data-readiness={resource.readiness}
                    >
                      <div className="merlin-resource-row-main">
                        <Button
                          type="button"
                          variant="link"
                          className="merlin-resource-name"
                          aria-label={`Open ${resource.name}`}
                          ref={(element) => {
                            if (element) rowButtons.current.set(resource.id, element)
                            else rowButtons.current.delete(resource.id)
                          }}
                          onClick={() => openResource(resource.id)}
                        >
                          {resource.name}
                        </Button>
                        <span className="merlin-resource-badge" data-kind="category">
                          {RESOURCE_CATEGORY_LABELS[resource.category]}
                        </span>
                        <span
                          className="merlin-resource-badge"
                          data-kind="ownership"
                          data-value={resource.ownership}
                        >
                          {OWNERSHIP_STATUS_LABELS[resource.ownership]}
                        </span>
                        <span
                          className="merlin-resource-badge"
                          data-kind="readiness"
                          data-value={resource.readiness}
                        >
                          {READINESS_LABELS[resource.readiness]}
                        </span>
                        {resource.allowanceSummary ? (
                          <AllowanceBadges summary={resource.allowanceSummary} />
                        ) : null}
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          aria-expanded={isExpanded}
                          aria-controls={accountsPanelId}
                          aria-label={`${isExpanded ? "Hide" : "Show"} accounts for ${resource.name}`}
                          onClick={() => toggleExpanded(resource.id)}
                        >
                          Accounts
                        </Button>
                      </div>
                      {resource.description ? (
                        <p className="merlin-resource-description">{resource.description}</p>
                      ) : null}
                      {isExpanded ? (
                        <div
                          id={accountsPanelId}
                          className="merlin-resource-expansion"
                          role="region"
                          aria-label={`Accounts for ${resource.name}`}
                        >
                          <ResourceAccountsPreview
                            store={store}
                            resourceId={resource.id}
                            resourceName={resource.name}
                          />
                        </div>
                      ) : null}
                    </li>
                  )
                })}
              </ul>
            )}
          </>
        )}
      </section>

      <TrashSection
        entries={trash}
        state={trashState}
        busy={busy}
        onRestore={handleRestoreTrashEntry}
        onPurge={handlePurgeTrashEntry}
      />
    </div>
  )
}

function ArchiveResourceDialog({
  resourceName,
  disabled,
  onArchive,
}: {
  resourceName: string
  disabled: boolean
  onArchive: (reason: string) => Promise<void>
}) {
  const [open, setOpen] = useState(false)
  const [reason, setReason] = useState("")
  const [error, setError] = useState<string | null>(null)

  async function submit() {
    setError(null)
    try {
      await onArchive(reason)
      setOpen(false)
      setReason("")
    } catch {
      setError("Resource could not be archived.")
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        setOpen(nextOpen)
        if (!nextOpen) {
          setReason("")
          setError(null)
        }
      }}
      trigger={
        <Button type="button" variant="outline" disabled={disabled}>
          Archive resource
        </Button>
      }
      title={`Archive ${resourceName}?`}
      description="Archiving is reversible and deletes nothing. Every account, allowance, usage record, API key metadata row, model, reference, project allocation, and history event is retained. The resource moves to Trash and can be restored."
      footer={
        <Button type="button" size="sm" onClick={() => void submit()} disabled={disabled}>
          Archive resource
        </Button>
      }
    >
      <div>
        <Label htmlFor="resource-archive-reason">Archive reason (optional)</Label>
        <Textarea
          id="resource-archive-reason"
          rows={3}
          value={reason}
          onChange={(event) => setReason(event.target.value)}
        />
      </div>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
    </Dialog>
  )
}

function TrashSection({
  entries,
  state,
  busy,
  onRestore,
  onPurge,
}: {
  entries: ResourceTrashEntry[] | null
  state: LoadState
  busy: boolean
  onRestore: (entry: ResourceTrashEntry) => Promise<void>
  onPurge: (entry: ResourceTrashEntry) => Promise<void>
}) {
  const [purgeTarget, setPurgeTarget] = useState<ResourceTrashEntry | null>(null)
  const [purgeError, setPurgeError] = useState<string | null>(null)
  const triggerRefs = useRef(new Map<string, HTMLButtonElement>())

  const entryKey = (entry: ResourceTrashEntry) => `${entry.kind}:${entry.id}`

  function closePurge() {
    const previous = purgeTarget
    setPurgeTarget(null)
    setPurgeError(null)
    if (previous) {
      window.requestAnimationFrame(() => triggerRefs.current.get(entryKey(previous))?.focus())
    }
  }

  async function confirmPurge() {
    if (!purgeTarget) return
    setPurgeError(null)
    try {
      await onPurge(purgeTarget)
      setPurgeTarget(null)
    } catch {
      setPurgeError("This item could not be permanently deleted.")
    }
  }

  return (
    <section className="merlin-surface" aria-labelledby="resource-trash-title">
      <h3 className="merlin-section-title" id="resource-trash-title">
        Trash and retention
      </h3>
      <p className="merlin-metadata">
        Archived resources, archived accounts, and trashed allowances stay recoverable until you
        permanently delete them. Nothing is deleted automatically or on a timer. Permanent deletion
        is available only after the 30-day window, requires confirmation, and never removes projects
        or their activity.
      </p>
      {state === "loading" ? (
        <p className="merlin-status" data-kind="pending" aria-live="polite">
          Loading Trash
        </p>
      ) : state === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Trash could not be loaded.
        </p>
      ) : !entries || entries.length === 0 ? (
        <p className="merlin-reading">Trash is empty.</p>
      ) : (
        <ul className="merlin-trash-list" aria-label="Trash items">
          {entries.map((entry) => {
            const reasonId = `trash-reason-${entry.kind}-${entry.id}`
            const blockedReason =
              entry.blockedReason ??
              (!entry.purgeEligible
                ? `Permanent deletion is available after ${entry.purgeAfter}.`
                : null)
            return (
              <li className="merlin-trash-entry" key={entryKey(entry)}>
                <div className="merlin-trash-main">
                  <span className="merlin-resource-badge" data-kind="trash">
                    {TRASH_ENTRY_KIND_LABELS[entry.kind]}
                  </span>
                  <span className="merlin-trash-label">{entry.label}</span>
                  {entry.kind !== "resource" ? (
                    <span className="merlin-metadata">Resource: {entry.resourceName}</span>
                  ) : null}
                  <time dateTime={entry.trashedAt}>Moved to Trash {entry.trashedAt}</time>
                </div>
                <div className="merlin-trash-actions">
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    disabled={busy}
                    aria-label={`Restore ${entry.label} from Trash`}
                    onClick={() => void onRestore(entry)}
                  >
                    Restore
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={busy || !entry.purgeEligible || entry.blockedReason !== null}
                    aria-label={`Permanently delete ${entry.label}`}
                    aria-describedby={blockedReason ? reasonId : undefined}
                    ref={(element) => {
                      if (element) triggerRefs.current.set(entryKey(entry), element)
                      else triggerRefs.current.delete(entryKey(entry))
                    }}
                    onClick={() => {
                      setPurgeError(null)
                      setPurgeTarget(entry)
                    }}
                  >
                    Delete permanently
                  </Button>
                </div>
                {blockedReason ? (
                  <p className="merlin-metadata" id={reasonId}>
                    {blockedReason}
                  </p>
                ) : (
                  <p className="merlin-metadata">
                    Eligible for permanent deletion after confirmation.
                  </p>
                )}
              </li>
            )
          })}
        </ul>
      )}
      <Dialog
        open={purgeTarget !== null}
        onOpenChange={(open) => {
          if (!open) closePurge()
        }}
        title={
          purgeTarget ? `Permanently delete ${purgeTarget.label}?` : "Permanently delete this item?"
        }
        description="This cannot be undone. Project records and project activity are retained."
        footer={
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => void confirmPurge()}
            disabled={busy}
          >
            Delete permanently
          </Button>
        }
      >
        {purgeTarget ? (
          <p className="merlin-reading">{purgeConsequence(purgeTarget.kind)}</p>
        ) : null}
        {purgeError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {purgeError}
          </p>
        ) : null}
      </Dialog>
    </section>
  )
}

function purgeConsequence(kind: ResourceTrashEntry["kind"]): string {
  if (kind === "resource") {
    return "The resource and its accounts, allowances, usage records, API key metadata, models, references, allocations, launch actions, and history are deleted. Credential Manager entries for this resource are removed first. Projects remain."
  }
  if (kind === "account") {
    return "The account and its allowances, usage records, and API key metadata are deleted. Credential Manager entries for this account are removed first. The resource and its other accounts remain."
  }
  return "The allowance and its usage records are deleted. The resource, accounts, and other allowances remain."
}

function purgeAnnouncement(
  entry: ResourceTrashEntry,
  counts: PurgeCounts,
  externalLocations: string[] = [],
): string {
  const parts: string[] = []
  const add = (count: number, singular: string, plural: string) => {
    if (count > 0) parts.push(`${count} ${count === 1 ? singular : plural}`)
  }
  add(counts.credentials, "credential", "credentials")
  add(counts.accounts, "account", "accounts")
  add(counts.allowances, "allowance", "allowances")
  add(counts.usageRecords, "usage record", "usage records")
  add(counts.models, "model", "models")
  add(counts.references, "reference", "references")
  add(counts.allocations, "allocation", "allocations")
  add(counts.historyEvents, "history event", "history events")
  add(counts.launchActions, "launch action", "launch actions")
  add(counts.attachments, "attachment", "attachments")
  add(counts.attachmentRevisions, "encrypted revision", "encrypted revisions")
  add(counts.attachmentTrash, "attachment Trash entry", "attachment Trash entries")
  add(counts.attachmentPendingExports, "pending export", "pending exports")
  const removed = parts.length > 0 ? ` Removed ${parts.join(", ")}.` : ""
  const external =
    externalLocations.length > 0
      ? ` Completed external exports were reported and not modified: ${externalLocations.join(", ")}.`
      : ""
  return `${entry.label} permanently deleted.${removed}${external}`
}

function AllowanceBadges({ summary }: { summary: ResourceAllowanceListSummary }) {
  return (
    <>
      {summary.statuses.map((status: AllowanceStatus) => (
        <span
          key={status}
          className="merlin-resource-badge"
          data-kind="allowance"
          data-value={status}
        >
          {ALLOWANCE_STATUS_LABELS[status]}
        </span>
      ))}
      {summary.expiring ? (
        <span className="merlin-resource-badge" data-kind="allowance" data-value="expiring">
          Expiring
        </span>
      ) : null}
    </>
  )
}

function CategoryFilterButton({
  label,
  count,
  active,
  onClick,
}: {
  label: string
  count: number
  active: boolean
  onClick: () => void
}) {
  return (
    <Button
      type="button"
      size="sm"
      variant="ghost"
      className="merlin-resource-category-filter"
      data-selected={active}
      aria-pressed={active}
      onClick={onClick}
    >
      {label}
      <span className="merlin-resource-filter-count" aria-hidden="true">
        {count}
      </span>
      <span className="merlin-visually-hidden">
        {`, ${count} ${count === 1 ? "resource" : "resources"}`}
      </span>
    </Button>
  )
}

function ResourceDetailView({
  detail,
  store,
  regionRef,
  busy,
  editName,
  editDescription,
  editCategory,
  editProductInfo,
  editSourceUrl,
  editError,
  referenceLabel,
  referenceUrl,
  referenceError,
  accountActions,
  apiKeyActions,
  allowanceActions,
  modelActions,
  launchActionActions,
  onEditName,
  onEditDescription,
  onEditCategory,
  onEditProductInfo,
  onEditSourceUrl,
  onSave,
  onClaim,
  onReferenceLabel,
  onReferenceUrl,
  onAddReference,
  onRemoveReference,
}: {
  detail: ResourceDetail
  store: ResourceStore
  regionRef: RefObject<HTMLElement | null>
  busy: boolean
  editName: string
  editDescription: string
  editCategory: ResourceCategory
  editProductInfo: string
  editSourceUrl: string
  editError: string | null
  referenceLabel: string
  referenceUrl: string
  referenceError: string | null
  accountActions: AccountActions
  apiKeyActions: ApiKeyActions
  allowanceActions: AllowanceActions
  modelActions: ModelActions
  launchActionActions: LaunchActionActions
  onEditName: (value: string) => void
  onEditDescription: (value: string) => void
  onEditCategory: (value: ResourceCategory) => void
  onEditProductInfo: (value: string) => void
  onEditSourceUrl: (value: string) => void
  onSave: () => void
  onClaim: () => void
  onReferenceLabel: (value: string) => void
  onReferenceUrl: (value: string) => void
  onAddReference: () => void
  onRemoveReference: (referenceId: string) => void
}) {
  const resource = detail.resource
  const archived = resource.ownership === "archived"
  return (
    <article
      ref={regionRef}
      tabIndex={-1}
      className="merlin-resource-detail"
      aria-label={`Resource detail: ${resource.name}`}
    >
      <header className="merlin-resource-detail-header">
        <h2 className="merlin-section-title">{resource.name}</h2>
        <span className="merlin-resource-badge" data-kind="category">
          {RESOURCE_CATEGORY_LABELS[resource.category]}
        </span>
        <span
          className="merlin-resource-badge"
          data-kind="ownership"
          data-value={resource.ownership}
        >
          {OWNERSHIP_STATUS_LABELS[resource.ownership]}
        </span>
        <span
          className="merlin-resource-badge"
          data-kind="readiness"
          data-value={resource.readiness}
        >
          Readiness: {READINESS_LABELS[resource.readiness]}
        </span>
      </header>

      {archived ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This resource is archived and read-only. It remains in Trash and can be restored.
          Permanent deletion is available only after the 30-day recovery window and after any
          project allocation is removed.
        </p>
      ) : null}

      <section className="merlin-surface" aria-labelledby="resource-overview-title">
        <h3 className="merlin-section-title" id="resource-overview-title">
          Overview
        </h3>
        <dl className="merlin-project-facts">
          <div>
            <dt>Category</dt>
            <dd>{RESOURCE_CATEGORY_LABELS[resource.category]}</dd>
          </div>
          <div>
            <dt>Ownership</dt>
            <dd>{OWNERSHIP_STATUS_LABELS[resource.ownership]}</dd>
          </div>
          <div>
            <dt>Derived readiness</dt>
            <dd>{READINESS_LABELS[resource.readiness]}</dd>
          </div>
          {resource.claimedAt ? (
            <div>
              <dt>Claimed</dt>
              <dd>{resource.claimedAt}</dd>
            </div>
          ) : null}
          {resource.sourceUrl ? (
            <div>
              <dt>Source URL</dt>
              <dd className="merlin-resource-reference-url">{resource.sourceUrl}</dd>
            </div>
          ) : null}
          <div>
            <dt>Created</dt>
            <dd>{resource.createdAt}</dd>
          </div>
          <div>
            <dt>Updated</dt>
            <dd>{resource.updatedAt}</dd>
          </div>
          {archived ? (
            <>
              <div>
                <dt>Archived</dt>
                <dd>{resource.archivedAt ?? "Not recorded"}</dd>
              </div>
              <div>
                <dt>Archive reason</dt>
                <dd>{resource.archiveReason ?? "No reason recorded"}</dd>
              </div>
              <div>
                <dt>Previous ownership</dt>
                <dd>
                  {resource.statusBeforeArchive
                    ? OWNERSHIP_STATUS_LABELS[resource.statusBeforeArchive]
                    : "Not recorded"}
                </dd>
              </div>
            </>
          ) : null}
        </dl>
        {resource.description ? (
          <p className="merlin-reading">{resource.description}</p>
        ) : (
          <p className="merlin-metadata">No description</p>
        )}
        {resource.productInfo ? (
          <p className="merlin-resource-product-info">{resource.productInfo}</p>
        ) : null}
        {resource.ownership === "potential" ? (
          <div className="merlin-resource-actions">
            <Button type="button" onClick={onClaim} disabled={busy}>
              Claim resource
            </Button>
            <p className="merlin-metadata">
              Claiming preserves this record and its references. It does not create an account,
              allowance, or availability claim.
            </p>
          </div>
        ) : null}
      </section>

      {!archived ? (
        <section className="merlin-surface" aria-labelledby="resource-edit-title">
          <h3 className="merlin-section-title" id="resource-edit-title">
            Edit resource
          </h3>
          <form
            className="merlin-resource-edit"
            onSubmit={(event) => {
              event.preventDefault()
              onSave()
            }}
          >
            <div>
              <Label htmlFor="resource-edit-name">Resource name</Label>
              <Input
                id="resource-edit-name"
                value={editName}
                onChange={(event) => onEditName(event.target.value)}
                autoComplete="off"
              />
            </div>
            <div>
              <Label htmlFor="resource-edit-category">Category</Label>
              <select
                id="resource-edit-category"
                className="merlin-select"
                value={editCategory}
                onChange={(event) => onEditCategory(event.target.value as ResourceCategory)}
              >
                {RESOURCE_CATEGORIES.map((category) => (
                  <option key={category} value={category}>
                    {RESOURCE_CATEGORY_LABELS[category]}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <Label htmlFor="resource-edit-description">Description</Label>
              <Textarea
                id="resource-edit-description"
                rows={3}
                value={editDescription}
                onChange={(event) => onEditDescription(event.target.value)}
              />
            </div>
            <div>
              <Label htmlFor="resource-edit-product-info">Product information</Label>
              <Textarea
                id="resource-edit-product-info"
                rows={3}
                value={editProductInfo}
                onChange={(event) => onEditProductInfo(event.target.value)}
              />
            </div>
            <div>
              <Label htmlFor="resource-edit-source-url">Source URL</Label>
              <Input
                id="resource-edit-source-url"
                value={editSourceUrl}
                onChange={(event) => onEditSourceUrl(event.target.value)}
                placeholder="https://..."
                autoComplete="off"
              />
              <p className="merlin-metadata">
                HTTPS only. Leave the field empty and save to clear it.
              </p>
            </div>
            <div>
              <Button type="submit" disabled={busy}>
                Save changes
              </Button>
            </div>
            {editError ? (
              <p className="merlin-status" data-kind="error" role="alert">
                {editError}
              </p>
            ) : null}
          </form>
        </section>
      ) : null}

      <section className="merlin-surface" aria-labelledby="resource-references-title">
        <h3 className="merlin-section-title" id="resource-references-title">
          References
        </h3>
        <p className="merlin-metadata">
          References store a label and an HTTPS URL. Merlin never fetches a stored URL. Use an
          explicit URL launch action to open a link in the system browser.
        </p>
        {detail.references.length === 0 ? (
          <p className="merlin-reading">
            No references yet. Add a reference to keep a relevant HTTPS link with this resource.
          </p>
        ) : (
          <ul className="merlin-resource-reference-list" aria-label="References">
            {detail.references.map((reference) => (
              <li className="merlin-resource-reference" key={reference.id}>
                <span className="merlin-resource-reference-label">{reference.label}</span>
                <span className="merlin-resource-reference-url">{reference.url}</span>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  aria-label={`Remove reference ${reference.label}`}
                  onClick={() => onRemoveReference(reference.id)}
                  disabled={busy}
                >
                  Remove
                </Button>
              </li>
            ))}
          </ul>
        )}
        {!archived ? (
          <form
            className="merlin-resource-reference-form"
            onSubmit={(event) => {
              event.preventDefault()
              onAddReference()
            }}
          >
            <div>
              <Label htmlFor="resource-reference-label">Reference label</Label>
              <Input
                id="resource-reference-label"
                value={referenceLabel}
                onChange={(event) => onReferenceLabel(event.target.value)}
                autoComplete="off"
              />
            </div>
            <div>
              <Label htmlFor="resource-reference-url">Reference HTTPS URL</Label>
              <Input
                id="resource-reference-url"
                value={referenceUrl}
                onChange={(event) => onReferenceUrl(event.target.value)}
                placeholder="https://..."
                autoComplete="off"
              />
            </div>
            <div>
              <Button type="submit" disabled={busy}>
                Add reference
              </Button>
            </div>
            {referenceError ? (
              <p className="merlin-status" data-kind="error" role="alert">
                {referenceError}
              </p>
            ) : null}
          </form>
        ) : null}
      </section>

      <ResourceAttachmentsSection
        resourceId={resource.id}
        ownerLabel={resource.name}
        store={store}
        editable={!archived}
        busy={busy}
      />

      <AccountsSection
        resourceName={resource.name}
        accounts={detail.accounts}
        apiKeys={detail.apiKeys}
        apiKeyActions={apiKeyActions}
        attachmentsStore={store}
        busy={busy}
        editable={!archived}
        onCreate={accountActions.onCreate}
        onUpdate={accountActions.onUpdate}
        onStatus={accountActions.onStatus}
      />

      <AllowancesSection
        resourceName={resource.name}
        accounts={detail.accounts}
        sharedAllowances={detail.sharedAllowances}
        accountAllowances={detail.accountAllowances}
        usageRecords={detail.usageRecords}
        aggregates={detail.allowanceAggregates}
        busy={busy}
        editable={!archived}
        onCreate={allowanceActions.onCreate}
        onUpdate={allowanceActions.onUpdate}
        onStatus={allowanceActions.onStatus}
        onRecordUsage={allowanceActions.onRecordUsage}
        onVerify={allowanceActions.onVerify}
        onTrash={allowanceActions.onTrash}
      />

      {detail.models.length > 0 ? (
        <ModelsSection
          resourceName={resource.name}
          models={detail.models}
          projects={detail.projects}
          busy={busy}
          editable={!archived}
          actions={modelActions}
        />
      ) : null}

      <ResourceLaunchActionsSection
        resourceName={resource.name}
        actions={detail.launchActions}
        busy={busy}
        editable={!archived}
        onCreate={launchActionActions.onCreate}
        onUpdate={launchActionActions.onUpdate}
        onSetEnabled={launchActionActions.onSetEnabled}
        onDelete={launchActionActions.onDelete}
        onExecute={launchActionActions.onExecute}
      />

      <section className="merlin-surface" aria-labelledby="resource-history-title">
        <h3 className="merlin-section-title" id="resource-history-title">
          Recorded changes
        </h3>
        {detail.history.length === 0 ? (
          <p className="merlin-metadata">No resource history is recorded.</p>
        ) : (
          <ol className="merlin-resource-history" aria-label="Recorded changes">
            {detail.history.map((event) => (
              <li key={event.id}>
                <time dateTime={event.occurredAt}>{event.occurredAt}</time>
                <span className="merlin-resource-badge" data-kind="source">
                  Merlin
                </span>
                <span className="merlin-resource-badge">
                  {RESOURCE_HISTORY_EVENT_LABELS[event.eventType]}
                </span>
                <span>{event.summary}</span>
              </li>
            ))}
          </ol>
        )}
      </section>
    </article>
  )
}

function looksLikeHttpsUrl(value: string): boolean {
  return /^https:\/\/[^\s]+$/i.test(value)
}
