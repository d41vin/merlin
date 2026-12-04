import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { ProjectResourcesPanel } from "@/features/resources/ProjectResourcesPanel"
import {
  createResourceAllocationStore,
  type ResourceAllocationStore,
} from "@/resources/allocation-store"
import {
  type ProjectResourceAllocationSummary,
  type ResourceAccountSummary,
  type ResourceSummary,
} from "@/resources/model"
import { createResourceStore, type ResourceStore } from "@/resources/store"

const PROJECT_ID = "11111111-1111-4111-8111-111111111111"
const PROJECT_NAME = "Merlin"

function resource(overrides: Partial<ResourceSummary> = {}): ResourceSummary {
  return {
    id: "resource-owned",
    name: "Owned resource",
    description: "",
    category: "llm_api",
    ownership: "owned",
    readiness: "unknown",
    allowanceSummary: null,
    productInfo: "",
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
    resourceId: "resource-owned",
    label: "Primary account",
    email: null,
    notes: "",
    status: "active",
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function allocation(
  overrides: Partial<ProjectResourceAllocationSummary> = {},
): ProjectResourceAllocationSummary {
  return {
    id: "allocation-1",
    projectId: PROJECT_ID,
    allocatedAt: "2026-12-02T00:00:00Z",
    notes: "",
    resource: {
      id: "resource-owned",
      name: "Owned resource",
      category: "llm_api",
      ownership: "owned",
    },
    accounts: [],
    ...overrides,
  }
}

function fakeStores({
  allocations = [],
  resources = [],
  failAllocate = false,
}: {
  allocations?: ProjectResourceAllocationSummary[]
  resources?: ResourceSummary[]
  failAllocate?: boolean
}) {
  let current = allocations.map((item) => ({ ...item }))
  const allocationStore: ResourceAllocationStore = {
    ...createResourceAllocationStore(),
    kind: "native",
    listProject: vi.fn(async () => current.map((item) => ({ ...item }))),
    listResource: vi.fn(async () => []),
    allocate: vi.fn(async (projectId, resourceId, notes) => {
      if (failAllocate) throw new Error("allocation rejected with a private canary")
      const chosen = resources.find((item) => item.id === resourceId)
      if (!chosen) throw new Error("missing resource")
      const created = allocation({
        id: `allocation-${current.length + 1}`,
        projectId,
        notes,
        resource: {
          id: chosen.id,
          name: chosen.name,
          category: chosen.category,
          ownership: chosen.ownership,
        },
        accounts: [],
      })
      current = [...current, created]
      return created
    }),
    unallocate: vi.fn(async (projectId, resourceId) => {
      current = current.filter(
        (item) => !(item.projectId === projectId && item.resource.id === resourceId),
      )
    }),
  }
  const resourceStore: ResourceStore = {
    ...createResourceStore(),
    kind: "native",
    list: vi.fn(async () => [...resources]),
  }
  return { allocationStore, resourceStore }
}

function renderPanel(
  stores: ReturnType<typeof fakeStores>,
  overrides: { readOnly?: boolean; onOpenResource?: (resourceId: string) => void } = {},
) {
  return render(
    <ProjectResourcesPanel
      projectId={PROJECT_ID}
      projectName={PROJECT_NAME}
      readOnly={overrides.readOnly ?? false}
      allocationStore={stores.allocationStore}
      resourceStore={stores.resourceStore}
      onOpenResource={overrides.onOpenResource ?? vi.fn()}
    />,
  )
}

describe("project resources panel", () => {
  it("shows an honest empty state without fabricated usage or balances", async () => {
    const stores = fakeStores({})
    renderPanel(stores)

    const empty = await screen.findByText(/No resources are allocated to this project/)
    expect(empty).toBeInTheDocument()
    expect(screen.getByText(/records no usage, balance, or consumption/)).toBeInTheDocument()
    expect(stores.allocationStore.listProject).toHaveBeenCalledWith(PROJECT_ID)
    expect(screen.queryByRole("list", { name: "Allocated resources" })).toBeNull()
    expect(screen.queryByRole("table")).toBeNull()
    expect(screen.queryByRole("progressbar")).toBeNull()
    expect(document.body.textContent).not.toMatch(/[$%]/)
  })

  it("lists real allocations, relevant accounts, and opens canonical resource details", async () => {
    const user = userEvent.setup()
    const onOpenResource = vi.fn()
    const stores = fakeStores({
      allocations: [allocation({ accounts: [account()] })],
    })
    renderPanel(stores, { onOpenResource })

    const list = await screen.findByRole("list", { name: "Allocated resources" })
    expect(within(list).getByText("Owned resource")).toBeInTheDocument()
    expect(within(list).getByText("LLM & API Access")).toBeInTheDocument()
    expect(within(list).getByText("Owned")).toBeInTheDocument()
    expect(within(list).getByText("Primary account · Active")).toBeInTheDocument()
    expect(within(list).queryByText(/remaining|consumed|allowance|readiness/i)).toBeNull()

    const open = within(list).getByRole("button", {
      name: "Open resource details for Owned resource",
    })
    open.focus()
    await user.keyboard("{Enter}")
    expect(onOpenResource).toHaveBeenCalledWith("resource-owned")
  })

  it("allocates and removes by keyboard with announced results and no fabricated activity", async () => {
    const user = userEvent.setup()
    const stores = fakeStores({ resources: [resource()] })
    renderPanel(stores)

    const form = await screen.findByRole("form")
    const select = within(form).getByRole("combobox", { name: "Resource" })
    await user.selectOptions(select, "resource-owned")
    await user.type(
      within(form).getByRole("textbox", { name: "Allocation notes (optional)" }),
      "Batch work",
    )
    const allocate = within(form).getByRole("button", { name: "Allocate resource" })
    allocate.focus()
    await user.keyboard("{Enter}")

    const success = await screen.findByRole("status")
    expect(success).toHaveTextContent("Allocated Owned resource")
    expect(success).toHaveTextContent("no usage, balance, or consumption")
    expect(stores.allocationStore.allocate).toHaveBeenCalledWith(
      PROJECT_ID,
      "resource-owned",
      "Batch work",
    )
    const list = await screen.findByRole("list", { name: "Allocated resources" })
    expect(within(list).getByText("Owned resource")).toBeInTheDocument()

    const remove = within(list).getByRole("button", {
      name: `Remove Owned resource allocation from ${PROJECT_NAME}`,
    })
    remove.focus()
    await user.keyboard("{Enter}")
    expect(await screen.findByText(/Removed the allocation for Owned resource/)).toBeInTheDocument()
    expect(stores.allocationStore.unallocate).toHaveBeenCalledWith(PROJECT_ID, "resource-owned")
    expect(screen.queryByRole("list", { name: "Allocated resources" })).toBeNull()
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Resource" })).toHaveFocus())
  })

  it("shows a content-free error when an allocation is rejected", async () => {
    const user = userEvent.setup()
    const stores = fakeStores({ resources: [resource()], failAllocate: true })
    renderPanel(stores)

    const form = await screen.findByRole("form")
    await user.selectOptions(
      within(form).getByRole("combobox", { name: "Resource" }),
      "resource-owned",
    )
    await user.click(within(form).getByRole("button", { name: "Allocate resource" }))

    const alert = await screen.findByRole("alert")
    expect(alert).toHaveTextContent(/Only owned, non-archived resources/)
    expect(document.body.textContent).not.toContain("private canary")
  })

  it("keeps an archived project read-only while showing real allocations", async () => {
    const stores = fakeStores({
      allocations: [allocation()],
      resources: [resource({ id: "resource-second", name: "Second resource" })],
    })
    renderPanel(stores, { readOnly: true })

    const list = await screen.findByRole("list", { name: "Allocated resources" })
    expect(within(list).getByText("Owned resource")).toBeInTheDocument()
    expect(within(list).queryByRole("button", { name: /Remove/ })).toBeNull()
    expect(screen.queryByRole("form")).toBeNull()
    expect(screen.getByText(/Allocations are read-only/)).toBeInTheDocument()
  })

  it("shows only owned, non-archived resources in the allocation choices", async () => {
    const stores = fakeStores({
      resources: [
        resource({ id: "owned", name: "Owned option", ownership: "owned" }),
        resource({ id: "potential", name: "Potential option", ownership: "potential" }),
        resource({ id: "archived", name: "Archived option", ownership: "archived" }),
      ],
    })
    renderPanel(stores)

    const select = await screen.findByRole("combobox", { name: "Resource" })
    const labels = within(select)
      .getAllByRole("option")
      .map((option) => option.textContent)
    expect(labels).toEqual(["Choose a resource", "Owned option"])
  })
})
