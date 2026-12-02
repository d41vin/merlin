import { invoke } from "@tauri-apps/api/core"

import type {
  AllowanceCreateInput,
  AllowanceSummary,
  AllowanceUpdateInput,
  AllowanceVerifyInput,
  ResourceAccountCreateInput,
  ResourceAccountSummary,
  ResourceAccountUpdateInput,
  ResourceCreateInput,
  ResourceCreateResult,
  ResourceDetail,
  ResourceListFilters,
  ResourceReferenceSummary,
  ResourceSummary,
  ResourceUpdateInput,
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
  }
}
