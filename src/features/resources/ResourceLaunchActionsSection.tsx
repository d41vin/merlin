import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  LAUNCH_ACTION_KINDS,
  LAUNCH_ACTION_KIND_LABELS,
  launchActionConfigurationLabel,
  type LaunchActionInput,
  type LaunchActionKind,
  type LaunchActionSummary,
  type LaunchArgument,
} from "@/launch-actions/model"

interface ResourceLaunchActionsSectionProps {
  resourceName: string
  actions: LaunchActionSummary[]
  busy: boolean
  editable: boolean
  onCreate: (input: LaunchActionInput) => Promise<void>
  onUpdate: (actionId: string, input: LaunchActionInput) => Promise<void>
  onSetEnabled: (actionId: string, enabled: boolean) => Promise<void>
  onDelete: (actionId: string) => Promise<void>
  onExecute: (actionId: string) => Promise<void>
}

type FormMode = "create" | "edit" | null

const CONTENT_FREE_SAVE_ERROR =
  "Launch action could not be saved. Check the configuration and try again; no values are logged."
const CONTENT_FREE_LAUNCH_ERROR =
  "The launch action could not be started. No configuration or output was exposed."
const CONTENT_FREE_DELETE_ERROR = "The launch action could not be deleted."

export function ResourceLaunchActionsSection({
  resourceName,
  actions,
  busy,
  editable,
  onCreate,
  onUpdate,
  onSetEnabled,
  onDelete,
  onExecute,
}: ResourceLaunchActionsSectionProps) {
  const [formMode, setFormMode] = useState<FormMode>(null)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [formName, setFormName] = useState("")
  const [formKind, setFormKind] = useState<LaunchActionKind>("application")
  const [formExecutable, setFormExecutable] = useState("")
  const [formArguments, setFormArguments] = useState<LaunchArgument[]>([])
  const [formWorkingDirectory, setFormWorkingDirectory] = useState("")
  const [formUrl, setFormUrl] = useState("")
  const [formFolder, setFormFolder] = useState("")
  const [formError, setFormError] = useState<string | null>(null)
  const [actionError, setActionError] = useState<string | null>(null)
  const [actionMessage, setActionMessage] = useState<string | null>(null)
  const [working, setWorking] = useState(false)
  const [previewing, setPreviewing] = useState<LaunchActionSummary | null>(null)
  const [deleting, setDeleting] = useState<LaunchActionSummary | null>(null)

  const enabledCount = actions.filter((action) => action.enabled).length

  function resetForm() {
    setFormName("")
    setFormKind("application")
    setFormExecutable("")
    setFormArguments([])
    setFormWorkingDirectory("")
    setFormUrl("")
    setFormFolder("")
    setFormError(null)
  }

  function openCreateForm() {
    resetForm()
    setEditingId(null)
    setFormMode("create")
    setActionError(null)
    setActionMessage(null)
  }

  function openEditForm(action: LaunchActionSummary) {
    setEditingId(action.id)
    setFormMode("edit")
    setFormName(action.name)
    setFormKind(action.actionKind)
    setFormExecutable(action.executablePath ?? "")
    setFormArguments(action.arguments.filter((argument) => argument.kind === "literal"))
    setFormWorkingDirectory(action.workingDirectory ?? "")
    setFormUrl(action.url ?? "")
    setFormFolder(action.folderPath ?? "")
    setFormError(null)
    setActionError(null)
    setActionMessage(null)
  }

  function closeForm() {
    setFormMode(null)
    setEditingId(null)
    setFormError(null)
  }

  function updateArgument(index: number, value: string) {
    setFormArguments((current) =>
      current.map((argument, candidateIndex) =>
        candidateIndex === index ? { kind: "literal", value } : argument,
      ),
    )
  }

  function buildInput(): LaunchActionInput | null {
    if (!formName.trim()) {
      setFormError("Enter a name for the launch action.")
      return null
    }
    const argumentsValue = formArguments
      .filter(
        (argument): argument is { kind: "literal"; value: string } => argument.kind === "literal",
      )
      .map((argument) => ({ kind: "literal" as const, value: argument.value }))
    if (argumentsValue.some((argument) => argument.value.length === 0)) {
      setFormError("Literal arguments cannot be empty.")
      return null
    }
    if (formKind === "application" || formKind === "terminal") {
      if (!formExecutable.trim()) {
        setFormError("Enter the path to an existing .exe file.")
        return null
      }
      return {
        name: formName.trim(),
        actionKind: formKind,
        executablePath: formExecutable.trim(),
        arguments: argumentsValue,
        workingDirectory: formWorkingDirectory.trim() || null,
        url: null,
        folderPath: null,
      }
    }
    if (formKind === "url") {
      if (!/^https:\/\//i.test(formUrl.trim())) {
        setFormError("Enter an HTTPS URL.")
        return null
      }
      return {
        name: formName.trim(),
        actionKind: formKind,
        executablePath: null,
        arguments: [],
        workingDirectory: null,
        url: formUrl.trim(),
        folderPath: null,
      }
    }
    if (!formFolder.trim()) {
      setFormError("Enter the path to an existing folder.")
      return null
    }
    return {
      name: formName.trim(),
      actionKind: formKind,
      executablePath: null,
      arguments: [],
      workingDirectory: null,
      url: null,
      folderPath: formFolder.trim(),
    }
  }

  async function handleSaveForm() {
    const input = buildInput()
    if (!input) return
    setWorking(true)
    setFormError(null)
    setActionError(null)
    setActionMessage(null)
    try {
      if (formMode === "create") {
        await onCreate(input)
        setActionMessage("Launch action saved. It is enabled as a declared access route.")
      } else {
        await onUpdate(editingId ?? "", input)
        setActionMessage("Launch action saved.")
      }
      closeForm()
    } catch {
      setFormError(CONTENT_FREE_SAVE_ERROR)
    } finally {
      setWorking(false)
    }
  }

  async function handleToggleEnabled(action: LaunchActionSummary) {
    setWorking(true)
    setActionError(null)
    setActionMessage(null)
    try {
      await onSetEnabled(action.id, !action.enabled)
      setActionMessage(
        action.enabled
          ? `Launch action disabled. It no longer supplies a declared access route for ${resourceName}.`
          : `Launch action enabled. It now supplies a declared access route for ${resourceName}.`,
      )
    } catch {
      setActionError("The launch action enabled state could not be changed.")
    } finally {
      setWorking(false)
    }
  }

  async function handleConfirmLaunch() {
    if (!previewing) return
    setWorking(true)
    setActionError(null)
    setActionMessage(null)
    try {
      await onExecute(previewing.id)
      setActionMessage(
        "Launch requested. Merlin did not record usage, activity, or a balance change.",
      )
      setPreviewing(null)
    } catch {
      setActionError(CONTENT_FREE_LAUNCH_ERROR)
    } finally {
      setWorking(false)
    }
  }

  async function handleDelete() {
    if (!deleting) return
    setWorking(true)
    setActionError(null)
    setActionMessage(null)
    try {
      await onDelete(deleting.id)
      setActionMessage("Launch action deleted. Nothing outside Merlin was changed.")
      setDeleting(null)
    } catch {
      setActionError(CONTENT_FREE_DELETE_ERROR)
    } finally {
      setWorking(false)
    }
  }

  return (
    <section
      className="merlin-launch-actions"
      data-testid="resource-launch-actions-panel"
      aria-labelledby="resource-launch-title"
    >
      <div className="merlin-launch-actions-header">
        <div>
          <h3 className="merlin-section-title" id="resource-launch-title">
            Launch actions
          </h3>
          <p className="merlin-metadata">
            Typed external actions. Executables receive a structured argument array; Merlin never
            interprets a shell command string. Enabled actions are this resource&apos;s declared
            access routes.
          </p>
        </div>
        {editable ? (
          <Button type="button" size="sm" onClick={openCreateForm} disabled={busy || working}>
            New launch action
          </Button>
        ) : null}
      </div>

      <p className="merlin-metadata" data-testid="resource-launch-route-count">
        {enabledCount === 0
          ? "No enabled access route. Readiness cannot be Available without one."
          : `${enabledCount} enabled ${enabledCount === 1 ? "access route" : "access routes"} of ${actions.length}.`}
      </p>

      {!editable ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This resource is archived. Launch actions are read-only until the resource is restored,
          and they are not executed while it is archived.
        </p>
      ) : null}
      {actionMessage ? (
        <p className="merlin-status" data-kind="success" role="status">
          {actionMessage}
        </p>
      ) : null}
      {actionError ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {actionError}
        </p>
      ) : null}

      {actions.length === 0 ? (
        <p className="merlin-reading">
          {editable
            ? "No launch actions yet. Add one to declare an access route for this resource."
            : "No launch actions are recorded for this resource."}
        </p>
      ) : (
        <ul className="merlin-launch-action-list" aria-label="Resource launch actions">
          {actions.map((action) => (
            <li className="merlin-launch-action-row" key={action.id}>
              <div className="merlin-launch-action-summary">
                <span className="merlin-launch-action-name">{action.name}</span>
                <span className="merlin-launch-action-kind">
                  {LAUNCH_ACTION_KIND_LABELS[action.actionKind]}
                </span>
                <span className="merlin-launch-action-config">
                  {launchActionConfigurationLabel(action)}
                </span>
                <span
                  className="merlin-resource-badge"
                  data-kind="readiness"
                  data-value={action.enabled ? "enabled" : "disabled"}
                >
                  {action.enabled ? "Enabled" : "Disabled"}
                </span>
              </div>
              <div className="merlin-launch-action-controls">
                <Button
                  type="button"
                  size="sm"
                  onClick={() => setPreviewing(action)}
                  disabled={busy || working || !action.enabled || !editable}
                  aria-label={`Preview and launch ${action.name}`}
                >
                  Launch
                </Button>
                {editable ? (
                  <>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => void handleToggleEnabled(action)}
                      disabled={busy || working}
                      aria-label={`${action.enabled ? "Disable" : "Enable"} ${action.name}`}
                    >
                      {action.enabled ? "Disable" : "Enable"}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => openEditForm(action)}
                      disabled={busy || working}
                      aria-label={`Edit ${action.name}`}
                    >
                      Edit
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={() => setDeleting(action)}
                      disabled={busy || working}
                      aria-label={`Delete ${action.name}`}
                    >
                      Delete
                    </Button>
                  </>
                ) : null}
              </div>
              {!action.enabled ? (
                <p className="merlin-status" data-kind="warning" role="status">
                  Disabled actions are not launched and do not establish readiness.
                </p>
              ) : null}
            </li>
          ))}
        </ul>
      )}

      <Dialog
        open={formMode !== null}
        onOpenChange={(open) => {
          if (!open) closeForm()
        }}
        title={formMode === "edit" ? "Edit launch action" : "New launch action"}
        description="Store only the configuration. Merlin validates it again before every launch."
        footer={
          <Button type="button" onClick={() => void handleSaveForm()} disabled={busy || working}>
            Save launch action
          </Button>
        }
      >
        <div>
          <Label htmlFor="resource-launch-action-name">Name</Label>
          <Input
            id="resource-launch-action-name"
            value={formName}
            onChange={(event) => setFormName(event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor="resource-launch-action-kind">Action kind</Label>
          <select
            id="resource-launch-action-kind"
            className="merlin-select"
            value={formKind}
            onChange={(event) => setFormKind(event.target.value as LaunchActionKind)}
          >
            {LAUNCH_ACTION_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {LAUNCH_ACTION_KIND_LABELS[kind]}
              </option>
            ))}
          </select>
        </div>

        {formKind === "application" || formKind === "terminal" ? (
          <>
            <div>
              <Label htmlFor="resource-launch-action-executable">Executable path</Label>
              <Input
                id="resource-launch-action-executable"
                value={formExecutable}
                onChange={(event) => setFormExecutable(event.target.value)}
                placeholder="C:\\Tools\\tool.exe"
                autoComplete="off"
              />
              <p className="merlin-metadata">
                An existing canonical .exe path. Shell, script-host, and indirect-shell executables
                are denied.
              </p>
            </div>
            <div>
              <Label htmlFor="resource-launch-action-working-directory">
                Working directory (optional)
              </Label>
              <Input
                id="resource-launch-action-working-directory"
                value={formWorkingDirectory}
                onChange={(event) => setFormWorkingDirectory(event.target.value)}
                placeholder="Defaults to the executable folder"
                autoComplete="off"
              />
            </div>
            <fieldset className="merlin-launch-argument-editor">
              <legend className="merlin-label">Arguments</legend>
              <p className="merlin-metadata">
                Each argument is a literal value passed directly to the executable. The project
                repository path token is not available because a resource has no repository context.
              </p>
              {formArguments.map((argument, index) => (
                <div className="merlin-launch-argument-row" key={index}>
                  <Label htmlFor={`resource-launch-argument-${index}`}>Argument {index + 1}</Label>
                  <Input
                    id={`resource-launch-argument-${index}`}
                    value={argument.kind === "literal" ? argument.value : ""}
                    onChange={(event) => updateArgument(index, event.target.value)}
                    autoComplete="off"
                    maxLength={4096}
                  />
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      setFormArguments((current) =>
                        current.filter((_candidate, candidateIndex) => candidateIndex !== index),
                      )
                    }
                    aria-label={`Remove argument ${index + 1}`}
                  >
                    Remove
                  </Button>
                </div>
              ))}
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() =>
                  setFormArguments((current) => [...current, { kind: "literal", value: "" }])
                }
                disabled={formArguments.length >= 64}
              >
                Add argument
              </Button>
            </fieldset>
          </>
        ) : null}

        {formKind === "url" ? (
          <div>
            <Label htmlFor="resource-launch-action-url">URL</Label>
            <Input
              id="resource-launch-action-url"
              value={formUrl}
              onChange={(event) => setFormUrl(event.target.value)}
              placeholder="https://example.com"
              autoComplete="off"
            />
            <p className="merlin-metadata">
              HTTPS only. Merlin opens this URL with the system browser, never an embedded WebView.
            </p>
          </div>
        ) : null}

        {formKind === "folder" ? (
          <div>
            <Label htmlFor="resource-launch-action-folder">Folder path</Label>
            <Input
              id="resource-launch-action-folder"
              value={formFolder}
              onChange={(event) => setFormFolder(event.target.value)}
              placeholder="C:\\Projects\\example"
              autoComplete="off"
            />
            <p className="merlin-metadata">
              An existing canonical folder. Merlin opens it with the system file manager.
            </p>
          </div>
        ) : null}

        {formError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {formError}
          </p>
        ) : null}
      </Dialog>

      <Dialog
        open={previewing !== null}
        onOpenChange={(open) => {
          if (!open) setPreviewing(null)
        }}
        title={previewing ? `Launch "${previewing.name}"?` : "Launch action"}
        description="Preview of the configured values. Merlin validates them again and starts nothing until you confirm."
        footer={
          <Button
            type="button"
            onClick={() => void handleConfirmLaunch()}
            disabled={busy || working}
          >
            Launch
          </Button>
        }
      >
        {previewing ? (
          <dl className="merlin-launch-confirm-facts">
            <div>
              <dt>Kind</dt>
              <dd>{LAUNCH_ACTION_KIND_LABELS[previewing.actionKind]}</dd>
            </div>
            {previewing.actionKind === "application" || previewing.actionKind === "terminal" ? (
              <>
                <div>
                  <dt>Executable</dt>
                  <dd className="merlin-project-path">{previewing.executablePath}</dd>
                </div>
                <div>
                  <dt>Arguments</dt>
                  <dd>
                    {previewing.arguments.length === 0 ? (
                      "No arguments"
                    ) : (
                      <ol aria-label="Configured launch arguments">
                        {previewing.arguments.map((argument, index) => (
                          <li key={index}>
                            {argument.kind === "literal" ? argument.value : "Repository path token"}
                          </li>
                        ))}
                      </ol>
                    )}
                  </dd>
                </div>
                <div>
                  <dt>Working directory</dt>
                  <dd className="merlin-project-path">
                    {previewing.workingDirectory ?? "Executable folder (default)"}
                  </dd>
                </div>
              </>
            ) : null}
            {previewing.actionKind === "url" ? (
              <div>
                <dt>URL</dt>
                <dd className="merlin-project-path">{previewing.url}</dd>
              </div>
            ) : null}
            {previewing.actionKind === "folder" ? (
              <div>
                <dt>Folder</dt>
                <dd className="merlin-project-path">{previewing.folderPath}</dd>
              </div>
            ) : null}
          </dl>
        ) : null}
      </Dialog>

      <Dialog
        open={deleting !== null}
        onOpenChange={(open) => {
          if (!open) setDeleting(null)
        }}
        title={deleting ? `Delete "${deleting.name}"?` : "Delete launch action"}
        description="Only the stored configuration is removed. No file, folder, URL, or external data is touched."
        footer={
          <Button type="button" onClick={() => void handleDelete()} disabled={busy || working}>
            Delete launch action
          </Button>
        }
      >
        <p className="merlin-metadata">This cannot be undone inside Merlin.</p>
      </Dialog>
    </section>
  )
}
