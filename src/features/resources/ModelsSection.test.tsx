import { render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import {
  ModelCreateDialog,
  ModelsSection,
  type ModelActions,
} from "@/features/resources/ModelsSection"
import type {
  ModelAssociationCreateInput,
  ModelAssociationUpdateInput,
  ModelProjectAssociationSummary,
  ModelProjectChoice,
  ResourceModelSummary,
  ResourceModelUpdateInput,
} from "@/resources/model"

function model(overrides: Partial<ResourceModelSummary> = {}): ResourceModelSummary {
  return {
    id: "model-sonnet",
    resourceId: "resource-claude",
    name: "Claude Sonnet",
    description: "General-purpose coding model",
    pricingNote: "$3 per million input tokens",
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
    id: "association-merlin",
    modelId: "model-sonnet",
    projectId: "project-merlin",
    projectName: "Merlin",
    relationship: "uses",
    notes: "Used through the coding harness",
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function actions(): ModelActions {
  return {
    onUpdate: vi.fn(async () => undefined),
    onSetActive: vi.fn(async () => undefined),
    onAddAssociation: vi.fn(async () => undefined),
    onUpdateAssociation: vi.fn(async () => undefined),
    onRemoveAssociation: vi.fn(async () => undefined),
  }
}

const projects: ModelProjectChoice[] = [
  { id: "project-merlin", name: "Merlin" },
  { id: "project-other", name: "Other project" },
]

describe("models section", () => {
  it("shows active state, descriptive pricing, and descriptive project associations", () => {
    render(
      <ModelsSection
        resourceName="Claude"
        models={[
          model({ associations: [association()] }),
          model({ id: "model-old", name: "Old model", active: false, pricingNote: "" }),
        ]}
        projects={projects}
        busy={false}
        editable
        actions={actions()}
      />,
    )

    const list = screen.getByRole("list", { name: "Models for Claude" })
    expect(within(list).getByText("Claude Sonnet")).toBeInTheDocument()
    expect(within(list).getByText("Old model")).toBeInTheDocument()
    expect(within(list).getByText("Active")).toBeInTheDocument()
    expect(within(list).getByText("Inactive")).toBeInTheDocument()
    expect(
      screen.getByRole("button", { name: "Add project association for Old model" }),
    ).toBeDisabled()
    expect(within(list).getByText("Pricing note (descriptive):")).toBeInTheDocument()
    expect(within(list).getByText("$3 per million input tokens")).toBeInTheDocument()
    expect(
      within(list).getAllByRole("heading", { name: "Project associations (descriptive)" }),
    ).toHaveLength(2)
    expect(within(list).getByText("Descriptive")).toBeInTheDocument()
    expect(within(list).getByText("Uses Merlin")).toBeInTheDocument()
    expect(within(list).getByText("Used through the coding harness")).toBeInTheDocument()
    expect(list.textContent).not.toContain("remaining")
    expect(list.textContent).not.toContain("Verify balance")
  })

  it("creates a model through a keyboard-operable named dialog", async () => {
    const user = userEvent.setup()
    const onCreate = vi.fn(async () => undefined)
    render(<ModelCreateDialog resourceName="Claude" disabled={false} onCreate={onCreate} />)

    const trigger = screen.getByRole("button", { name: "Add model" })
    trigger.focus()
    await user.keyboard("{Enter}")

    await user.type(await screen.findByLabelText("Model name"), "Opus")
    await user.type(screen.getByLabelText("Description (optional)"), "Deep reasoning model")
    await user.type(
      screen.getByLabelText("Pricing note (optional, descriptive only)"),
      "Manual price note",
    )
    await user.click(screen.getByLabelText("Active"))
    await user.click(screen.getByRole("button", { name: "Create model" }))

    await waitFor(() =>
      expect(onCreate).toHaveBeenCalledWith({
        name: "Opus",
        description: "Deep reasoning model",
        pricingNote: "Manual price note",
        active: false,
      }),
    )
  })

  it("edits a model and toggles active state by keyboard", async () => {
    const user = userEvent.setup()
    const modelActions = actions()
    render(
      <ModelsSection
        resourceName="Claude"
        models={[model()]}
        projects={projects}
        busy={false}
        editable
        actions={modelActions}
      />,
    )

    const edit = screen.getByRole("button", { name: "Edit model Claude Sonnet" })
    edit.focus()
    await user.keyboard("{Enter}")
    const name = await screen.findByLabelText("Model name")
    await user.clear(name)
    await user.type(name, "Claude Opus")
    await user.click(screen.getByRole("button", { name: "Save model" }))
    await waitFor(() =>
      expect(modelActions.onUpdate).toHaveBeenCalledWith("model-sonnet", {
        name: "Claude Opus",
        description: "General-purpose coding model",
        pricingNote: "$3 per million input tokens",
      } satisfies ResourceModelUpdateInput),
    )

    const deactivate = screen.getByRole("button", { name: "Deactivate model Claude Sonnet" })
    expect(deactivate).toHaveAttribute("aria-pressed", "true")
    await user.click(deactivate)
    expect(modelActions.onSetActive).toHaveBeenCalledWith("model-sonnet", false)
  })

  it("adds, edits, and removes descriptive associations with accessible names", async () => {
    const user = userEvent.setup()
    const modelActions = actions()
    render(
      <ModelsSection
        resourceName="Claude"
        models={[model({ associations: [association()] })]}
        projects={projects}
        busy={false}
        editable
        actions={modelActions}
      />,
    )

    const addAssociation = screen.getByRole("button", {
      name: "Add project association for Claude Sonnet",
    })
    addAssociation.focus()
    await user.keyboard("{Enter}")
    expect(await screen.findByLabelText("Project")).toBeInTheDocument()
    await user.selectOptions(screen.getByLabelText("Project"), "project-other")
    await user.selectOptions(screen.getByLabelText("Relationship"), "prefers")
    await user.type(screen.getByLabelText("Descriptive notes (optional)"), "Preferred harness")
    await user.click(screen.getByRole("button", { name: "Add association" }))
    await waitFor(() =>
      expect(modelActions.onAddAssociation).toHaveBeenCalledWith("model-sonnet", {
        projectId: "project-other",
        relationship: "prefers",
        notes: "Preferred harness",
      } satisfies ModelAssociationCreateInput),
    )

    await user.click(
      screen.getByRole("button", { name: "Edit Merlin association for Claude Sonnet" }),
    )
    await user.selectOptions(screen.getByLabelText("Relationship"), "prefers")
    await user.click(screen.getByRole("button", { name: "Save association" }))
    await waitFor(() =>
      expect(modelActions.onUpdateAssociation).toHaveBeenCalledWith(
        "model-sonnet",
        "association-merlin",
        {
          relationship: "prefers",
          notes: "Used through the coding harness",
        } satisfies ModelAssociationUpdateInput,
      ),
    )

    const removeAssociation = screen.getByRole("button", {
      name: "Remove Merlin association for Claude Sonnet",
    })
    removeAssociation.focus()
    await user.keyboard("{Enter}")
    await waitFor(() =>
      expect(modelActions.onRemoveAssociation).toHaveBeenCalledWith(
        "model-sonnet",
        "association-merlin",
      ),
    )
  })

  it("keeps model creation and association editing read-only when not editable", () => {
    render(
      <ModelsSection
        resourceName="Claude"
        models={[model({ associations: [association()] })]}
        projects={projects}
        busy={false}
        editable={false}
        actions={actions()}
      />,
    )
    expect(screen.queryByRole("button", { name: "Edit model Claude Sonnet" })).toBeNull()
    expect(screen.queryByRole("button", { name: /association for Claude Sonnet/ })).toBeNull()
  })
})
