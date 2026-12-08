import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { ResourcesPage } from "@/features/resources/ResourcesPage"
import type { LaunchActionInput, LaunchActionSummary } from "@/launch-actions/model"
import {
  RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION,
  type AllowanceAggregate,
  type AllowanceCreateInput,
  type AllowanceSummary,
  type AllowanceUpdateInput,
  type AllowanceVerifyInput,
  type ApiKeyCreateInput,
  type ApiKeyReveal,
  type ApiKeySummary,
  type ModelAssociationCreateInput,
  type ModelAssociationResult,
  type ModelAssociationUpdateInput,
  type ModelProjectAssociationSummary,
  type ModelProjectChoice,
  type ResourceAccountCreateInput,
  type ResourceAccountSummary,
  type ResourceAccountUpdateInput,
  type ResourceAllowanceListSummary,
  type ResourceCreateInput,
  type ResourceDetail,
  type ResourceHistorySummary,
  type ResourceListFilters,
  type ResourceModelCreateInput,
  type ResourceModelSummary,
  type ResourceModelUpdateInput,
  type ResourceReferenceSummary,
  type ResourceSummary,
  type ResourceTrashEntry,
  type ResourceUpdateInput,
  type UsageRecordCreateInput,
  type UsageRecordSummary,
} from "@/resources/model"
import type { ResourceStore } from "@/resources/store"

function resource(overrides: Partial<ResourceSummary> = {}): ResourceSummary {
  return {
    id: "resource-copilot",
    name: "GitHub Copilot",
    description: "Inline coding assistant",
    category: "ai_coding",
    ownership: "owned",
    readiness: "unknown",
    allowanceSummary: null,
    productInfo: "Seat-based coding assistant",
    sourceUrl: null,
    claimedAt: null,
    archivedAt: null,
    archiveReason: null,
    statusBeforeArchive: null,
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function account(overrides: Partial<ResourceAccountSummary> = {}): ResourceAccountSummary {
  return {
    id: "account-primary",
    resourceId: "resource-copilot",
    label: "Primary account",
    email: null,
    notes: "",
    status: "active",
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function allowance(overrides: Partial<AllowanceSummary> = {}): AllowanceSummary {
  return {
    id: "allowance-shared",
    resourceId: "resource-copilot",
    accountId: null,
    overridesAllowanceId: null,
    overridesAllowanceName: null,
    name: "Monthly quota",
    scope: "resource_shared",
    initialAmount: "100",
    consumedAmount: "25",
    remainingAmount: "75",
    unit: "requests",
    resetType: "monthly",
    resetAt: "1 00:00",
    expiresAt: null,
    status: "expected",
    baseStatus: "expected",
    lastVerifiedAt: null,
    verificationSource: null,
    balanceSource: "declared",
    aggregationGroup: null,
    aggregationBasis: null,
    expiring: false,
    notes: "",
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function historyEvent(
  id: string,
  eventType: ResourceHistorySummary["eventType"],
  summary: string,
  occurredAt = "2026-12-01T00:00:00Z",
): ResourceHistorySummary {
  return { id, eventType, summary, occurredAt }
}

function model(overrides: Partial<ResourceModelSummary> = {}): ResourceModelSummary {
  return {
    id: "model-default",
    resourceId: "resource-copilot",
    name: "Default model",
    description: "",
    pricingNote: "",
    active: true,
    associations: [],
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function association(
  overrides: Partial<ModelProjectAssociationSummary> = {},
): ModelProjectAssociationSummary {
  return {
    id: "association-1",
    modelId: "model-default",
    projectId: "project-merlin",
    projectName: "Merlin",
    relationship: "uses",
    notes: "",
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function projectChoice(overrides: Partial<ModelProjectChoice> = {}): ModelProjectChoice {
  return { id: "project-merlin", name: "Merlin", ...overrides }
}

function launchAction(overrides: Partial<LaunchActionSummary> = {}): LaunchActionSummary {
  return {
    id: "launch-action-1",
    ownerType: "resource",
    ownerId: "resource-copilot",
    name: "Copilot CLI",
    actionKind: "application",
    enabled: true,
    executablePath: "C:\\Tools\\copilot.exe",
    arguments: [{ kind: "literal", value: "--interactive" }],
    workingDirectory: null,
    url: null,
    folderPath: null,
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function trashEntry(overrides: Partial<ResourceTrashEntry> = {}): ResourceTrashEntry {
  return {
    kind: "resource",
    id: "resource-copilot",
    resourceId: "resource-copilot",
    resourceName: "GitHub Copilot",
    label: "GitHub Copilot",
    trashedAt: "2026-11-01T00:00:00Z",
    purgeAfter: "2026-12-01T00:00:00Z",
    purgeEligible: true,
    blockedReason: null,
    ...overrides,
  }
}

function fakeResourceStore(initial: ResourceSummary[]) {
  let resources = initial.map((item) => ({ ...item }))
  const references = new Map<string, ResourceReferenceSummary[]>()
  const history = new Map<string, ResourceHistorySummary[]>()
  const accounts = new Map<string, ResourceAccountSummary[]>()
  const allowances = new Map<string, AllowanceSummary[]>()
  const usage = new Map<string, UsageRecordSummary[]>()
  const aggregates = new Map<string, AllowanceAggregate[]>()
  const apiKeys = new Map<string, ApiKeySummary[]>()
  const apiSecrets = new Map<string, string>()
  const models = new Map<string, ResourceModelSummary[]>()
  const resourceLaunchActions = new Map<string, LaunchActionSummary[]>()
  let projects: ModelProjectChoice[] = [projectChoice()]
  let trash: ResourceTrashEntry[] = []
  let sequence = 0

  for (const item of resources) {
    history.set(item.id, [
      historyEvent(`${item.id}-created`, "resource_created", "Resource created", item.createdAt),
    ])
  }

  const find = (resourceId: string) => {
    const found = resources.find((item) => item.id === resourceId)
    if (!found) throw new Error("missing resource")
    return found
  }
  const appendHistory = (
    resourceId: string,
    eventType: ResourceHistorySummary["eventType"],
    summary: string,
  ) => {
    sequence += 1
    history.set(resourceId, [
      ...(history.get(resourceId) ?? []),
      historyEvent(`history-${sequence}`, eventType, summary, "2026-12-02T00:00:00Z"),
    ])
  }
  const allowanceSummaryFor = (resourceId: string): ResourceAllowanceListSummary | null => {
    const list = allowances.get(resourceId) ?? []
    const stored = find(resourceId).allowanceSummary
    if (list.length === 0) return stored
    return {
      sharedCount: list.filter((item) => item.scope === "resource_shared").length,
      accountSpecificCount: list.filter((item) => item.scope === "account_specific").length,
      statuses: [...new Set(list.map((item) => item.status))],
      expiring: list.some((item) => item.expiring),
    }
  }
  const withSummary = (item: ResourceSummary): ResourceSummary => ({
    ...item,
    allowanceSummary: allowanceSummaryFor(item.id),
  })
  const allowancesFor = (resourceId: string) => allowances.get(resourceId) ?? []

  const store: ResourceStore = {
    kind: "native",
    list: vi.fn(async (filters?: ResourceListFilters) => {
      const filtered = filters?.ownership
        ? resources.filter((item) => item.ownership === filters.ownership)
        : resources.filter((item) => item.ownership !== "archived")
      return filtered.map(withSummary)
    }),
    get: vi.fn(async (resourceId): Promise<ResourceDetail> => {
      const found = find(resourceId)
      const resourceAllowances = allowancesFor(resourceId)
      return {
        resource: withSummary(found),
        references: [...(references.get(resourceId) ?? [])],
        accounts: [...(accounts.get(resourceId) ?? [])],
        apiKeys: [...(apiKeys.get(resourceId) ?? [])],
        sharedAllowances: resourceAllowances.filter((item) => item.scope === "resource_shared"),
        accountAllowances: resourceAllowances.filter((item) => item.scope === "account_specific"),
        usageRecords: [...(usage.get(resourceId) ?? [])],
        allowanceAggregates: [...(aggregates.get(resourceId) ?? [])],
        models: [...(models.get(resourceId) ?? [])],
        projects: projects.map((project) => ({ ...project })),
        launchActions: [...(resourceLaunchActions.get(resourceId) ?? [])],
        history: [...(history.get(resourceId) ?? [])],
      }
    }),
    create: vi.fn(async (input: ResourceCreateInput) => {
      const key = (value: string) => value.trim().toLowerCase().replace(/\s+/g, " ")
      const existing = resources.find((item) => key(item.name) === key(input.name))
      if (existing) return { outcome: "existing" as const, resource: withSummary(existing) }
      sequence += 1
      const created = resource({
        id: `created-${sequence}`,
        name: input.name.trim(),
        description: input.description,
        category: input.category,
        ownership: input.ownership,
        readiness: input.ownership === "owned" ? "unknown" : "unavailable",
        productInfo: input.productInfo,
        sourceUrl: input.sourceUrl,
        claimedAt: null,
      })
      resources = [...resources, created]
      history.set(created.id, [
        historyEvent(`${created.id}-created`, "resource_created", "Resource created"),
      ])
      return { outcome: "created" as const, resource: withSummary(created) }
    }),
    update: vi.fn(async (resourceId: string, input: ResourceUpdateInput) => {
      const current = find(resourceId)
      const updated: ResourceSummary = {
        ...current,
        name: input.name.trim(),
        description: input.description,
        category: input.category,
        productInfo: input.productInfo,
        sourceUrl: input.sourceUrl,
        updatedAt: "2026-12-02T00:00:00Z",
      }
      resources = resources.map((item) => (item.id === resourceId ? updated : item))
      appendHistory(resourceId, "resource_updated", "Resource details updated")
      return withSummary(updated)
    }),
    claim: vi.fn(async (resourceId: string) => {
      const current = find(resourceId)
      if (current.ownership !== "potential") throw new Error("not potential")
      const claimed: ResourceSummary = {
        ...current,
        ownership: "owned",
        readiness: "unknown",
        claimedAt: "2026-12-02T00:00:00Z",
        updatedAt: "2026-12-02T00:00:00Z",
      }
      resources = resources.map((item) => (item.id === resourceId ? claimed : item))
      appendHistory(resourceId, "resource_claimed", "Resource claimed")
      return withSummary(claimed)
    }),
    addReference: vi.fn(async (resourceId: string, label: string, url: string) => {
      if (!/^https:\/\//i.test(url.trim())) throw new Error("invalid URL")
      sequence += 1
      const reference: ResourceReferenceSummary = {
        id: `reference-${sequence}`,
        label: label.trim(),
        url: url.trim(),
        createdAt: "2026-12-02T00:00:00Z",
      }
      references.set(resourceId, [...(references.get(resourceId) ?? []), reference])
      appendHistory(resourceId, "reference_added", "Reference added")
      return { ...reference }
    }),
    removeReference: vi.fn(async (resourceId: string, referenceId: string) => {
      references.set(
        resourceId,
        (references.get(resourceId) ?? []).filter((item) => item.id !== referenceId),
      )
      appendHistory(resourceId, "reference_removed", "Reference removed")
    }),
    createAccount: vi.fn(async (resourceId: string, input: ResourceAccountCreateInput) => {
      sequence += 1
      const created = account({
        id: `account-${sequence}`,
        resourceId,
        label: input.label.trim(),
        email: input.email,
        notes: input.notes,
        status: input.status,
      })
      accounts.set(resourceId, [...(accounts.get(resourceId) ?? []), created])
      appendHistory(resourceId, "account_created", "Account created")
      return { ...created }
    }),
    updateAccount: vi.fn(
      async (resourceId: string, accountId: string, input: ResourceAccountUpdateInput) => {
        const list = accounts.get(resourceId) ?? []
        const current = list.find((item) => item.id === accountId)
        if (!current) throw new Error("missing account")
        const updated: ResourceAccountSummary = {
          ...current,
          label: input.label.trim(),
          email: input.email,
          notes: input.notes,
          updatedAt: "2026-12-02T00:00:00Z",
        }
        accounts.set(
          resourceId,
          list.map((item) => (item.id === accountId ? updated : item)),
        )
        appendHistory(resourceId, "account_updated", "Account updated")
        return { ...updated }
      },
    ),
    setAccountStatus: vi.fn(
      async (resourceId: string, accountId: string, status: ResourceAccountSummary["status"]) => {
        const list = accounts.get(resourceId) ?? []
        const current = list.find((item) => item.id === accountId)
        if (!current) throw new Error("missing account")
        const updated: ResourceAccountSummary = { ...current, status }
        accounts.set(
          resourceId,
          list.map((item) => (item.id === accountId ? updated : item)),
        )
        appendHistory(resourceId, "account_status_changed", "Account status changed")
        return { ...updated }
      },
    ),
    createAllowance: vi.fn(async (resourceId: string, input: AllowanceCreateInput) => {
      sequence += 1
      const created = allowance({
        id: `allowance-${sequence}`,
        resourceId,
        name: input.name.trim(),
        scope: input.scope,
        accountId: input.accountId,
        overridesAllowanceId: input.overridesAllowanceId,
        overridesAllowanceName:
          allowancesFor(resourceId).find((item) => item.id === input.overridesAllowanceId)?.name ??
          null,
        initialAmount: input.initialAmount,
        consumedAmount: input.consumedAmount,
        remainingAmount: input.remainingAmount,
        unit: input.unit,
        resetType: input.resetType,
        resetAt: input.resetAt,
        expiresAt: input.expiresAt,
        status: input.status,
        baseStatus: input.status,
        aggregationGroup: input.aggregationGroup,
        aggregationBasis: input.aggregationBasis,
        notes: input.notes,
      })
      allowances.set(resourceId, [...allowancesFor(resourceId), created])
      appendHistory(resourceId, "allowance_created", "Allowance created")
      return { ...created }
    }),
    updateAllowance: vi.fn(
      async (resourceId: string, allowanceId: string, input: AllowanceUpdateInput) => {
        const list = allowancesFor(resourceId)
        const current = list.find((item) => item.id === allowanceId)
        if (!current) throw new Error("missing allowance")
        const updated: AllowanceSummary = {
          ...current,
          name: input.name.trim(),
          scope: input.scope,
          accountId: input.accountId,
          overridesAllowanceId: input.overridesAllowanceId,
          initialAmount: input.initialAmount,
          consumedAmount: input.consumedAmount,
          remainingAmount: input.remainingAmount,
          unit: input.unit,
          resetType: input.resetType,
          resetAt: input.resetAt,
          expiresAt: input.expiresAt,
          aggregationGroup: input.aggregationGroup,
          aggregationBasis: input.aggregationBasis,
          notes: input.notes,
        }
        allowances.set(
          resourceId,
          list.map((item) => (item.id === allowanceId ? updated : item)),
        )
        appendHistory(resourceId, "allowance_updated", "Allowance updated")
        return { ...updated }
      },
    ),
    setAllowanceStatus: vi.fn(
      async (resourceId: string, allowanceId: string, status: AllowanceCreateInput["status"]) => {
        const list = allowancesFor(resourceId)
        const current = list.find((item) => item.id === allowanceId)
        if (!current) throw new Error("missing allowance")
        const updated: AllowanceSummary = { ...current, baseStatus: status, status }
        allowances.set(
          resourceId,
          list.map((item) => (item.id === allowanceId ? updated : item)),
        )
        appendHistory(resourceId, "allowance_status_changed", "Allowance status changed")
        return { ...updated }
      },
    ),
    createUsage: vi.fn(
      async (
        resourceId: string,
        allowanceId: string,
        input: UsageRecordCreateInput,
      ): Promise<UsageRecordSummary> => {
        const list = allowancesFor(resourceId)
        const current = list.find((item) => item.id === allowanceId)
        if (!current) throw new Error("missing allowance")
        sequence += 1
        const record: UsageRecordSummary = {
          id: `usage-${sequence}`,
          resourceId,
          allowanceId,
          amount: input.amount,
          unit: current.unit,
          statedRemainingAmount: input.statedRemainingAmount,
          recordedAt: input.recordedAt ?? "2026-12-02T12:00:00Z",
          source: "manual",
          notes: input.notes,
          createdAt: "2026-12-02T12:00:00Z",
        }
        usage.set(resourceId, [...(usage.get(resourceId) ?? []), record])
        if (input.statedRemainingAmount !== null) {
          const updated: AllowanceSummary = {
            ...current,
            remainingAmount: input.statedRemainingAmount,
            status: "expected",
            baseStatus: "expected",
            balanceSource: "manual",
          }
          allowances.set(
            resourceId,
            list.map((item) => (item.id === allowanceId ? updated : item)),
          )
        }
        appendHistory(resourceId, "usage_recorded", "Manual usage recorded")
        return { ...record }
      },
    ),
    verifyAllowance: vi.fn(
      async (
        resourceId: string,
        allowanceId: string,
        input: AllowanceVerifyInput,
      ): Promise<AllowanceSummary> => {
        const list = allowancesFor(resourceId)
        const current = list.find((item) => item.id === allowanceId)
        if (!current) throw new Error("missing allowance")
        const updated: AllowanceSummary = {
          ...current,
          initialAmount: input.initialAmount ?? current.initialAmount,
          consumedAmount: input.consumedAmount ?? current.consumedAmount,
          remainingAmount: input.remainingAmount ?? current.remainingAmount,
          status: "verified",
          baseStatus: "verified",
          lastVerifiedAt: input.verifiedAt ?? "2026-12-02T12:00:00Z",
          verificationSource: "user",
          balanceSource: "verified",
        }
        allowances.set(
          resourceId,
          list.map((item) => (item.id === allowanceId ? updated : item)),
        )
        appendHistory(resourceId, "allowance_verified", "Allowance verified")
        return { ...updated }
      },
    ),
    createApiKey: vi.fn(
      async (
        resourceId: string,
        accountId: string,
        input: ApiKeyCreateInput,
      ): Promise<ApiKeySummary> => {
        sequence += 1
        const created: ApiKeySummary = {
          id: `api-key-${sequence}`,
          resourceId,
          accountId,
          label: input.label.trim(),
          maskedIdentifier: input.maskedIdentifier,
          lastUsedAt: null,
          archivedAt: null,
          createdAt: "2026-12-02T00:00:00Z",
          updatedAt: "2026-12-02T00:00:00Z",
        }
        apiKeys.set(resourceId, [...(apiKeys.get(resourceId) ?? []), created])
        apiSecrets.set(created.id, input.secret)
        appendHistory(resourceId, "credential_created", "API key added")
        return { ...created }
      },
    ),
    updateApiKeyLabel: vi.fn(
      async (
        resourceId: string,
        _accountId: string,
        keyId: string,
        label: string,
      ): Promise<ApiKeySummary> => {
        const list = apiKeys.get(resourceId) ?? []
        const current = list.find((item) => item.id === keyId)
        if (!current) throw new Error("missing API key")
        const updated: ApiKeySummary = { ...current, label: label.trim() }
        apiKeys.set(
          resourceId,
          list.map((item) => (item.id === keyId ? updated : item)),
        )
        appendHistory(resourceId, "credential_updated", "API key label updated")
        return { ...updated }
      },
    ),
    archiveApiKey: vi.fn(
      async (resourceId: string, _accountId: string, keyId: string): Promise<ApiKeySummary> => {
        const list = apiKeys.get(resourceId) ?? []
        const current = list.find((item) => item.id === keyId)
        if (!current) throw new Error("missing API key")
        const updated: ApiKeySummary = {
          ...current,
          archivedAt: "2026-12-02T00:00:00Z",
          updatedAt: "2026-12-02T00:00:00Z",
        }
        apiKeys.set(
          resourceId,
          list.map((item) => (item.id === keyId ? updated : item)),
        )
        appendHistory(resourceId, "credential_archived", "API key archived")
        return { ...updated }
      },
    ),
    listApiKeys: vi.fn(async (resourceId: string, accountId: string) =>
      (apiKeys.get(resourceId) ?? []).filter((item) => item.accountId === accountId),
    ),
    revealApiKey: vi.fn(
      async (resourceId: string, _accountId: string, keyId: string): Promise<ApiKeyReveal> => {
        const key = (apiKeys.get(resourceId) ?? []).find((item) => item.id === keyId)
        if (!key) throw new Error("missing API key")
        return { key: { ...key }, secret: apiSecrets.get(keyId) ?? "" }
      },
    ),
    hideApiKey: vi.fn(async (resourceId: string, _accountId: string, keyId: string) => {
      const key = (apiKeys.get(resourceId) ?? []).find((item) => item.id === keyId)
      if (!key) throw new Error("missing API key")
      return { ...key }
    }),
    copyApiKey: vi.fn(async () => undefined),
    createModel: vi.fn(
      async (
        resourceId: string,
        input: ResourceModelCreateInput,
      ): Promise<ResourceModelSummary> => {
        sequence += 1
        const created = model({
          id: `model-${sequence}`,
          resourceId,
          name: input.name.trim(),
          description: input.description,
          pricingNote: input.pricingNote,
          active: input.active,
        })
        models.set(resourceId, [...(models.get(resourceId) ?? []), created])
        appendHistory(resourceId, "model_created", "Model created")
        return { ...created }
      },
    ),
    updateModel: vi.fn(
      async (
        resourceId: string,
        modelId: string,
        input: ResourceModelUpdateInput,
      ): Promise<ResourceModelSummary> => {
        const list = models.get(resourceId) ?? []
        const current = list.find((item) => item.id === modelId)
        if (!current) throw new Error("missing model")
        const updated: ResourceModelSummary = {
          ...current,
          name: input.name.trim(),
          description: input.description,
          pricingNote: input.pricingNote,
          updatedAt: "2026-12-02T00:00:00Z",
        }
        models.set(
          resourceId,
          list.map((item) => (item.id === modelId ? updated : item)),
        )
        appendHistory(resourceId, "model_updated", "Model updated")
        return { ...updated }
      },
    ),
    setModelActive: vi.fn(
      async (
        resourceId: string,
        modelId: string,
        active: boolean,
      ): Promise<ResourceModelSummary> => {
        const list = models.get(resourceId) ?? []
        const current = list.find((item) => item.id === modelId)
        if (!current) throw new Error("missing model")
        const updated: ResourceModelSummary = { ...current, active }
        models.set(
          resourceId,
          list.map((item) => (item.id === modelId ? updated : item)),
        )
        appendHistory(resourceId, "model_active_changed", "Model active state changed")
        return { ...updated }
      },
    ),
    addModelAssociation: vi.fn(
      async (
        resourceId: string,
        modelId: string,
        input: ModelAssociationCreateInput,
      ): Promise<ModelAssociationResult> => {
        const list = models.get(resourceId) ?? []
        const current = list.find((item) => item.id === modelId)
        if (!current) throw new Error("missing model")
        const existing = current.associations.find((item) => item.projectId === input.projectId)
        if (existing) return { outcome: "existing", association: { ...existing } }
        const project = projects.find((item) => item.id === input.projectId)
        sequence += 1
        const created = association({
          id: `association-${sequence}`,
          modelId,
          projectId: input.projectId,
          projectName: project?.name ?? "",
          relationship: input.relationship,
          notes: input.notes,
        })
        const updated = { ...current, associations: [...current.associations, created] }
        models.set(
          resourceId,
          list.map((item) => (item.id === modelId ? updated : item)),
        )
        appendHistory(resourceId, "model_association_added", "Model project association added")
        return { outcome: "created", association: { ...created } }
      },
    ),
    updateModelAssociation: vi.fn(
      async (
        resourceId: string,
        modelId: string,
        associationId: string,
        input: ModelAssociationUpdateInput,
      ): Promise<ModelProjectAssociationSummary> => {
        const list = models.get(resourceId) ?? []
        const current = list.find((item) => item.id === modelId)
        if (!current) throw new Error("missing model")
        const association = current.associations.find((item) => item.id === associationId)
        if (!association) throw new Error("missing association")
        const updated = {
          ...association,
          relationship: input.relationship,
          notes: input.notes,
          updatedAt: "2026-12-02T00:00:00Z",
        }
        const updatedModel = {
          ...current,
          associations: current.associations.map((item) =>
            item.id === associationId ? updated : item,
          ),
        }
        models.set(
          resourceId,
          list.map((item) => (item.id === modelId ? updatedModel : item)),
        )
        appendHistory(resourceId, "model_association_updated", "Model project association updated")
        return { ...updated }
      },
    ),
    removeModelAssociation: vi.fn(
      async (resourceId: string, modelId: string, associationId: string) => {
        const list = models.get(resourceId) ?? []
        const current = list.find((item) => item.id === modelId)
        if (!current) throw new Error("missing model")
        const updated = {
          ...current,
          associations: current.associations.filter((item) => item.id !== associationId),
        }
        models.set(
          resourceId,
          list.map((item) => (item.id === modelId ? updated : item)),
        )
        appendHistory(resourceId, "model_association_removed", "Model project association removed")
      },
    ),
    archiveResource: vi.fn(async (resourceId: string, reason: string | null) => {
      const current = find(resourceId)
      const prior =
        current.ownership === "archived" ? current.statusBeforeArchive : current.ownership
      const updated: ResourceSummary = {
        ...current,
        ownership: "archived",
        readiness: "unavailable",
        archivedAt: "2026-12-02T00:00:00Z",
        archiveReason: reason,
        statusBeforeArchive: prior === "archived" ? "owned" : prior,
        updatedAt: "2026-12-02T00:00:00Z",
      }
      resources = resources.map((item) => (item.id === resourceId ? updated : item))
      appendHistory(resourceId, "resource_archived", "Resource archived")
      trash = [
        ...trash.filter((entry) => !(entry.kind === "resource" && entry.id === resourceId)),
        trashEntry({
          id: resourceId,
          resourceId,
          resourceName: updated.name,
          label: updated.name,
          blockedReason: null,
        }),
      ]
      return withSummary(updated)
    }),
    restoreResource: vi.fn(async (resourceId: string) => {
      const current = find(resourceId)
      if (current.ownership !== "archived") throw new Error("not archived")
      const ownership = current.statusBeforeArchive ?? (current.claimedAt ? "owned" : "potential")
      const restored: ResourceSummary = {
        ...current,
        ownership,
        readiness: ownership === "owned" ? "unknown" : "unavailable",
        archivedAt: null,
        archiveReason: null,
        statusBeforeArchive: null,
        updatedAt: "2026-12-02T00:00:00Z",
      }
      resources = resources.map((item) => (item.id === resourceId ? restored : item))
      trash = trash.filter((entry) => !(entry.kind === "resource" && entry.id === resourceId))
      appendHistory(resourceId, "resource_restored", "Resource restored")
      return withSummary(restored)
    }),
    restoreAccount: vi.fn(async (resourceId: string, accountId: string) => {
      const list = accounts.get(resourceId) ?? []
      const current = list.find((item) => item.id === accountId)
      if (!current) throw new Error("missing account")
      const restored: ResourceAccountSummary = { ...current, status: "active" }
      accounts.set(
        resourceId,
        list.map((item) => (item.id === accountId ? restored : item)),
      )
      trash = trash.filter((entry) => !(entry.kind === "account" && entry.id === accountId))
      appendHistory(resourceId, "account_restored", "Account restored")
      return { ...restored }
    }),
    trashAllowance: vi.fn(
      async (resourceId: string, allowanceId: string, reason: string | null) => {
        void reason
        const list = allowancesFor(resourceId)
        const current = list.find((item) => item.id === allowanceId)
        if (!current) throw new Error("missing allowance")
        allowances.set(
          resourceId,
          list.filter((item) => item.id !== allowanceId),
        )
        trash = [
          ...trash,
          trashEntry({
            kind: "allowance",
            id: allowanceId,
            resourceId,
            resourceName: find(resourceId).name,
            label: current.name,
          }),
        ]
        appendHistory(resourceId, "allowance_trashed", "Allowance moved to Trash")
        return { ...current }
      },
    ),
    restoreAllowance: vi.fn(async (resourceId: string, allowanceId: string) => {
      const entry = trash.find((item) => item.kind === "allowance" && item.id === allowanceId)
      if (!entry) throw new Error("missing trash entry")
      const restored = allowance({ id: allowanceId, resourceId, name: entry.label })
      allowances.set(resourceId, [...allowancesFor(resourceId), restored])
      trash = trash.filter((item) => !(item.kind === "allowance" && item.id === allowanceId))
      appendHistory(resourceId, "allowance_restored", "Allowance restored")
      return { ...restored }
    }),
    listTrash: vi.fn(async () => [...trash]),
    purgeResource: vi.fn(async (resourceId: string) => {
      resources = resources.filter((item) => item.id !== resourceId)
      trash = trash.filter((entry) => !(entry.kind === "resource" && entry.id === resourceId))
      return {
        kind: "resource" as const,
        id: resourceId,
        resourceId,
        label: "GitHub Copilot",
        counts: {
          credentials: 1,
          accounts: 1,
          allowances: 1,
          usageRecords: 0,
          models: 0,
          allocations: 0,
          references: 0,
          historyEvents: 3,
          attachments: 0,
          attachmentRevisions: 0,
          attachmentTrash: 0,
          attachmentPendingExports: 0,
          attachmentExternalExports: 0,
          launchActions: 0,
        },
        externalLocations: [],
      }
    }),
    purgeAccount: vi.fn(async (resourceId: string, accountId: string) => {
      const list = accounts.get(resourceId) ?? []
      accounts.set(
        resourceId,
        list.filter((item) => item.id !== accountId),
      )
      trash = trash.filter((entry) => !(entry.kind === "account" && entry.id === accountId))
      return {
        kind: "account" as const,
        id: accountId,
        resourceId,
        label: "Account",
        counts: {
          credentials: 0,
          accounts: 1,
          allowances: 0,
          usageRecords: 0,
          models: 0,
          allocations: 0,
          references: 0,
          historyEvents: 0,
          attachments: 0,
          attachmentRevisions: 0,
          attachmentTrash: 0,
          attachmentPendingExports: 0,
          attachmentExternalExports: 0,
          launchActions: 0,
        },
        externalLocations: [],
      }
    }),
    purgeAllowance: vi.fn(async (resourceId: string, allowanceId: string) => {
      trash = trash.filter((entry) => !(entry.kind === "allowance" && entry.id === allowanceId))
      return {
        kind: "allowance" as const,
        id: allowanceId,
        resourceId,
        label: "Allowance",
        counts: {
          credentials: 0,
          accounts: 0,
          allowances: 1,
          usageRecords: 0,
          models: 0,
          allocations: 0,
          references: 0,
          historyEvents: 0,
          attachments: 0,
          attachmentRevisions: 0,
          attachmentTrash: 0,
          attachmentPendingExports: 0,
          attachmentExternalExports: 0,
          launchActions: 0,
        },
        externalLocations: [],
      }
    }),
    listResourceAttachments: vi.fn(async () => []),
    listResourceAttachmentShareCandidates: vi.fn(async () => []),
    importResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment import is not part of this test fixture")
    }),
    addResourceAttachmentReference: vi.fn(async () => {
      throw new Error("resource attachment references are not part of this test fixture")
    }),
    removeResourceAttachmentReference: vi.fn(async () => {
      throw new Error("resource attachment references are not part of this test fixture")
    }),
    readResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment preview is not part of this test fixture")
    }),
    exportResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment export is not part of this test fixture")
    }),
    quarantineResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment quarantine is not part of this test fixture")
    }),
    purgeResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment purge is not part of this test fixture")
    }),
    replaceResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment replacement is not part of this test fixture")
    }),
    listResourceAttachmentRevisions: vi.fn(async () => []),
    restoreResourceAttachmentRevision: vi.fn(async () => {
      throw new Error("resource attachment revision restore is not part of this test fixture")
    }),
    trashResourceAttachment: vi.fn(async () => {
      throw new Error("resource attachment trash is not part of this test fixture")
    }),
    listResourceAttachmentTrash: vi.fn(async () => []),
    restoreResourceAttachmentTrash: vi.fn(async () => {
      throw new Error("resource attachment trash restore is not part of this test fixture")
    }),
    purgeResourceAttachmentTrash: vi.fn(async () => {
      throw new Error("resource attachment trash purge is not part of this test fixture")
    }),
    listLaunchActions: vi.fn(async (resourceId: string) => [
      ...(resourceLaunchActions.get(resourceId) ?? []),
    ]),
    createLaunchAction: vi.fn(async (resourceId: string, input: LaunchActionInput) => {
      sequence += 1
      const created: LaunchActionSummary = launchAction({
        id: `launch-action-${sequence}`,
        ownerId: resourceId,
        name: input.name,
        actionKind: input.actionKind,
        enabled: true,
        executablePath: input.executablePath,
        arguments: input.arguments,
        workingDirectory: input.workingDirectory,
        url: input.url,
        folderPath: input.folderPath,
      })
      resourceLaunchActions.set(resourceId, [
        ...(resourceLaunchActions.get(resourceId) ?? []),
        created,
      ])
      return { ...created }
    }),
    updateLaunchAction: vi.fn(async (actionId: string, input: LaunchActionInput) => {
      for (const [resourceId, list] of resourceLaunchActions) {
        const found = list.find((action) => action.id === actionId)
        if (!found) continue
        const updated: LaunchActionSummary = {
          ...found,
          name: input.name,
          actionKind: input.actionKind,
          executablePath: input.executablePath,
          arguments: input.arguments,
          workingDirectory: input.workingDirectory,
          url: input.url,
          folderPath: input.folderPath,
        }
        resourceLaunchActions.set(
          resourceId,
          list.map((action) => (action.id === actionId ? updated : action)),
        )
        return { ...updated }
      }
      throw new Error("missing launch action")
    }),
    setLaunchActionEnabled: vi.fn(async (actionId: string, enabled: boolean) => {
      for (const [resourceId, list] of resourceLaunchActions) {
        const found = list.find((action) => action.id === actionId)
        if (!found) continue
        const updated: LaunchActionSummary = { ...found, enabled }
        resourceLaunchActions.set(
          resourceId,
          list.map((action) => (action.id === actionId ? updated : action)),
        )
        return { ...updated }
      }
      throw new Error("missing launch action")
    }),
    deleteLaunchAction: vi.fn(async (actionId: string) => {
      for (const [resourceId, list] of resourceLaunchActions) {
        resourceLaunchActions.set(
          resourceId,
          list.filter((action) => action.id !== actionId),
        )
      }
    }),
    executeLaunchAction: vi.fn(async (actionId: string) => {
      for (const list of resourceLaunchActions.values()) {
        const found = list.find((action) => action.id === actionId)
        if (found) {
          return { actionId, actionKind: found.actionKind }
        }
      }
      throw new Error("missing launch action")
    }),
  }

  return {
    store,
    resources: () => resources,
    historyFor: (id: string) => history.get(id) ?? [],
    setAccounts: (resourceId: string, list: ResourceAccountSummary[]) =>
      accounts.set(resourceId, list),
    setAllowances: (resourceId: string, list: AllowanceSummary[]) =>
      allowances.set(resourceId, list),
    setUsage: (resourceId: string, list: UsageRecordSummary[]) => usage.set(resourceId, list),
    setAggregates: (resourceId: string, list: AllowanceAggregate[]) =>
      aggregates.set(resourceId, list),
    setApiKeys: (resourceId: string, list: ApiKeySummary[]) => apiKeys.set(resourceId, list),
    setModels: (resourceId: string, list: ResourceModelSummary[]) => models.set(resourceId, list),
    setProjects: (list: ModelProjectChoice[]) => {
      projects = list
    },
    setLaunchActions: (resourceId: string, list: LaunchActionSummary[]) =>
      resourceLaunchActions.set(resourceId, list),
    setTrash: (list: ResourceTrashEntry[]) => {
      trash = list
    },
  }
}

describe("resources page", () => {
  it("stays honestly unavailable in a browser without native storage", () => {
    render(<ResourcesPage />)
    expect(
      screen.getByText(RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION, { exact: true }),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "New resource" })).toBeNull()
    expect(screen.queryByRole("list", { name: "Resources" })).toBeNull()
  })

  it("shows a loading status without inventing counts, rows, or balances", async () => {
    const { store } = fakeResourceStore([])
    store.list = vi.fn<ResourceStore["list"]>(() => new Promise(() => {}))
    render(<ResourcesPage store={store} />)
    expect(screen.getByRole("status")).toHaveTextContent("Loading resources")
    expect(screen.queryByRole("list", { name: "Resources" })).toBeNull()
    expect(screen.queryByRole("button", { name: /, \d+ resources?/ })).toBeNull()
  })

  it("shows an honest error state and no fabricated rows", async () => {
    const { store } = fakeResourceStore([])
    store.list = vi.fn(async () => {
      throw new Error("load failed")
    })
    render(<ResourcesPage store={store} />)
    expect(await screen.findByRole("alert")).toHaveTextContent("Resources could not be loaded.")
    expect(screen.queryByRole("list", { name: "Resources" })).toBeNull()
    expect(screen.queryByRole("button", { name: /, \d+ resources?/ })).toBeNull()
  })

  it("shows an honest empty state without fabricated counts or balances", async () => {
    const { store } = fakeResourceStore([])
    render(<ResourcesPage store={store} />)
    expect(
      await screen.findByText(
        /No resources yet\. Create a resource to track a product or service\./,
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole("list", { name: "Resources" })).toBeNull()
    expect(screen.queryByRole("button", { name: /, \d+ resources?/ })).toBeNull()
    expect(document.body.textContent).not.toContain("$")
    expect(document.body.textContent).not.toContain("%")
  })

  it("lists real resources with fixed category counts, ownership, and derived readiness", async () => {
    const { store } = fakeResourceStore([
      resource(),
      resource({
        id: "resource-api",
        name: "OpenAI API",
        description: "Credit-based API access",
        category: "llm_api",
        ownership: "potential",
        readiness: "unavailable",
        productInfo: "",
      }),
      resource({
        id: "resource-tool",
        name: "Local tooling",
        category: "other_developer",
        ownership: "owned",
        readiness: "unknown",
        description: "",
      }),
    ])
    render(<ResourcesPage store={store} />)

    const list = await screen.findByRole("list", { name: "Resources" })
    expect(within(list).getAllByRole("listitem")).toHaveLength(3)
    expect(within(list).getByRole("button", { name: "Open GitHub Copilot" })).toBeInTheDocument()
    expect(within(list).getByText("AI Coding")).toBeInTheDocument()
    expect(within(list).getByText("Potential")).toBeInTheDocument()
    expect(within(list).getByText("Unavailable")).toBeInTheDocument()
    expect(within(list).queryByText("Available")).toBeNull()

    expect(screen.getByRole("button", { name: "All resources, 3 resources" })).toHaveAttribute(
      "aria-pressed",
      "true",
    )
    expect(screen.getByRole("button", { name: "AI Coding, 1 resource" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "LLM & API Access, 1 resource" })).toBeInTheDocument()
    expect(
      screen.getByRole("button", { name: "Other Developer Resources, 1 resource" }),
    ).toBeInTheDocument()
    expect(list.textContent).not.toMatch(/[$%]|\b0 accounts?\b/)
  })

  it("searches and filters by fixed category, ownership, and readiness without fabricating availability", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([
      resource(),
      resource({
        id: "resource-api",
        name: "OpenAI API",
        category: "llm_api",
        ownership: "potential",
        readiness: "unavailable",
      }),
      resource({
        id: "resource-tool",
        name: "Local tooling",
        category: "other_developer",
      }),
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    const search = screen.getByLabelText("Search resources")
    await user.type(search, "api")
    expect(screen.getByRole("button", { name: "Open OpenAI API" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open GitHub Copilot" })).toBeNull()

    await user.clear(search)
    await user.click(screen.getByRole("button", { name: "LLM & API Access, 1 resource" }))
    expect(screen.getByRole("button", { name: "Open OpenAI API" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open Local tooling" })).toBeNull()

    await user.selectOptions(screen.getByLabelText("Filter by ownership"), "potential")
    expect(screen.getByRole("button", { name: "Open OpenAI API" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open GitHub Copilot" })).toBeNull()

    await user.selectOptions(screen.getByLabelText("Filter by ownership"), "all")
    await user.click(screen.getByRole("button", { name: "All resources, 3 resources" }))
    await user.selectOptions(screen.getByLabelText("Filter by readiness"), "available")
    expect(
      screen.getByText(/No resources match the current search and filters\./),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: /^Open / })).toBeNull()

    await user.selectOptions(screen.getByLabelText("Filter by readiness"), "unknown")
    expect(screen.getByRole("button", { name: "Open GitHub Copilot" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Open Local tooling" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open OpenAI API" })).toBeNull()
  })

  it("expands accounts inline and loads real account records by keyboard", async () => {
    const user = userEvent.setup()
    const { store, setAccounts } = fakeResourceStore([resource()])
    setAccounts("resource-copilot", [
      account(),
      account({
        id: "account-idle",
        label: "Spare account",
        email: "spare@example.com",
        status: "idle",
      }),
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    const toggle = screen.getByRole("button", { name: "Show accounts for GitHub Copilot" })
    toggle.focus()
    await user.keyboard("{Enter}")
    const region = screen.getByRole("region", { name: "Accounts for GitHub Copilot" })
    expect(await within(region).findByText("Primary account")).toBeInTheDocument()
    expect(within(region).getByText("Spare account")).toBeInTheDocument()
    expect(within(region).getAllByText("Active").length).toBeGreaterThan(0)
    expect(within(region).getAllByText("Idle").length).toBeGreaterThan(0)
    expect(store.get).toHaveBeenCalledWith("resource-copilot")
    expect(toggle).toHaveAttribute("aria-expanded", "true")

    await user.keyboard("{Enter}")
    expect(screen.queryByRole("region", { name: "Accounts for GitHub Copilot" })).toBeNull()
    expect(toggle).toHaveAttribute("aria-expanded", "false")
  })

  it("shows an honest empty account expansion without fabricated counts", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    await user.click(screen.getByRole("button", { name: "Show accounts for GitHub Copilot" }))
    const region = screen.getByRole("region", { name: "Accounts for GitHub Copilot" })
    expect(await within(region).findByText(/No accounts recorded/)).toBeInTheDocument()
    expect(region.textContent).not.toMatch(/\b0 accounts?\b|\$\d|%\d/)
  })

  it("offers the existing resource instead of silently creating a duplicate", async () => {
    const user = userEvent.setup()
    const { store, resources } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    await user.click(screen.getByRole("button", { name: "New resource" }))
    const dialog = screen.getByRole("dialog", { name: "New resource" })
    await user.type(within(dialog).getByLabelText("Name"), "  github   copilot ")
    await user.click(within(dialog).getByRole("button", { name: "Create resource" }))

    const warning = await within(dialog).findByText(/already exists/)
    expect(warning).toHaveTextContent("A resource named GitHub Copilot already exists.")
    expect(store.create).toHaveBeenCalledTimes(1)
    expect(resources()).toHaveLength(1)

    await user.click(within(dialog).getByRole("button", { name: "Open existing resource" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    expect(within(detail).getByRole("heading", { level: 2, name: "GitHub Copilot" })).toBeVisible()
    expect(screen.queryByRole("dialog")).toBeNull()
    expect(resources()).toHaveLength(1)
  })

  it("creates a resource with only the three fixed categories and opens its detail", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([])
    render(<ResourcesPage store={store} />)
    await screen.findByText(/No resources yet/)

    await user.click(screen.getByRole("button", { name: "New resource" }))
    const dialog = screen.getByRole("dialog", { name: "New resource" })
    const category = within(dialog).getByLabelText("Category")
    expect(
      within(category)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toEqual(["AI Coding", "LLM & API Access", "Other Developer Resources"])
    expect(within(dialog).getByLabelText("Ownership")).toHaveValue("potential")
    expect(within(within(dialog).getByLabelText("Ownership")).getAllByRole("option")).toHaveLength(
      2,
    )

    await user.type(within(dialog).getByLabelText("Name"), "New API")
    await user.selectOptions(category, "llm_api")
    await user.selectOptions(within(dialog).getByLabelText("Ownership"), "owned")
    await user.type(within(dialog).getByLabelText("Description"), "Owned API access")
    await user.type(within(dialog).getByLabelText("Source URL (optional)"), "http://example.com")
    await user.click(within(dialog).getByRole("button", { name: "Create resource" }))
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Enter a valid HTTPS source URL")

    const sourceUrl = within(dialog).getByLabelText("Source URL (optional)")
    await user.clear(sourceUrl)
    await user.type(sourceUrl, "https://example.com/api")
    await user.click(within(dialog).getByRole("button", { name: "Create resource" }))

    expect(await screen.findByText("Resource created.")).toBeInTheDocument()
    expect(store.create).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "New API",
        category: "llm_api",
        ownership: "owned",
        sourceUrl: "https://example.com/api",
      }),
    )
    const detail = await screen.findByRole("article", { name: "Resource detail: New API" })
    expect(within(detail).getAllByText("Owned").length).toBeGreaterThan(0)
    expect(within(detail).getAllByText("Unknown").length).toBeGreaterThan(0)
  })

  it("opens detail by keyboard, focuses it, and returns focus to the resource row", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    const openButton = screen.getByRole("button", { name: "Open GitHub Copilot" })
    openButton.focus()
    await user.keyboard("{Enter}")
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    await waitFor(() => expect(detail).toHaveFocus())

    const back = screen.getByRole("button", { name: "Back to resources" })
    back.focus()
    await user.keyboard("{Enter}")
    await screen.findByRole("list", { name: "Resources" })
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Open GitHub Copilot" })).toHaveFocus(),
    )
  })

  it("opens the requested canonical resource ID from typed navigation", async () => {
    const { store } = fakeResourceStore([
      resource({ id: "resource-requested", name: "Requested resource" }),
    ])
    render(<ResourcesPage store={store} requestedResourceId="resource-requested" />)

    const detail = await screen.findByRole("article", {
      name: "Resource detail: Requested resource",
    })
    await waitFor(() => expect(detail).toHaveFocus())
    expect(store.get).toHaveBeenCalledWith("resource-requested")
    expect(screen.getByRole("button", { name: "Back to resources" })).toBeInTheDocument()
    expect(window.localStorage.length).toBe(0)
    expect(window.sessionStorage.length).toBe(0)
  })

  it("shows overview, references, honest missing sections, and non-secret history", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource({ sourceUrl: "https://example.com/source" })])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))

    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    expect(within(detail).getAllByText("AI Coding").length).toBeGreaterThan(0)
    expect(within(detail).getByText("https://example.com/source")).toBeInTheDocument()
    expect(within(detail).getByText(/No references yet/)).toBeInTheDocument()
    expect(within(detail).getByText(/No accounts recorded/)).toBeInTheDocument()
    expect(within(detail).getByText(/No allowances recorded/)).toBeInTheDocument()
    expect(within(detail).getByRole("heading", { name: "Launch actions" })).toBeInTheDocument()
    expect(within(detail).getByText(/No launch actions yet/)).toBeInTheDocument()
    expect(within(detail).getByText(/No enabled access route/)).toBeInTheDocument()

    expect(within(detail).getByRole("heading", { name: "Overview" })).toBeInTheDocument()
    expect(within(detail).getByRole("heading", { name: "References" })).toBeInTheDocument()
    expect(within(detail).getByRole("heading", { name: "Accounts" })).toBeInTheDocument()
    expect(within(detail).getByRole("heading", { name: "Allowances" })).toBeInTheDocument()
    expect(within(detail).getByRole("heading", { name: "Recorded changes" })).toBeInTheDocument()
    expect(within(detail).getByRole("list", { name: "Recorded changes" })).toHaveTextContent(
      "Created",
    )
    expect(detail.textContent).not.toMatch(/[$%]/)
    expect(within(detail).queryByRole("link")).toBeNull()
  })

  it("previews a resource launch action's executable and arguments before execution", async () => {
    const user = userEvent.setup()
    const { store, setLaunchActions } = fakeResourceStore([resource({ readiness: "available" })])
    setLaunchActions("resource-copilot", [launchAction()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))

    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    expect(within(detail).getByText("Copilot CLI")).toBeInTheDocument()
    expect(within(detail).getByText("1 enabled access route of 1.")).toBeInTheDocument()
    expect(within(detail).getByText("Available")).toBeInTheDocument()

    await user.click(within(detail).getByRole("button", { name: "Preview and launch Copilot CLI" }))
    const dialog = await screen.findByRole("dialog")
    expect(within(dialog).getByText("C:\\Tools\\copilot.exe")).toBeInTheDocument()
    expect(
      within(dialog).getByRole("list", { name: "Configured launch arguments" }),
    ).toHaveTextContent("--interactive")
    expect(within(dialog).getByText("Executable folder (default)")).toBeInTheDocument()

    await user.click(within(dialog).getByRole("button", { name: "Launch" }))
    expect(store.executeLaunchAction).toHaveBeenCalledWith("launch-action-1")
    expect(
      await screen.findByText(/Merlin did not record usage, activity, or a balance change/),
    ).toBeInTheDocument()
  })

  it("disables a resource access route and shows that no enabled route remains", async () => {
    const user = userEvent.setup()
    const { store, setLaunchActions } = fakeResourceStore([resource({ readiness: "available" })])
    setLaunchActions("resource-copilot", [launchAction()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))

    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    await user.click(within(detail).getByRole("button", { name: "Disable Copilot CLI" }))
    expect(store.setLaunchActionEnabled).toHaveBeenCalledWith("launch-action-1", false)
    expect(await within(detail).findByText(/No enabled access route/)).toBeInTheDocument()
    expect(within(detail).getAllByText("Disabled").length).toBeGreaterThan(0)
    expect(
      within(detail).getByText(/Disabled actions are not launched and do not establish readiness/),
    ).toBeInTheDocument()
  })

  it("keeps Unknown distinct from Available and Unavailable in resource detail", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([
      resource({ id: "resource-unknown", name: "Unknown route", readiness: "unknown" }),
      resource({ id: "resource-blocked", name: "Blocked route", readiness: "unavailable" }),
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    await user.click(screen.getByRole("button", { name: "Open Unknown route" }))
    let detail = await screen.findByRole("article", { name: "Resource detail: Unknown route" })
    expect(within(detail).getAllByText("Unknown").length).toBeGreaterThan(0)
    expect(within(detail).queryByText("Available")).toBeNull()

    await user.click(screen.getByRole("button", { name: "Back to resources" }))
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open Blocked route" }))
    detail = await screen.findByRole("article", { name: "Resource detail: Blocked route" })
    expect(within(detail).getAllByText("Unavailable").length).toBeGreaterThan(0)
    expect(within(detail).queryByText("Available")).toBeNull()
  })

  it("shows the optional model list only when models exist and labels associations descriptive", async () => {
    const user = userEvent.setup()
    const { store, setModels } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    let detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    expect(within(detail).queryByRole("heading", { name: "API models" })).toBeNull()
    expect(screen.getByRole("button", { name: "Add model" })).toBeInTheDocument()

    setModels("resource-copilot", [
      model({
        name: "Claude Sonnet",
        pricingNote: "$3 per million input tokens",
        associations: [
          association({ projectName: "Merlin", relationship: "prefers", notes: "Harness note" }),
        ],
      }),
    ])
    await user.click(screen.getByRole("button", { name: "Back to resources" }))
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    expect(within(detail).getByRole("heading", { name: "API models" })).toBeInTheDocument()
    expect(
      within(detail).getByRole("list", { name: "Models for GitHub Copilot" }),
    ).toHaveTextContent("Claude Sonnet")
    expect(within(detail).getByText("Active")).toBeInTheDocument()
    expect(within(detail).getByText("Pricing note (descriptive):")).toBeInTheDocument()
    expect(
      within(detail).getByRole("heading", { name: "Project associations (descriptive)" }),
    ).toBeInTheDocument()
    expect(within(detail).getByText("Descriptive")).toBeInTheDocument()
    expect(within(detail).getByText("Prefers Merlin")).toBeInTheDocument()
    expect(within(detail).getByText("Harness note")).toBeInTheDocument()
  })

  it("claims a potential resource without creating an availability claim", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([
      resource({ ownership: "potential", readiness: "unavailable", claimedAt: null }),
    ])
    render(<ResourcesPage store={store} />)
    const list = await screen.findByRole("list", { name: "Resources" })
    expect(within(list).getByText("Unavailable")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    expect(within(detail).getByRole("button", { name: "Claim resource" })).toBeInTheDocument()

    await user.click(within(detail).getByRole("button", { name: "Claim resource" }))
    expect(await screen.findByText("Resource claimed. Ownership is now Owned.")).toBeInTheDocument()
    expect(store.claim).toHaveBeenCalledWith("resource-copilot")
    expect(within(detail).getAllByText("Owned").length).toBeGreaterThan(0)
    expect(within(detail).getAllByText("Unknown").length).toBeGreaterThan(0)
    expect(within(detail).queryByRole("button", { name: "Claim resource" })).toBeNull()
    expect(within(detail).queryByText("Available")).toBeNull()
  })

  it("validates references as HTTPS and never renders them as executable links", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    await user.type(within(detail).getByLabelText("Reference label"), "Status")
    await user.type(within(detail).getByLabelText("Reference HTTPS URL"), "http://example.com")
    await user.click(within(detail).getByRole("button", { name: "Add reference" }))
    expect(within(detail).getByRole("alert")).toHaveTextContent(
      "Enter a valid HTTPS reference URL.",
    )
    expect(store.addReference).not.toHaveBeenCalled()

    const url = within(detail).getByLabelText("Reference HTTPS URL")
    await user.clear(url)
    await user.type(url, "https://status.example.com")
    await user.click(within(detail).getByRole("button", { name: "Add reference" }))
    expect(await screen.findByText("https://status.example.com")).toBeInTheDocument()
    expect(store.addReference).toHaveBeenCalledWith(
      "resource-copilot",
      "Status",
      "https://status.example.com",
    )
    expect(screen.queryByRole("link")).toBeNull()

    await user.click(
      within(screen.getByRole("list", { name: "References" })).getByRole("button", {
        name: "Remove reference Status",
      }),
    )
    expect(await screen.findByText(/No references yet/)).toBeInTheDocument()
    expect(store.removeReference).toHaveBeenCalledTimes(1)
  })

  it("edits resource details with fixed categories and rejects a non-HTTPS source URL", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    const name = within(detail).getByLabelText("Resource name")
    await user.clear(name)
    await user.type(name, "Copilot renamed")
    const category = within(detail).getByLabelText("Category")
    expect(within(category).getAllByRole("option")).toHaveLength(3)
    await user.selectOptions(category, "other_developer")
    const sourceUrl = within(detail).getByLabelText("Source URL")
    await user.type(sourceUrl, "ftp://example.com")
    await user.click(within(detail).getByRole("button", { name: "Save changes" }))
    expect(within(detail).getByRole("alert")).toHaveTextContent("Enter a valid HTTPS source URL")
    expect(store.update).not.toHaveBeenCalled()

    await user.clear(sourceUrl)
    await user.type(sourceUrl, "https://example.com/copilot")
    await user.click(within(detail).getByRole("button", { name: "Save changes" }))
    expect(await screen.findByText("Resource updated.")).toBeInTheDocument()
    expect(store.update).toHaveBeenCalledWith(
      "resource-copilot",
      expect.objectContaining({
        name: "Copilot renamed",
        category: "other_developer",
        sourceUrl: "https://example.com/copilot",
      }),
    )
    expect(
      await screen.findByRole("heading", { level: 2, name: "Copilot renamed" }),
    ).toBeInTheDocument()
  })

  it("shows a detail loading status without fabricating a record", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    store.get = vi.fn<ResourceStore["get"]>(() => new Promise(() => {}))
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    expect(screen.getByRole("status")).toHaveTextContent("Loading resource")
  })

  it("shows a detail error state without fabricating a record", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    store.get = vi.fn(async () => {
      throw new Error("detail failed")
    })
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    expect(await screen.findByText("Resource could not be loaded.")).toBeInTheDocument()
  })

  it("creates, quick-edits, and changes account status with keyboard-operable controls", async () => {
    const user = userEvent.setup()
    const { store, setAccounts } = fakeResourceStore([resource()])
    setAccounts("resource-copilot", [account()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    const edit = within(detail).getByRole("button", { name: "Edit account Primary account" })
    await user.click(edit)
    const editForm = within(detail).getByRole("form", {
      name: "Edit account Primary account",
    })
    const label = within(editForm).getByLabelText("Account label")
    await user.clear(label)
    await user.type(label, "Renamed account")
    await user.type(within(editForm).getByLabelText("Email (optional)"), "renamed@example.com")
    await user.click(within(editForm).getByRole("button", { name: "Save account" }))
    expect(await screen.findByText("Account updated.")).toBeInTheDocument()
    expect(store.updateAccount).toHaveBeenCalledWith(
      "resource-copilot",
      "account-primary",
      expect.objectContaining({ label: "Renamed account", email: "renamed@example.com" }),
    )
    expect(within(detail).getByText("Renamed account")).toBeInTheDocument()

    const status = within(detail).getByLabelText("Status for Renamed account")
    await user.selectOptions(status, "idle")
    expect(await screen.findByText("Account status changed to Idle.")).toBeInTheDocument()
    expect(store.setAccountStatus).toHaveBeenCalledWith(
      "resource-copilot",
      "account-primary",
      "idle",
    )
    expect(within(detail).getAllByText("Idle").length).toBeGreaterThan(0)

    await user.click(within(detail).getByRole("button", { name: "Add account" }))
    const dialog = screen.getByRole("dialog", { name: "Add account to GitHub Copilot" })
    await user.type(within(dialog).getByLabelText("Account label"), "Promotional account")
    await user.type(within(dialog).getByLabelText("Email (optional)"), "promo@example.com")
    await user.selectOptions(within(dialog).getByLabelText("Account status"), "unassigned")
    await user.click(within(dialog).getByRole("button", { name: "Create account" }))
    expect(await screen.findByText("Account created.")).toBeInTheDocument()
    expect(store.createAccount).toHaveBeenCalledWith(
      "resource-copilot",
      expect.objectContaining({
        label: "Promotional account",
        email: "promo@example.com",
        status: "unassigned",
      }),
    )
    expect(within(detail).getByText("Promotional account")).toBeInTheDocument()
    expect(within(detail).getAllByText("Unassigned").length).toBeGreaterThan(0)
  })

  it("creates, masks, reveals, hides, and copies API keys through the resource detail", async () => {
    const user = userEvent.setup()
    const { store, setAccounts } = fakeResourceStore([resource()])
    setAccounts("resource-copilot", [account()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    await user.click(within(detail).getByRole("button", { name: "Add API key" }))
    const dialog = screen.getByRole("dialog", { name: "Add API key to Primary account" })
    await user.type(within(dialog).getByLabelText("API key label"), "Production key")
    await user.type(
      within(dialog).getByLabelText("Masked identifier hint (optional)"),
      "sk-...abcd",
    )
    await user.type(within(dialog).getByLabelText("API key value"), "synthetic-key-value")
    await user.click(within(dialog).getByRole("button", { name: "Create API key" }))

    expect(await screen.findByText(/API key added\./)).toBeInTheDocument()
    expect(store.createApiKey).toHaveBeenCalledWith("resource-copilot", "account-primary", {
      label: "Production key",
      maskedIdentifier: "sk-...abcd",
      secret: "synthetic-key-value",
    })
    expect(within(detail).getByText("sk-...abcd")).toBeInTheDocument()
    expect(within(detail).queryByText("synthetic-key-value")).toBeNull()

    await user.click(within(detail).getByRole("button", { name: "Reveal API key Production key" }))
    expect(await within(detail).findByText("synthetic-key-value")).toBeInTheDocument()
    await user.click(within(detail).getByRole("button", { name: "Hide API key Production key" }))
    await waitFor(() => expect(within(detail).queryByText("synthetic-key-value")).toBeNull())

    await user.click(within(detail).getByRole("button", { name: "Copy API key Production key" }))
    expect(await screen.findByText(/copied to the clipboard/)).toBeInTheDocument()
    expect(store.copyApiKey).toHaveBeenCalledWith(
      "resource-copilot",
      "account-primary",
      expect.any(String),
    )
  })

  it("shows shared allowances once, labels overrides, and keeps Unknown distinct from zero", async () => {
    const user = userEvent.setup()
    const { store, setAllowances, setAccounts } = fakeResourceStore([resource()])
    setAccounts("resource-copilot", [account()])
    const shared = allowance({ expiring: true })
    const teamPool = allowance({
      id: "allowance-team-pool",
      name: "Team pool",
      initialAmount: null,
      consumedAmount: null,
      remainingAmount: null,
      status: "expected",
      baseStatus: "expected",
      resetType: "none",
      resetAt: null,
    })
    const override = allowance({
      id: "allowance-override",
      name: "Promotional credits",
      scope: "account_specific",
      accountId: "account-primary",
      overridesAllowanceId: shared.id,
      overridesAllowanceName: shared.name,
      initialAmount: "0",
      consumedAmount: null,
      remainingAmount: "0",
      unit: "credits",
      resetType: "none",
      resetAt: null,
      status: "expired",
      baseStatus: "expected",
      expiresAt: "2026-01-01T00:00:00Z",
    })
    const unknown = allowance({
      id: "allowance-unknown",
      name: "Partner credits",
      scope: "account_specific",
      accountId: "account-primary",
      initialAmount: null,
      consumedAmount: null,
      remainingAmount: null,
      unit: "credits",
      status: "unknown",
      baseStatus: "unknown",
      resetType: "none",
      resetAt: null,
    })
    setAllowances("resource-copilot", [shared, teamPool, override, unknown])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    expect(screen.getAllByText("Expired").length).toBeGreaterThan(0)
    expect(screen.getAllByText("Expiring").length).toBeGreaterThan(0)

    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })
    const sharedList = within(detail).getByRole("list", { name: "Shared allowances" })
    expect(within(sharedList).getAllByRole("listitem")).toHaveLength(2)
    expect(within(detail).getAllByText("Monthly quota").length).toBe(1)
    expect(within(detail).getByText("Replaces shared allowance: Monthly quota")).toBeInTheDocument()
    expect(within(detail).getByText("Inherits resource-shared: Team pool")).toBeInTheDocument()
    expect(within(detail).getAllByText("No verification recorded").length).toBeGreaterThan(0)
    expect(within(detail).getAllByText("Expected").length).toBeGreaterThan(0)
    expect(within(detail).getAllByText("Unknown").length).toBeGreaterThan(0)
    expect(within(detail).getAllByText("Expired").length).toBeGreaterThan(0)
    expect(within(detail).getAllByText("0 credits").length).toBeGreaterThan(0)
    const partnerCard = within(detail).getByRole("article", {
      name: "Allowance Partner credits",
    })
    expect(within(partnerCard).getAllByText(/^Unknown/).length).toBeGreaterThan(0)
    expect(detail.textContent).not.toMatch(/[$%]/)

    await user.selectOptions(
      within(detail).getByLabelText("Status for allowance Monthly quota"),
      "stale",
    )
    expect(await screen.findByText("Allowance status changed to stale.")).toBeInTheDocument()
    expect(store.setAllowanceStatus).toHaveBeenCalledWith(
      "resource-copilot",
      "allowance-shared",
      "stale",
    )
  })

  it("creates a shared allowance with a blank remaining amount as Unknown", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    await user.click(within(detail).getByRole("button", { name: "Add allowance" }))
    const dialog = screen.getByRole("dialog", { name: "Add allowance to GitHub Copilot" })
    await user.type(within(dialog).getByLabelText("Allowance name"), "Weekly quota")
    await user.type(within(dialog).getByLabelText("Unit"), "requests")
    await user.type(within(dialog).getByLabelText("Initial amount"), "100")
    await user.type(within(dialog).getByLabelText("Remaining amount"), "0")
    await user.click(within(dialog).getByRole("button", { name: "Create allowance" }))
    expect(await screen.findByText("Allowance created.")).toBeInTheDocument()
    expect(store.createAllowance).toHaveBeenCalledWith(
      "resource-copilot",
      expect.objectContaining({
        name: "Weekly quota",
        scope: "resource_shared",
        initialAmount: "100",
        consumedAmount: null,
        remainingAmount: "0",
        unit: "requests",
        status: "expected",
      }),
    )
    expect(within(detail).getByText("Weekly quota")).toBeInTheDocument()

    await user.click(within(detail).getByRole("button", { name: "Add allowance" }))
    const secondDialog = screen.getByRole("dialog", { name: "Add allowance to GitHub Copilot" })
    await user.type(within(secondDialog).getByLabelText("Allowance name"), "Unstated balance")
    await user.type(within(secondDialog).getByLabelText("Unit"), "credits")
    await user.click(within(secondDialog).getByRole("button", { name: "Create allowance" }))
    expect(await screen.findByText("Allowance created.")).toBeInTheDocument()
    expect(store.createAllowance).toHaveBeenLastCalledWith(
      "resource-copilot",
      expect.objectContaining({ remainingAmount: null, initialAmount: null }),
    )
  })

  it("records manual usage with visible manual provenance and no verification", async () => {
    const user = userEvent.setup()
    const { store, setAllowances } = fakeResourceStore([resource()])
    setAllowances("resource-copilot", [allowance()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    const openUsage = within(detail).getByRole("button", {
      name: "Record usage for Monthly quota",
    })
    openUsage.focus()
    expect(openUsage).toHaveFocus()
    await user.click(openUsage)
    const dialog = screen.getByRole("dialog", {
      name: "Record usage for Monthly quota",
    })
    await user.type(within(dialog).getByLabelText("Usage amount"), "5")
    await user.type(within(dialog).getByLabelText("Stated remaining balance (optional)"), "70")
    await user.type(within(dialog).getByLabelText("Usage notes"), "Prompt tokens")
    await user.click(within(dialog).getByRole("button", { name: "Record manual usage" }))

    expect(
      await screen.findByText(
        "Manual usage recorded. The allowance is still not provider-verified.",
      ),
    ).toBeInTheDocument()
    expect(store.createUsage).toHaveBeenCalledWith(
      "resource-copilot",
      "allowance-shared",
      expect.objectContaining({
        amount: "5",
        statedRemainingAmount: "70",
        notes: "Prompt tokens",
      }),
    )
    expect(store.verifyAllowance).not.toHaveBeenCalled()
    const usageList = within(detail).getByRole("list", {
      name: "Usage history for Monthly quota",
    })
    expect(within(usageList).getByText("Manual")).toBeInTheDocument()
    expect(within(usageList).getByText("5 requests")).toBeInTheDocument()
    expect(within(usageList).getByText("Stated remaining: 70 requests")).toBeInTheDocument()
    expect(within(detail).getByText("70 requests")).toBeInTheDocument()
    expect(within(detail).getByText("Manual balance")).toBeInTheDocument()
    expect(within(detail).getAllByText("No verification recorded").length).toBeGreaterThan(0)
  })

  it("records verification only through the explicit action and shows its timestamp", async () => {
    const user = userEvent.setup()
    const { store, setAllowances } = fakeResourceStore([resource()])
    setAllowances("resource-copilot", [allowance()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    const verifyButton = within(detail).getByRole("button", {
      name: "Verify allowance Monthly quota",
    })
    verifyButton.focus()
    expect(verifyButton).toHaveFocus()
    await user.click(verifyButton)
    const dialog = screen.getByRole("dialog", {
      name: "Verify allowance Monthly quota",
    })
    const timestamp = within(dialog).getByLabelText("Verification timestamp")
    await user.clear(timestamp)
    await user.type(timestamp, "2026-12-02T09:30:00Z")
    const remaining = within(dialog).getByLabelText("Remaining amount")
    await user.clear(remaining)
    await user.type(remaining, "65")
    await user.click(within(dialog).getByRole("button", { name: "Record verification" }))

    expect(
      await screen.findByText("Verification recorded from your explicit action."),
    ).toBeInTheDocument()
    expect(store.verifyAllowance).toHaveBeenCalledWith(
      "resource-copilot",
      "allowance-shared",
      expect.objectContaining({
        verifiedAt: "2026-12-02T09:30:00Z",
        remainingAmount: "65",
      }),
    )
    expect(within(detail).getByText("2026-12-02T09:30:00Z")).toBeInTheDocument()
    expect(within(detail).getByText("Explicit user action")).toBeInTheDocument()
    expect(within(detail).getByText("Verified balance")).toBeInTheDocument()
    expect(
      within(detail).getByText(
        "Verified capacity comes only from an explicit verification action.",
      ),
    ).toBeInTheDocument()
  })

  it("shows aggregate unit, scope, basis, included sources, and excluded members instead of a total", async () => {
    const user = userEvent.setup()
    const { store, setAllowances, setAggregates } = fakeResourceStore([resource()])
    setAllowances("resource-copilot", [allowance()])
    setAggregates("resource-copilot", [
      {
        group: "clean pool",
        unit: "credits",
        scope: "resource_shared",
        accountId: null,
        accountLabel: null,
        basis: "manually_declared",
        complete: true,
        totalRemaining: "20",
        included: [
          {
            allowanceId: "allowance-shared",
            name: "Monthly quota",
            remainingAmount: "12.5",
            status: "expected",
          },
          {
            allowanceId: "allowance-extra",
            name: "Bonus credits",
            remainingAmount: "7.5",
            status: "expected",
          },
        ],
        excluded: [],
      },
      {
        group: "mixed pool",
        unit: "credits",
        scope: "account_specific",
        accountId: "account-primary",
        accountLabel: "Primary account",
        basis: "provider_confirmed",
        complete: false,
        totalRemaining: null,
        included: [],
        excluded: [
          {
            allowanceId: "allowance-unknown",
            name: "Partner credits",
            reason: "unknown",
          },
        ],
      },
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", {
      name: "Resource detail: GitHub Copilot",
    })

    expect(within(detail).getByRole("heading", { name: "Allowance totals" })).toBeInTheDocument()
    const clean = within(detail).getByRole("article", {
      name: "Allowance aggregate clean pool",
    })
    expect(within(clean).getByText("Total remaining: 20 credits")).toBeInTheDocument()
    expect(within(clean).getByText("Manually declared")).toBeInTheDocument()
    expect(within(clean).getByText("Shared at resource level")).toBeInTheDocument()
    expect(within(clean).getByText(/Monthly quota: 12.5 credits/)).toBeInTheDocument()

    const mixed = within(detail).getByRole("article", {
      name: "Allowance aggregate mixed pool",
    })
    expect(
      within(mixed).getByText("No definitive total. Excluded members are listed below."),
    ).toBeInTheDocument()
    expect(within(mixed).queryByText(/Total remaining:/)).toBeNull()
    expect(within(mixed).getByText("Provider confirmed")).toBeInTheDocument()
    expect(within(mixed).getByText("Account: Primary account")).toBeInTheDocument()
    expect(within(mixed).getByText("Partner credits: Unknown balance")).toBeInTheDocument()
  })

  it("filters the list by allowance status and expiring", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([
      resource({
        allowanceSummary: {
          sharedCount: 1,
          accountSpecificCount: 0,
          statuses: ["expected"],
          expiring: true,
        },
      }),
      resource({
        id: "resource-api",
        name: "OpenAI API",
        category: "llm_api",
        allowanceSummary: {
          sharedCount: 0,
          accountSpecificCount: 1,
          statuses: ["expired"],
          expiring: false,
        },
      }),
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    expect(screen.getByText("Expiring")).toBeInTheDocument()
    const filter = screen.getByLabelText("Filter by allowance status")
    await user.selectOptions(filter, "expired")
    expect(screen.getByRole("button", { name: "Open OpenAI API" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open GitHub Copilot" })).toBeNull()

    await user.selectOptions(filter, "expiring")
    expect(screen.getByRole("button", { name: "Open GitHub Copilot" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open OpenAI API" })).toBeNull()

    await user.selectOptions(filter, "unknown")
    expect(
      screen.getByText(/No resources match the current search and filters\./),
    ).toBeInTheDocument()
  })

  it("shows an account expansion error without fabricating account records", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    store.get = vi.fn(async () => {
      throw new Error("expansion failed")
    })
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Show accounts for GitHub Copilot" }))
    const region = screen.getByRole("region", { name: "Accounts for GitHub Copilot" })
    expect(await within(region).findByRole("alert")).toHaveTextContent(
      "Accounts could not be loaded.",
    )
    expect(within(region).queryByRole("list", { name: "Resource accounts" })).toBeNull()
  })

  it("archives and restores a resource with confirmation, retained-data messaging, and focus return", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    await screen.findByRole("article", { name: "Resource detail: GitHub Copilot" })

    await user.click(screen.getByRole("button", { name: "Archive resource" }))
    const dialog = screen.getByRole("dialog", { name: "Archive GitHub Copilot?" })
    expect(dialog.textContent).toContain("deletes nothing")
    expect(dialog.textContent).toContain("history event is retained")
    await user.type(within(dialog).getByLabelText("Archive reason (optional)"), "Retired")
    await user.click(within(dialog).getByRole("button", { name: "Archive resource" }))

    expect(store.archiveResource).toHaveBeenCalledWith("resource-copilot", "Retired")
    const archivedMessage = await screen.findByText(
      /Resource archived and moved to Trash\. Accounts, allowances, usage records/,
    )
    await waitFor(() => expect(archivedMessage).toHaveFocus())
    expect(screen.getByText(/This resource is archived and read-only\./)).toBeInTheDocument()

    await user.click(screen.getByRole("button", { name: "Restore resource" }))
    expect(store.restoreResource).toHaveBeenCalledWith("resource-copilot")
    const restoredMessage = await screen.findByText("Resource restored to Owned.")
    await waitFor(() => expect(restoredMessage).toHaveFocus())
    expect(screen.queryByText(/This resource is archived and read-only\./)).toBeNull()
    await user.click(screen.getByRole("button", { name: "Back to resources" }))
    await screen.findByRole("list", { name: "Resources" })
    expect(screen.getByRole("button", { name: "Open GitHub Copilot" })).toBeInTheDocument()
  })

  it("moves an allowance to Trash with retained-source messaging and focus", async () => {
    const user = userEvent.setup()
    const { store, setAllowances } = fakeResourceStore([resource()])
    setAllowances("resource-copilot", [allowance()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    await screen.findByRole("article", { name: "Resource detail: GitHub Copilot" })

    await user.click(screen.getByRole("button", { name: "Move allowance Monthly quota to Trash" }))
    expect(store.trashAllowance).toHaveBeenCalledWith("resource-copilot", "allowance-shared", null)
    const message = await screen.findByText(
      "Allowance moved to Trash. Its source values and usage records were retained.",
    )
    await waitFor(() => expect(message).toHaveFocus())
    expect(screen.queryByText("Monthly quota")).toBeNull()
  })

  it("shows Trash retention, refuses premature purge, and returns focus after cancel and purge", async () => {
    const user = userEvent.setup()
    const { store, setTrash } = fakeResourceStore([])
    setTrash([
      trashEntry({
        kind: "account",
        id: "account-archive-me",
        label: "Archive me",
        purgeEligible: true,
        blockedReason: null,
      }),
      trashEntry({
        id: "resource-recent",
        resourceId: "resource-recent",
        label: "Recent archive",
        purgeEligible: false,
        purgeAfter: "2027-01-01T00:00:00Z",
        blockedReason: null,
      }),
      trashEntry({
        id: "resource-allocated",
        resourceId: "resource-allocated",
        label: "Allocated archive",
        purgeEligible: true,
        blockedReason: "remove project allocations before permanent deletion",
      }),
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Trash items" })

    const recent = screen.getByRole("button", { name: "Permanently delete Recent archive" })
    expect(recent).toBeDisabled()
    const allocated = screen.getByRole("button", { name: "Permanently delete Allocated archive" })
    expect(allocated).toBeDisabled()

    const purge = screen.getByRole("button", { name: "Permanently delete Archive me" })
    purge.focus()
    await user.keyboard("{Enter}")
    const dialog = screen.getByRole("dialog", { name: "Permanently delete Archive me?" })
    expect(dialog.textContent).toContain("Credential Manager entries for this account are removed")
    expect(dialog.textContent).toContain("Project records and project activity are retained")
    expect(dialog.textContent).toContain("The resource and its other accounts remain")
    await user.click(within(dialog).getByRole("button", { name: "Close" }))
    await waitFor(() => expect(purge).toHaveFocus())

    await user.click(purge)
    const confirmDialog = screen.getByRole("dialog", { name: "Permanently delete Archive me?" })
    await user.click(within(confirmDialog).getByRole("button", { name: "Delete permanently" }))
    expect(store.purgeAccount).toHaveBeenCalledWith("resource-copilot", "account-archive-me", true)
    const message = await screen.findByText(/Archive me permanently deleted\./)
    await waitFor(() => expect(message).toHaveFocus())
    expect(screen.queryByRole("button", { name: "Permanently delete Archive me" })).toBeNull()
  })

  it("loads archived resources through the archive filter and labels history as Merlin-sourced", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([
      resource(),
      resource({
        id: "resource-archived",
        name: "Legacy tool",
        ownership: "archived",
        readiness: "unavailable",
        archivedAt: "2026-11-01T00:00:00Z",
        archiveReason: "Retired",
        statusBeforeArchive: "owned",
      }),
    ])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    expect(screen.queryByRole("button", { name: "Open Legacy tool" })).toBeNull()

    await user.selectOptions(screen.getByLabelText("Filter by ownership"), "archived")
    expect(store.list).toHaveBeenCalledWith({ ownership: "archived" })
    const archivedRow = await screen.findByRole("button", { name: "Open Legacy tool" })
    await user.click(archivedRow)
    const detail = await screen.findByRole("article", { name: "Resource detail: Legacy tool" })
    expect(within(detail).getByText("Merlin")).toBeInTheDocument()
    const history = within(detail).getByRole("list", { name: "Recorded changes" })
    expect(within(history).getByText("Created")).toBeInTheDocument()
    expect(
      within(detail).getByText(/This resource is archived and read-only\./),
    ).toBeInTheDocument()
  })

  it("shows resource and account attachment sections on resource detail", async () => {
    const user = userEvent.setup()
    const { store, setAccounts } = fakeResourceStore([resource()])
    setAccounts("resource-copilot", [account()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })
    await user.click(screen.getByRole("button", { name: "Open GitHub Copilot" }))
    const detail = await screen.findByRole("article", { name: "Resource detail: GitHub Copilot" })
    expect(await within(detail).findAllByRole("heading", { name: "Attachments" })).toHaveLength(2)
    expect(within(detail).getAllByText(/No attachments yet/)).toHaveLength(2)
    expect(
      within(detail).getAllByText(
        /Replacing a file keeps the previous content as an encrypted revision/,
      ).length,
    ).toBeGreaterThan(0)
    expect(within(detail).getAllByText(/Attachment Trash/).length).toBeGreaterThan(0)
    expect(store.listResourceAttachments).toHaveBeenCalledWith("resource-copilot", null)
    expect(store.listResourceAttachments).toHaveBeenCalledWith(
      "resource-copilot",
      "account-primary",
    )
  })
})
