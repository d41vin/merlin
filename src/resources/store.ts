import { invoke } from "@tauri-apps/api/core"

import type {
  LaunchActionInput,
  LaunchActionSummary,
  LaunchExecutionResult,
} from "@/launch-actions/model"
import type {
  AllowanceCreateInput,
  AllowanceSummary,
  AllowanceUpdateInput,
  AllowanceVerifyInput,
  ApiKeyCreateInput,
  ApiKeyReveal,
  ApiKeySummary,
  ModelAssociationCreateInput,
  ModelAssociationResult,
  ModelAssociationUpdateInput,
  ModelProjectAssociationSummary,
  ResourceAccountCreateInput,
  ResourceAccountSummary,
  ResourceAccountUpdateInput,
  ResourceAttachmentExportResult,
  ResourceAttachmentImportOutcome,
  ResourceAttachmentPurgeResult,
  ResourceAttachmentQuarantineResult,
  ResourceAttachmentReferenceResult,
  ResourceAttachmentReplaceOutcome,
  ResourceAttachmentRevisionRestoreResult,
  ResourceAttachmentRevisionSummary,
  ResourceAttachmentShareCandidate,
  ResourceAttachmentSummary,
  ResourceAttachmentTrashEntry,
  ResourceAttachmentTrashRestoreResult,
  ResourceAttachmentTrashResult,
  ResourceCreateInput,
  ResourceCreateResult,
  ResourceDetail,
  ResourceListFilters,
  ResourceModelCreateInput,
  ResourceModelSummary,
  ResourceModelUpdateInput,
  ResourceReferenceSummary,
  ResourceSummary,
  ResourceTrashEntry,
  ResourceUpdateInput,
  PurgeResult,
  UsageRecordCreateInput,
  UsageRecordSummary,
} from "@/resources/model"

export interface ResourceStore {
  readonly kind: "native" | "browser-unavailable"
  list(filters?: ResourceListFilters): Promise<ResourceSummary[]>
  get(resourceId: string): Promise<ResourceDetail>
  create(input: ResourceCreateInput): Promise<ResourceCreateResult>
  update(resourceId: string, input: ResourceUpdateInput): Promise<ResourceSummary>
  claim(resourceId: string): Promise<ResourceSummary>
  addReference(resourceId: string, label: string, url: string): Promise<ResourceReferenceSummary>
  removeReference(resourceId: string, referenceId: string): Promise<void>
  createAccount(
    resourceId: string,
    input: ResourceAccountCreateInput,
  ): Promise<ResourceAccountSummary>
  updateAccount(
    resourceId: string,
    accountId: string,
    input: ResourceAccountUpdateInput,
  ): Promise<ResourceAccountSummary>
  setAccountStatus(
    resourceId: string,
    accountId: string,
    status: ResourceAccountSummary["status"],
  ): Promise<ResourceAccountSummary>
  createAllowance(resourceId: string, input: AllowanceCreateInput): Promise<AllowanceSummary>
  updateAllowance(
    resourceId: string,
    allowanceId: string,
    input: AllowanceUpdateInput,
  ): Promise<AllowanceSummary>
  setAllowanceStatus(
    resourceId: string,
    allowanceId: string,
    status: AllowanceCreateInput["status"],
  ): Promise<AllowanceSummary>
  createUsage(
    resourceId: string,
    allowanceId: string,
    input: UsageRecordCreateInput,
  ): Promise<UsageRecordSummary>
  verifyAllowance(
    resourceId: string,
    allowanceId: string,
    input: AllowanceVerifyInput,
  ): Promise<AllowanceSummary>
  createApiKey(
    resourceId: string,
    accountId: string,
    input: ApiKeyCreateInput,
  ): Promise<ApiKeySummary>
  updateApiKeyLabel(
    resourceId: string,
    accountId: string,
    keyId: string,
    label: string,
  ): Promise<ApiKeySummary>
  archiveApiKey(resourceId: string, accountId: string, keyId: string): Promise<ApiKeySummary>
  listApiKeys(resourceId: string, accountId: string): Promise<ApiKeySummary[]>
  revealApiKey(resourceId: string, accountId: string, keyId: string): Promise<ApiKeyReveal>
  hideApiKey(resourceId: string, accountId: string, keyId: string): Promise<ApiKeySummary>
  copyApiKey(resourceId: string, accountId: string, keyId: string): Promise<void>
  createModel(resourceId: string, input: ResourceModelCreateInput): Promise<ResourceModelSummary>
  updateModel(
    resourceId: string,
    modelId: string,
    input: ResourceModelUpdateInput,
  ): Promise<ResourceModelSummary>
  setModelActive(
    resourceId: string,
    modelId: string,
    active: boolean,
  ): Promise<ResourceModelSummary>
  addModelAssociation(
    resourceId: string,
    modelId: string,
    input: ModelAssociationCreateInput,
  ): Promise<ModelAssociationResult>
  updateModelAssociation(
    resourceId: string,
    modelId: string,
    associationId: string,
    input: ModelAssociationUpdateInput,
  ): Promise<ModelProjectAssociationSummary>
  removeModelAssociation(resourceId: string, modelId: string, associationId: string): Promise<void>
  archiveResource(resourceId: string, reason: string | null): Promise<ResourceSummary>
  restoreResource(resourceId: string): Promise<ResourceSummary>
  restoreAccount(resourceId: string, accountId: string): Promise<ResourceAccountSummary>
  trashAllowance(
    resourceId: string,
    allowanceId: string,
    reason: string | null,
  ): Promise<AllowanceSummary>
  restoreAllowance(resourceId: string, allowanceId: string): Promise<AllowanceSummary>
  listTrash(): Promise<ResourceTrashEntry[]>
  purgeResource(resourceId: string, confirm: boolean): Promise<PurgeResult>
  purgeAccount(resourceId: string, accountId: string, confirm: boolean): Promise<PurgeResult>
  purgeAllowance(resourceId: string, allowanceId: string, confirm: boolean): Promise<PurgeResult>
  listResourceAttachments(
    resourceId: string,
    accountId?: string | null,
  ): Promise<ResourceAttachmentSummary[]>
  listResourceAttachmentShareCandidates(
    resourceId: string,
    accountId?: string | null,
  ): Promise<ResourceAttachmentShareCandidate[]>
  importResourceAttachment(
    resourceId: string,
    accountId: string | null,
    sourcePath: string,
    displayName: string | null,
    redactionConfirmed: boolean,
  ): Promise<ResourceAttachmentImportOutcome>
  addResourceAttachmentReference(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ResourceAttachmentReferenceResult>
  removeResourceAttachmentReference(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ResourceAttachmentReferenceResult>
  readResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ArrayBuffer>
  exportResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
    destinationDirectory: string,
  ): Promise<ResourceAttachmentExportResult>
  quarantineResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ResourceAttachmentQuarantineResult>
  purgeResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ResourceAttachmentPurgeResult>
  replaceResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
    sourcePath: string,
    redactionConfirmed: boolean,
  ): Promise<ResourceAttachmentReplaceOutcome>
  listResourceAttachmentRevisions(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
  ): Promise<ResourceAttachmentRevisionSummary[]>
  restoreResourceAttachmentRevision(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
    revisionId: string,
  ): Promise<ResourceAttachmentRevisionRestoreResult>
  trashResourceAttachment(
    resourceId: string,
    accountId: string | null,
    attachmentId: string,
    confirm: boolean,
  ): Promise<ResourceAttachmentTrashResult>
  listResourceAttachmentTrash(resourceId: string): Promise<ResourceAttachmentTrashEntry[]>
  restoreResourceAttachmentTrash(trashId: string): Promise<ResourceAttachmentTrashRestoreResult>
  purgeResourceAttachmentTrash(
    trashId: string,
    confirm: boolean,
  ): Promise<ResourceAttachmentPurgeResult>
  listLaunchActions(resourceId: string): Promise<LaunchActionSummary[]>
  createLaunchAction(resourceId: string, input: LaunchActionInput): Promise<LaunchActionSummary>
  updateLaunchAction(actionId: string, input: LaunchActionInput): Promise<LaunchActionSummary>
  setLaunchActionEnabled(actionId: string, enabled: boolean): Promise<LaunchActionSummary>
  deleteLaunchAction(actionId: string): Promise<void>
  executeLaunchAction(actionId: string): Promise<LaunchExecutionResult>
}

export function createResourceStore(): ResourceStore {
  if (typeof window !== "undefined" && window.__TAURI_INTERNALS__) {
    return {
      kind: "native",
      list: (filters) => invoke<ResourceSummary[]>("resources_list", { filters: filters ?? null }),
      get: (resourceId) => invoke<ResourceDetail>("resource_get", { resourceId }),
      create: (input) => invoke<ResourceCreateResult>("resource_create", { input }),
      update: (resourceId, input) =>
        invoke<ResourceSummary>("resource_update", { resourceId, input }),
      claim: (resourceId) => invoke<ResourceSummary>("resource_claim", { resourceId }),
      addReference: (resourceId, label, url) =>
        invoke<ResourceReferenceSummary>("resource_reference_add", { resourceId, label, url }),
      removeReference: (resourceId, referenceId) =>
        invoke<void>("resource_reference_remove", { resourceId, referenceId }),
      createAccount: (resourceId, input) =>
        invoke<ResourceAccountSummary>("resource_account_create", { resourceId, input }),
      updateAccount: (resourceId, accountId, input) =>
        invoke<ResourceAccountSummary>("resource_account_update", { resourceId, accountId, input }),
      setAccountStatus: (resourceId, accountId, status) =>
        invoke<ResourceAccountSummary>("resource_account_status", {
          resourceId,
          accountId,
          status,
        }),
      createAllowance: (resourceId, input) =>
        invoke<AllowanceSummary>("resource_allowance_create", { resourceId, input }),
      updateAllowance: (resourceId, allowanceId, input) =>
        invoke<AllowanceSummary>("resource_allowance_update", {
          resourceId,
          allowanceId,
          input,
        }),
      setAllowanceStatus: (resourceId, allowanceId, status) =>
        invoke<AllowanceSummary>("resource_allowance_status", {
          resourceId,
          allowanceId,
          status,
        }),
      createUsage: (resourceId, allowanceId, input) =>
        invoke<UsageRecordSummary>("resource_usage_record_create", {
          resourceId,
          allowanceId,
          input,
        }),
      verifyAllowance: (resourceId, allowanceId, input) =>
        invoke<AllowanceSummary>("resource_allowance_verify", {
          resourceId,
          allowanceId,
          input,
        }),
      createApiKey: (resourceId, accountId, input) =>
        invoke<ApiKeySummary>("api_key_create", { resourceId, accountId, input }),
      updateApiKeyLabel: (resourceId, accountId, keyId, label) =>
        invoke<ApiKeySummary>("api_key_update_label", {
          resourceId,
          accountId,
          keyId,
          input: { label },
        }),
      archiveApiKey: (resourceId, accountId, keyId) =>
        invoke<ApiKeySummary>("api_key_archive", { resourceId, accountId, keyId }),
      listApiKeys: (resourceId, accountId) =>
        invoke<ApiKeySummary[]>("api_key_list", { resourceId, accountId }),
      revealApiKey: (resourceId, accountId, keyId) =>
        invoke<ApiKeyReveal>("api_key_reveal", { resourceId, accountId, keyId }),
      hideApiKey: (resourceId, accountId, keyId) =>
        invoke<ApiKeySummary>("api_key_hide", { resourceId, accountId, keyId }),
      copyApiKey: (resourceId, accountId, keyId) =>
        invoke<void>("api_key_copy", { resourceId, accountId, keyId }),
      createModel: (resourceId, input) =>
        invoke<ResourceModelSummary>("resource_model_create", { resourceId, input }),
      updateModel: (resourceId, modelId, input) =>
        invoke<ResourceModelSummary>("resource_model_update", { resourceId, modelId, input }),
      setModelActive: (resourceId, modelId, active) =>
        invoke<ResourceModelSummary>("resource_model_active", { resourceId, modelId, active }),
      addModelAssociation: (resourceId, modelId, input) =>
        invoke<ModelAssociationResult>("resource_model_association_add", {
          resourceId,
          modelId,
          input,
        }),
      updateModelAssociation: (resourceId, modelId, associationId, input) =>
        invoke<ModelProjectAssociationSummary>("resource_model_association_update", {
          resourceId,
          modelId,
          associationId,
          input,
        }),
      removeModelAssociation: (resourceId, modelId, associationId) =>
        invoke<void>("resource_model_association_remove", { resourceId, modelId, associationId }),
      archiveResource: (resourceId, reason) =>
        invoke<ResourceSummary>("resource_archive", { resourceId, reason }),
      restoreResource: (resourceId) => invoke<ResourceSummary>("resource_restore", { resourceId }),
      restoreAccount: (resourceId, accountId) =>
        invoke<ResourceAccountSummary>("resource_account_restore", { resourceId, accountId }),
      trashAllowance: (resourceId, allowanceId, reason) =>
        invoke<AllowanceSummary>("resource_allowance_trash", {
          resourceId,
          allowanceId,
          reason,
        }),
      restoreAllowance: (resourceId, allowanceId) =>
        invoke<AllowanceSummary>("resource_allowance_restore", { resourceId, allowanceId }),
      listTrash: () => invoke<ResourceTrashEntry[]>("resource_trash_list"),
      purgeResource: (resourceId, confirm) =>
        invoke<PurgeResult>("resource_purge", { resourceId, confirm }),
      purgeAccount: (resourceId, accountId, confirm) =>
        invoke<PurgeResult>("resource_account_purge", { resourceId, accountId, confirm }),
      purgeAllowance: (resourceId, allowanceId, confirm) =>
        invoke<PurgeResult>("resource_allowance_purge", { resourceId, allowanceId, confirm }),
      listResourceAttachments: (resourceId, accountId) =>
        invoke<ResourceAttachmentSummary[]>("resource_attachment_list", {
          resourceId,
          accountId: accountId ?? null,
        }),
      listResourceAttachmentShareCandidates: (resourceId, accountId) =>
        invoke<ResourceAttachmentShareCandidate[]>("resource_attachment_share_candidates", {
          resourceId,
          accountId: accountId ?? null,
        }),
      importResourceAttachment: (
        resourceId,
        accountId,
        sourcePath,
        displayName,
        redactionConfirmed,
      ) =>
        invoke<ResourceAttachmentImportOutcome>("resource_attachment_import", {
          resourceId,
          accountId,
          sourcePath,
          displayName,
          redactionConfirmed,
        }),
      addResourceAttachmentReference: (resourceId, accountId, attachmentId) =>
        invoke<ResourceAttachmentReferenceResult>("resource_attachment_reference_add", {
          resourceId,
          accountId,
          attachmentId,
        }),
      removeResourceAttachmentReference: (resourceId, accountId, attachmentId) =>
        invoke<ResourceAttachmentReferenceResult>("resource_attachment_reference_remove", {
          resourceId,
          accountId,
          attachmentId,
        }),
      readResourceAttachment: (resourceId, accountId, attachmentId) =>
        invoke<ArrayBuffer>("resource_attachment_read", {
          resourceId,
          accountId,
          attachmentId,
        }),
      exportResourceAttachment: (resourceId, accountId, attachmentId, destinationDirectory) =>
        invoke<ResourceAttachmentExportResult>("resource_attachment_export", {
          resourceId,
          accountId,
          attachmentId,
          destinationDirectory,
        }),
      quarantineResourceAttachment: (resourceId, accountId, attachmentId) =>
        invoke<ResourceAttachmentQuarantineResult>("resource_attachment_quarantine", {
          resourceId,
          accountId,
          attachmentId,
        }),
      purgeResourceAttachment: (resourceId, accountId, attachmentId) =>
        invoke<ResourceAttachmentPurgeResult>("resource_attachment_purge", {
          resourceId,
          accountId,
          attachmentId,
        }),
      replaceResourceAttachment: (
        resourceId,
        accountId,
        attachmentId,
        sourcePath,
        redactionConfirmed,
      ) =>
        invoke<ResourceAttachmentReplaceOutcome>("resource_attachment_replace", {
          resourceId,
          accountId,
          attachmentId,
          sourcePath,
          redactionConfirmed,
        }),
      listResourceAttachmentRevisions: (resourceId, accountId, attachmentId) =>
        invoke<ResourceAttachmentRevisionSummary[]>("resource_attachment_revisions", {
          resourceId,
          accountId,
          attachmentId,
        }),
      restoreResourceAttachmentRevision: (resourceId, accountId, attachmentId, revisionId) =>
        invoke<ResourceAttachmentRevisionRestoreResult>("resource_attachment_revision_restore", {
          resourceId,
          accountId,
          attachmentId,
          revisionId,
        }),
      trashResourceAttachment: (resourceId, accountId, attachmentId, confirm) =>
        invoke<ResourceAttachmentTrashResult>("resource_attachment_trash", {
          resourceId,
          accountId,
          attachmentId,
          confirm,
        }),
      listResourceAttachmentTrash: (resourceId) =>
        invoke<ResourceAttachmentTrashEntry[]>("resource_attachment_trash_list", { resourceId }),
      restoreResourceAttachmentTrash: (trashId) =>
        invoke<ResourceAttachmentTrashRestoreResult>("resource_attachment_trash_restore", {
          trashId,
        }),
      purgeResourceAttachmentTrash: (trashId, confirm) =>
        invoke<ResourceAttachmentPurgeResult>("resource_attachment_trash_purge", {
          trashId,
          confirm,
        }),
      listLaunchActions: (resourceId) =>
        invoke<LaunchActionSummary[]>("resource_launch_actions_list", { resourceId }),
      createLaunchAction: (resourceId, input) =>
        invoke<LaunchActionSummary>("resource_launch_action_create", { resourceId, input }),
      updateLaunchAction: (actionId, input) =>
        invoke<LaunchActionSummary>("resource_launch_action_update", { actionId, input }),
      setLaunchActionEnabled: (actionId, enabled) =>
        invoke<LaunchActionSummary>("resource_launch_action_enabled", { actionId, enabled }),
      deleteLaunchAction: (actionId) => invoke<void>("resource_launch_action_delete", { actionId }),
      executeLaunchAction: (actionId) =>
        invoke<LaunchExecutionResult>("resource_launch_action_execute", { actionId }),
    }
  }

  const unavailable = () =>
    Promise.reject(new Error("Resources are only available in the Merlin desktop application"))
  return {
    kind: "browser-unavailable",
    list: unavailable,
    get: unavailable,
    create: unavailable,
    update: unavailable,
    claim: unavailable,
    addReference: unavailable,
    removeReference: unavailable,
    createAccount: unavailable,
    updateAccount: unavailable,
    setAccountStatus: unavailable,
    createAllowance: unavailable,
    updateAllowance: unavailable,
    setAllowanceStatus: unavailable,
    createUsage: unavailable,
    verifyAllowance: unavailable,
    createApiKey: unavailable,
    updateApiKeyLabel: unavailable,
    archiveApiKey: unavailable,
    listApiKeys: unavailable,
    revealApiKey: unavailable,
    hideApiKey: unavailable,
    copyApiKey: unavailable,
    createModel: unavailable,
    updateModel: unavailable,
    setModelActive: unavailable,
    addModelAssociation: unavailable,
    updateModelAssociation: unavailable,
    removeModelAssociation: unavailable,
    archiveResource: unavailable,
    restoreResource: unavailable,
    restoreAccount: unavailable,
    trashAllowance: unavailable,
    restoreAllowance: unavailable,
    listTrash: unavailable,
    purgeResource: unavailable,
    purgeAccount: unavailable,
    purgeAllowance: unavailable,
    listResourceAttachments: unavailable,
    listResourceAttachmentShareCandidates: unavailable,
    importResourceAttachment: unavailable,
    addResourceAttachmentReference: unavailable,
    removeResourceAttachmentReference: unavailable,
    readResourceAttachment: unavailable,
    exportResourceAttachment: unavailable,
    quarantineResourceAttachment: unavailable,
    purgeResourceAttachment: unavailable,
    replaceResourceAttachment: unavailable,
    listResourceAttachmentRevisions: unavailable,
    restoreResourceAttachmentRevision: unavailable,
    trashResourceAttachment: unavailable,
    listResourceAttachmentTrash: unavailable,
    restoreResourceAttachmentTrash: unavailable,
    purgeResourceAttachmentTrash: unavailable,
    listLaunchActions: unavailable,
    createLaunchAction: unavailable,
    updateLaunchAction: unavailable,
    setLaunchActionEnabled: unavailable,
    deleteLaunchAction: unavailable,
    executeLaunchAction: unavailable,
  }
}
