import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { ResourcesPage } from "@/features/resources/ResourcesPage"
import {
  RESOURCE_BROWSER_UNAVAILABLE_DESCRIPTION,
  type ResourceCreateInput,
  type ResourceDetail,
  type ResourceHistorySummary,
  type ResourceReferenceSummary,
  type ResourceSummary,
  type ResourceUpdateInput,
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

function historyEvent(
  id: string,
  eventType: ResourceHistorySummary["eventType"],
  summary: string,
  occurredAt = "2026-12-01T00:00:00Z",
): ResourceHistorySummary {
  return { id, eventType, summary, occurredAt }
}

function fakeResourceStore(initial: ResourceSummary[]) {
  let resources = initial.map((item) => ({ ...item }))
  const references = new Map<string, ResourceReferenceSummary[]>()
  const history = new Map<string, ResourceHistorySummary[]>()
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

  const store: ResourceStore = {
    kind: "native",
    list: vi.fn(async () => resources.map((item) => ({ ...item }))),
    get: vi.fn(async (resourceId): Promise<ResourceDetail> => {
      const found = find(resourceId)
      return {
        resource: { ...found },
        references: [...(references.get(resourceId) ?? [])],
        history: [...(history.get(resourceId) ?? [])],
      }
    }),
    create: vi.fn(async (input: ResourceCreateInput) => {
      const key = (value: string) => value.trim().toLowerCase().replace(/\s+/g, " ")
      const existing = resources.find((item) => key(item.name) === key(input.name))
      if (existing) return { outcome: "existing" as const, resource: { ...existing } }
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
      return { outcome: "created" as const, resource: { ...created } }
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
      return { ...updated }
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
      return { ...claimed }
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
  }

  return { store, resources: () => resources, historyFor: (id: string) => history.get(id) ?? [] }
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

  it("expands accounts inline with an honest placeholder and no fabricated count", async () => {
    const user = userEvent.setup()
    const { store } = fakeResourceStore([resource()])
    render(<ResourcesPage store={store} />)
    await screen.findByRole("list", { name: "Resources" })

    const toggle = screen.getByRole("button", { name: "Show accounts for GitHub Copilot" })
    toggle.focus()
    await user.keyboard("{Enter}")
    const region = screen.getByRole("region", { name: "Accounts for GitHub Copilot" })
    expect(region).toHaveTextContent(/Account records are not available yet/)
    expect(region.textContent).not.toMatch(/\b0\b/)
    expect(toggle).toHaveAttribute("aria-expanded", "true")

    await user.keyboard("{Enter}")
    expect(screen.queryByRole("region", { name: "Accounts for GitHub Copilot" })).toBeNull()
    expect(toggle).toHaveAttribute("aria-expanded", "false")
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
    expect(within(detail).getByText(/Account records are not available yet/)).toBeInTheDocument()
    expect(
      within(detail).getByText(/Merlin does not invent a balance, quota, or reset schedule/),
    ).toBeInTheDocument()
    expect(
      within(detail).getByText(/Resource launch actions are not available yet/),
    ).toBeInTheDocument()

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
})
