import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import {
  MODEL_RELATIONSHIPS,
  MODEL_RELATIONSHIP_LABELS,
  type ModelAssociationCreateInput,
  type ModelAssociationUpdateInput,
  type ModelProjectAssociationSummary,
  type ModelProjectChoice,
  type ModelRelationship,
  type ResourceModelCreateInput,
  type ResourceModelSummary,
  type ResourceModelUpdateInput,
} from "@/resources/model"

export interface ModelActions {
  onUpdate: (modelId: string, input: ResourceModelUpdateInput) => Promise<void>
  onSetActive: (modelId: string, active: boolean) => Promise<void>
  onAddAssociation: (modelId: string, input: ModelAssociationCreateInput) => Promise<void>
  onUpdateAssociation: (
    modelId: string,
    associationId: string,
    input: ModelAssociationUpdateInput,
  ) => Promise<void>
  onRemoveAssociation: (modelId: string, associationId: string) => Promise<void>
}

interface ModelCreateDialogProps {
  resourceName: string
  disabled: boolean
  onCreate: (input: ResourceModelCreateInput) => Promise<void>
}

export function ModelCreateDialog({ resourceName, disabled, onCreate }: ModelCreateDialogProps) {
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const [description, setDescription] = useState("")
  const [pricingNote, setPricingNote] = useState("")
  const [active, setActive] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const busy = disabled || pending

  function reset() {
    setName("")
    setDescription("")
    setPricingNote("")
    setActive(true)
    setError(null)
  }

  async function submit() {
    if (!name.trim()) {
      setError("Enter a model name.")
      return
    }
    setPending(true)
    setError(null)
    try {
      await onCreate({ name, description, pricingNote, active })
      setOpen(false)
      reset()
    } catch {
      setError("Model could not be created. Check the name and descriptive fields.")
    } finally {
      setPending(false)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        setOpen(nextOpen)
        if (!nextOpen) reset()
      }}
      trigger={
        <Button type="button" size="sm" disabled={busy}>
          Add model
        </Button>
      }
      title={`Add model to ${resourceName}`}
      description="Models are a manually curated list. Merlin never fetches a catalogue, provider pricing, or model availability."
      footer={
        <Button type="button" size="sm" onClick={() => void submit()} disabled={busy}>
          Create model
        </Button>
      }
    >
      <div>
        <Label htmlFor="new-model-name">Model name</Label>
        <Input
          id="new-model-name"
          value={name}
          onChange={(event) => {
            setName(event.target.value)
            setError(null)
          }}
          autoComplete="off"
        />
      </div>
      <div>
        <Label htmlFor="new-model-description">Description (optional)</Label>
        <Textarea
          id="new-model-description"
          rows={2}
          value={description}
          onChange={(event) => setDescription(event.target.value)}
        />
      </div>
      <div>
        <Label htmlFor="new-model-pricing-note">Pricing note (optional, descriptive only)</Label>
        <Textarea
          id="new-model-pricing-note"
          rows={2}
          value={pricingNote}
          onChange={(event) => setPricingNote(event.target.value)}
        />
        <p className="merlin-metadata">
          A pricing note is descriptive text. It never becomes a balance, allowance, or usage
          record.
        </p>
      </div>
      <div>
        <Label htmlFor="new-model-active">Active</Label>
        <input
          id="new-model-active"
          type="checkbox"
          checked={active}
          onChange={(event) => setActive(event.target.checked)}
        />
        <p className="merlin-metadata">
          Inactive models stay in the manual list but cannot receive new project associations.
        </p>
      </div>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
    </Dialog>
  )
}

interface ModelsSectionProps {
  resourceName: string
  models: ResourceModelSummary[]
  projects: ModelProjectChoice[]
  busy: boolean
  editable: boolean
  actions: ModelActions
}

export function ModelsSection({
  resourceName,
  models,
  projects,
  busy,
  editable,
  actions,
}: ModelsSectionProps) {
  const [editingModel, setEditingModel] = useState<ResourceModelSummary | null>(null)
  const [editName, setEditName] = useState("")
  const [editDescription, setEditDescription] = useState("")
  const [editPricingNote, setEditPricingNote] = useState("")
  const [associationModel, setAssociationModel] = useState<ResourceModelSummary | null>(null)
  const [editingAssociation, setEditingAssociation] =
    useState<ModelProjectAssociationSummary | null>(null)
  const [associationProjectId, setAssociationProjectId] = useState("")
  const [associationRelationship, setAssociationRelationship] = useState<ModelRelationship>("uses")
  const [associationNotes, setAssociationNotes] = useState("")
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const disabled = busy || pending || !editable
  const availableProjects = projects

  function startEdit(model: ResourceModelSummary) {
    setEditingModel(model)
    setEditName(model.name)
    setEditDescription(model.description)
    setEditPricingNote(model.pricingNote)
    setError(null)
  }

  function startAssociation(
    model: ResourceModelSummary,
    association?: ModelProjectAssociationSummary,
  ) {
    setAssociationModel(model)
    setEditingAssociation(association ?? null)
    setAssociationProjectId(association?.projectId ?? availableProjects[0]?.id ?? "")
    setAssociationRelationship(association?.relationship ?? "uses")
    setAssociationNotes(association?.notes ?? "")
    setError(null)
  }

  async function submitEdit() {
    if (!editingModel) return
    if (!editName.trim()) {
      setError("Enter a model name.")
      return
    }
    setPending(true)
    setError(null)
    try {
      await actions.onUpdate(editingModel.id, {
        name: editName,
        description: editDescription,
        pricingNote: editPricingNote,
      })
      setEditingModel(null)
    } catch {
      setError("Model could not be updated. Check the name and descriptive fields.")
    } finally {
      setPending(false)
    }
  }

  async function changeActive(model: ResourceModelSummary) {
    setPending(true)
    setError(null)
    try {
      await actions.onSetActive(model.id, !model.active)
    } catch {
      setError("Model active state could not be changed.")
    } finally {
      setPending(false)
    }
  }

  async function submitAssociation() {
    if (!associationModel) return
    if (!associationProjectId) {
      setError("Select a project.")
      return
    }
    setPending(true)
    setError(null)
    try {
      if (editingAssociation) {
        await actions.onUpdateAssociation(associationModel.id, editingAssociation.id, {
          relationship: associationRelationship,
          notes: associationNotes,
        })
      } else {
        await actions.onAddAssociation(associationModel.id, {
          projectId: associationProjectId,
          relationship: associationRelationship,
          notes: associationNotes,
        })
      }
      setAssociationModel(null)
      setEditingAssociation(null)
    } catch {
      setError("Project association could not be saved.")
    } finally {
      setPending(false)
    }
  }

  async function removeAssociation(
    model: ResourceModelSummary,
    association: ModelProjectAssociationSummary,
  ) {
    setPending(true)
    setError(null)
    try {
      await actions.onRemoveAssociation(model.id, association.id)
    } catch {
      setError("Project association could not be removed.")
    } finally {
      setPending(false)
    }
  }

  return (
    <section className="merlin-surface" aria-labelledby="resource-models-title">
      <h3 className="merlin-section-title" id="resource-models-title">
        API models
      </h3>
      <p className="merlin-metadata">
        This manually curated list is optional. It is not a live catalogue and never fetches
        provider pricing or availability. A pricing note is descriptive and never becomes a balance.
      </p>
      {availableProjects.length === 0 ? (
        <p className="merlin-metadata">
          No projects exist yet. Create a project before adding a descriptive model association.
        </p>
      ) : null}
      <ul className="merlin-model-list" aria-label={`Models for ${resourceName}`}>
        {models.map((model) => (
          <li className="merlin-model" key={model.id} data-active={model.active}>
            <div className="merlin-model-main">
              <span className="merlin-model-name">{model.name}</span>
              <span
                className="merlin-resource-badge"
                data-kind="model-active"
                data-value={model.active ? "active" : "inactive"}
              >
                {model.active ? "Active" : "Inactive"}
              </span>
              {editable ? (
                <div className="merlin-model-controls">
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    aria-label={`Edit model ${model.name}`}
                    onClick={() => startEdit(model)}
                    disabled={disabled}
                  >
                    Edit
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    aria-label={`${model.active ? "Deactivate" : "Activate"} model ${model.name}`}
                    aria-pressed={model.active}
                    onClick={() => void changeActive(model)}
                    disabled={disabled}
                  >
                    {model.active ? "Deactivate" : "Activate"}
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    aria-label={`Add project association for ${model.name}`}
                    onClick={() => startAssociation(model)}
                    disabled={disabled || !model.active || availableProjects.length === 0}
                  >
                    Add association
                  </Button>
                </div>
              ) : null}
            </div>
            {!model.active ? (
              <p className="merlin-metadata">
                Inactive models stay in this manual list but cannot receive new project
                associations.
              </p>
            ) : null}
            {model.description ? (
              <p className="merlin-model-description">{model.description}</p>
            ) : null}
            {model.pricingNote ? (
              <p className="merlin-model-pricing">
                <span className="merlin-metadata">Pricing note (descriptive): </span>
                {model.pricingNote}
              </p>
            ) : null}
            <div className="merlin-model-associations">
              <h4 className="merlin-model-associations-title">
                Project associations (descriptive)
              </h4>
              <p className="merlin-metadata">
                Associations state that a project uses or prefers this model. They never measure
                consumption, change allowances, or make this resource ready.
              </p>
              {model.associations.length === 0 ? (
                <p className="merlin-metadata">No project associations are recorded.</p>
              ) : (
                <ul
                  className="merlin-model-association-list"
                  aria-label={`Project associations for ${model.name}`}
                >
                  {model.associations.map((association) => (
                    <li className="merlin-model-association" key={association.id}>
                      <span className="merlin-resource-badge" data-kind="descriptive">
                        Descriptive
                      </span>
                      <span>
                        {MODEL_RELATIONSHIP_LABELS[association.relationship]}{" "}
                        {association.projectName}
                      </span>
                      {association.notes ? (
                        <span className="merlin-model-association-notes">{association.notes}</span>
                      ) : null}
                      {editable ? (
                        <>
                          <Button
                            type="button"
                            size="sm"
                            variant="ghost"
                            aria-label={`Edit ${association.projectName} association for ${model.name}`}
                            onClick={() => startAssociation(model, association)}
                            disabled={disabled}
                          >
                            Edit
                          </Button>
                          <Button
                            type="button"
                            size="sm"
                            variant="ghost"
                            aria-label={`Remove ${association.projectName} association for ${model.name}`}
                            onClick={() => void removeAssociation(model, association)}
                            disabled={disabled}
                          >
                            Remove
                          </Button>
                        </>
                      ) : null}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </li>
        ))}
      </ul>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      <Dialog
        open={editingModel !== null}
        onOpenChange={(open) => {
          if (!open) setEditingModel(null)
        }}
        title={`Edit model ${editingModel?.name ?? ""}`}
        description="Model details are manually maintained. They never imply provider verification or measured usage."
        footer={
          <Button type="button" size="sm" onClick={() => void submitEdit()} disabled={disabled}>
            Save model
          </Button>
        }
      >
        <div>
          <Label htmlFor="edit-model-name">Model name</Label>
          <Input
            id="edit-model-name"
            value={editName}
            onChange={(event) => setEditName(event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor="edit-model-description">Description (optional)</Label>
          <Textarea
            id="edit-model-description"
            rows={2}
            value={editDescription}
            onChange={(event) => setEditDescription(event.target.value)}
          />
        </div>
        <div>
          <Label htmlFor="edit-model-pricing-note">Pricing note (optional, descriptive only)</Label>
          <Textarea
            id="edit-model-pricing-note"
            rows={2}
            value={editPricingNote}
            onChange={(event) => setEditPricingNote(event.target.value)}
          />
        </div>
      </Dialog>
      <Dialog
        open={associationModel !== null}
        onOpenChange={(open) => {
          if (!open) {
            setAssociationModel(null)
            setEditingAssociation(null)
          }
        }}
        title={
          editingAssociation
            ? `Edit project association for ${associationModel?.name ?? ""}`
            : `Add project association for ${associationModel?.name ?? ""}`
        }
        description="A project association is descriptive. It never records measured consumption, changes allowances, or affects readiness."
        footer={
          <Button
            type="button"
            size="sm"
            onClick={() => void submitAssociation()}
            disabled={disabled}
          >
            {editingAssociation ? "Save association" : "Add association"}
          </Button>
        }
      >
        <div>
          <Label htmlFor="model-association-project">Project</Label>
          <select
            id="model-association-project"
            className="merlin-select"
            value={associationProjectId}
            onChange={(event) => setAssociationProjectId(event.target.value)}
            disabled={disabled || editingAssociation !== null}
          >
            {availableProjects.length === 0 ? (
              <option value="">No available projects</option>
            ) : null}
            {availableProjects.map((project) => (
              <option key={project.id} value={project.id}>
                {project.name}
              </option>
            ))}
          </select>
          {availableProjects.length === 0 ? (
            <p className="merlin-metadata">
              Create a project before adding a descriptive model association.
            </p>
          ) : null}
        </div>
        <div>
          <Label htmlFor="model-association-relationship">Relationship</Label>
          <select
            id="model-association-relationship"
            className="merlin-select"
            value={associationRelationship}
            onChange={(event) =>
              setAssociationRelationship(event.target.value as ModelRelationship)
            }
            disabled={disabled}
          >
            {MODEL_RELATIONSHIPS.map((relationship) => (
              <option key={relationship} value={relationship}>
                {MODEL_RELATIONSHIP_LABELS[relationship]}
              </option>
            ))}
          </select>
        </div>
        <div>
          <Label htmlFor="model-association-notes">Descriptive notes (optional)</Label>
          <Textarea
            id="model-association-notes"
            rows={2}
            value={associationNotes}
            onChange={(event) => setAssociationNotes(event.target.value)}
          />
          <p className="merlin-metadata">
            Notes about harness preference or project use are descriptive text only. They are never
            measured per-harness consumption.
          </p>
        </div>
      </Dialog>
    </section>
  )
}
