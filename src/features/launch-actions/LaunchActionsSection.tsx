import { useEffect, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  actionRequiresRepository,
  LAUNCH_ACTION_KINDS,
  LAUNCH_ACTION_KIND_LABELS,
  launchActionConfigurationLabel,
  launchArgumentLabel,
  type LaunchActionInput,
  type LaunchActionKind,
  type LaunchActionSummary,
  type LaunchArgument,
} from "@/launch-actions/model"
import type { LaunchActionStore } from "@/launch-actions/store"

interface LaunchActionsSectionProps {
  store: LaunchActionStore
  projectId: string
  repositoryAvailable: boolean
  readOnly: boolean
}

type LoadState = "loading" | "ready" | "error"
type FormMode = "create" | "edit" | null

export function LaunchActionsSection(props: LaunchActionsSectionProps) {
  if (props.store.kind === "browser-unavailable") {
    return (
      <section className="merlin-launch-actions" data-testid="launch-actions-panel">
        <h3 className="merlin-label">Launch actions</h3>
        <p className="merlin-status" data-kind="warning" role="status">
          Launch actions are only available in the Merlin desktop application. No browser storage is
          used.
        </p>
      </section>
    )
  }
  return <NativeLaunchActionsSection {...props} />
}

function NativeLaunchActionsSection({
  store,
  projectId,
  repositoryAvailable,
  readOnly,
}: LaunchActionsSectionProps) {
  const [actions, setActions] = useState<LaunchActionSummary[] | null>(null)
  const [loadState, setLoadState] = useState<LoadState>("loading")
  const [reloadKey, setReloadKey] = useState(0)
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
  const [busy, setBusy] = useState(false)
  const [confirming, setConfirming] = useState<LaunchActionSummary | null>(null)
  const [deleting, setDeleting] = useState<LaunchActionSummary | null>(null)

  useEffect(() => {
    let active = true
    setLoadState("loading")
    setActions(null)
    store
      .list(projectId)
      .then((list) => {
        if (!active) return
        setActions(list)
        setLoadState("ready")
      })
      .catch(() => {
        if (active) setLoadState("error")
      })
    return () => {
      active = false
    }
  }, [store, projectId, reloadKey])

  useEffect(() => {
    setFormMode(null)
    setEditingId(null)
    setConfirming(null)
    setDeleting(null)
    setActionError(null)
    setActionMessage(null)
  }, [projectId])

  useEffect(() => {
    if (readOnly) {
      setFormMode(null)
      setEditingId(null)
      setConfirming(null)
      setDeleting(null)
    }
  }, [readOnly])

  function refreshList() {
    setReloadKey((key) => key + 1)
  }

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
  }

  function openEditForm(action: LaunchActionSummary) {
    setEditingId(action.id)
    setFormMode("edit")
    setFormName(action.name)
    setFormKind(action.actionKind)
    setFormExecutable(action.executablePath ?? "")
    setFormArguments(action.arguments.map((argument) => ({ ...argument })))
    setFormWorkingDirectory(action.workingDirectory ?? "")
    setFormUrl(action.url ?? "")
    setFormFolder(action.folderPath ?? "")
    setFormError(null)
  }

  function closeForm() {
    setFormMode(null)
    setEditingId(null)
    setFormError(null)
  }

  function updateArgument(index: number, argument: LaunchArgument) {
    setFormArguments((current) =>
      current.map((candidate, candidateIndex) => (candidateIndex === index ? argument : candidate)),
    )
  }

  function buildInput(): LaunchActionInput | null {
    if (!formName.trim()) {
      setFormError("Enter a name for the launch action.")
      return null
    }
    const argumentsValue = formArguments.map((argument) => ({ ...argument }))
    if (
      argumentsValue.some((argument) => argument.kind === "literal" && argument.value.length === 0)
    ) {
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
    setBusy(true)
    setFormError(null)
    setActionError(null)
    setActionMessage(null)
    try {
      if (formMode === "create") {
        await store.create(projectId, input)
      } else {
        await store.update(editingId ?? "", input)
      }
      closeForm()
      setActionMessage("Launch action saved.")
      refreshList()
    } catch {
      setFormError(
        "Launch action could not be saved. Check the configuration and try again; no values are logged.",
      )
    } finally {
      setBusy(false)
    }
  }

  async function handleConfirmLaunch() {
    if (!confirming) return
    if (actionRequiresRepository(confirming) && !repositoryAvailable) {
      setActionError(
        "This action needs the project repository path, but the project has no available repository.",
      )
      setConfirming(null)
      return
    }
    setBusy(true)
    setActionError(null)
    setActionMessage(null)
    try {
      await store.execute(confirming.id)
      setActionMessage("Launch requested.")
      setConfirming(null)
    } catch {
      setActionError(
        "The launch action could not be started. No configuration or output was exposed.",
      )
    } finally {
      setBusy(false)
    }
  }

  async function handleDelete() {
    if (!deleting) return
    setBusy(true)
    setActionError(null)
    setActionMessage(null)
    try {
      await store.delete(deleting.id)
      setActionMessage("Launch action deleted. Nothing outside Merlin was changed.")
      setDeleting(null)
      refreshList()
    } catch {
      setActionError("The launch action could not be deleted.")
    } finally {
      setBusy(false)
    }
  }

  const repositoryBlocked =
    confirming !== null && actionRequiresRepository(confirming) && !repositoryAvailable

  return (
    <section
      className="merlin-launch-actions"
      data-testid="launch-actions-panel"
      aria-labelledby="project-launch-actions-title"
    >
      <div className="merlin-launch-actions-header">
        <div>
          <h3 className="merlin-label" id="project-launch-actions-title">
            Launch actions
          </h3>
          <p className="merlin-metadata">
            External tools, URLs, and folders. Executables receive a typed argument array; Merlin
            never interprets a shell command string.
          </p>
        </div>
        {!readOnly ? (
          <Button type="button" size="sm" onClick={openCreateForm}>
            New launch action
          </Button>
        ) : null}
      </div>

      {readOnly ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This project is archived. Launch actions are read-only until the project is restored;
          nothing is deleted.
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

      {loadState === "loading" ? (
        <p className="merlin-status" data-kind="pending" role="status">
          Loading launch actions
        </p>
      ) : loadState === "error" ? (
        <p className="merlin-status" data-kind="error" role="alert">
          Launch actions could not be loaded.
        </p>
      ) : actions && actions.length === 0 ? (
        <p className="merlin-metadata">
          {readOnly ? "No launch actions are recorded for this project." : "No launch actions yet."}
        </p>
      ) : (
        <ul className="merlin-launch-action-list" aria-label="Configured launch actions">
          {actions?.map((action) => {
            const needsRepository = actionRequiresRepository(action)
            const blocked = needsRepository && !repositoryAvailable
            return (
              <li className="merlin-launch-action-row" key={action.id}>
                <div className="merlin-launch-action-summary">
                  <span className="merlin-launch-action-name">{action.name}</span>
                  <span className="merlin-launch-action-kind">
                    {LAUNCH_ACTION_KIND_LABELS[action.actionKind]}
                  </span>
                  <span className="merlin-launch-action-config">
                    {launchActionConfigurationLabel(action)}
                  </span>
                  {needsRepository ? (
                    <span
                      className="merlin-launch-argument-token"
                      title="Resolved to the project repository path at launch"
                    >
                      Uses repository path token
                    </span>
                  ) : null}
                </div>
                <div className="merlin-launch-action-controls">
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => setConfirming(action)}
                    disabled={readOnly || busy || blocked}
                    aria-label={`Launch ${action.name}`}
                  >
                    Launch
                  </Button>
                  {!readOnly ? (
                    <>
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        onClick={() => openEditForm(action)}
                        disabled={busy}
                        aria-label={`Edit ${action.name}`}
                      >
                        Edit
                      </Button>
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => setDeleting(action)}
                        disabled={busy}
                        aria-label={`Delete ${action.name}`}
                      >
                        Delete
                      </Button>
                    </>
                  ) : null}
                </div>
                {blocked ? (
                  <p className="merlin-status" data-kind="warning" role="status">
                    This action needs the repository path token, but the project repository is not
                    available. URL and folder actions still work without a repository.
                  </p>
                ) : null}
              </li>
            )
          })}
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
          <Button type="button" onClick={() => void handleSaveForm()} disabled={busy}>
            Save launch action
          </Button>
        }
      >
        <div>
          <Label htmlFor="launch-action-name">Name</Label>
          <Input
            id="launch-action-name"
            value={formName}
            onChange={(event) => setFormName(event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor="launch-action-kind">Action kind</Label>
          <select
            id="launch-action-kind"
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
              <Label htmlFor="launch-action-executable">Executable path</Label>
              <Input
                id="launch-action-executable"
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
              <Label htmlFor="launch-action-working-directory">Working directory (optional)</Label>
              <Input
                id="launch-action-working-directory"
                value={formWorkingDirectory}
                onChange={(event) => setFormWorkingDirectory(event.target.value)}
                placeholder="Defaults to the executable folder"
                autoComplete="off"
              />
            </div>
            <fieldset className="merlin-launch-argument-editor">
              <legend className="merlin-label">Arguments</legend>
              <p className="merlin-metadata">
                Each argument is a literal value or an explicit repository path token. Arguments are
                passed directly; no shell parser or placeholder replacement is used.
              </p>
              {formArguments.map((argument, index) => (
                <div className="merlin-launch-argument-row" key={index}>
                  <Label htmlFor={`launch-argument-kind-${index}`}>Argument {index + 1} type</Label>
                  <select
                    id={`launch-argument-kind-${index}`}
                    className="merlin-select"
                    value={argument.kind}
                    onChange={(event) =>
                      updateArgument(
                        index,
                        event.target.value === "repository_path"
                          ? { kind: "repository_path" }
                          : { kind: "literal", value: "" },
                      )
                    }
                  >
                    <option value="literal">Literal</option>
                    <option value="repository_path">Repository path token</option>
                  </select>
                  {argument.kind === "literal" ? (
                    <>
                      <Label htmlFor={`launch-argument-value-${index}`}>
                        Argument {index + 1} literal
                      </Label>
                      <Input
                        id={`launch-argument-value-${index}`}
                        value={argument.value}
                        onChange={(event) =>
                          updateArgument(index, { kind: "literal", value: event.target.value })
                        }
                        autoComplete="off"
                        maxLength={4096}
                      />
                    </>
                  ) : (
                    <span className="merlin-launch-argument-token">
                      Resolved to the canonical project repository path at launch.
                    </span>
                  )}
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
            <Label htmlFor="launch-action-url">URL</Label>
            <Input
              id="launch-action-url"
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
            <Label htmlFor="launch-action-folder">Folder path</Label>
            <Input
              id="launch-action-folder"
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
        open={confirming !== null}
        onOpenChange={(open) => {
          if (!open) setConfirming(null)
        }}
        title={confirming ? `Launch "${confirming.name}"?` : "Launch action"}
        description="Review the stored configuration before Merlin starts anything."
        footer={
          <Button
            type="button"
            onClick={() => void handleConfirmLaunch()}
            disabled={busy || repositoryBlocked}
          >
            Launch
          </Button>
        }
      >
        {confirming ? (
          <>
            {repositoryBlocked ? (
              <p className="merlin-status" data-kind="warning" role="status">
                This action needs the project repository path, but the project has no available
                repository. It will not partially execute.
              </p>
            ) : null}
            <dl className="merlin-launch-confirm-facts">
              <div>
                <dt>Kind</dt>
                <dd>{LAUNCH_ACTION_KIND_LABELS[confirming.actionKind]}</dd>
              </div>
              {confirming.actionKind === "application" || confirming.actionKind === "terminal" ? (
                <>
                  <div>
                    <dt>Executable</dt>
                    <dd className="merlin-project-path">{confirming.executablePath}</dd>
                  </div>
                  <div>
                    <dt>Arguments</dt>
                    <dd>
                      {confirming.arguments.length === 0 ? (
                        "No arguments"
                      ) : (
                        <ul aria-label="Launch arguments">
                          {confirming.arguments.map((argument, index) => (
                            <li key={index}>{launchArgumentLabel(argument)}</li>
                          ))}
                        </ul>
                      )}
                    </dd>
                  </div>
                  <div>
                    <dt>Working directory</dt>
                    <dd className="merlin-project-path">
                      {confirming.workingDirectory ?? "Executable folder (default)"}
                    </dd>
                  </div>
                </>
              ) : null}
              {confirming.actionKind === "url" ? (
                <div>
                  <dt>URL</dt>
                  <dd className="merlin-project-path">{confirming.url}</dd>
                </div>
              ) : null}
              {confirming.actionKind === "folder" ? (
                <div>
                  <dt>Folder</dt>
                  <dd className="merlin-project-path">{confirming.folderPath}</dd>
                </div>
              ) : null}
            </dl>
          </>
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
          <Button type="button" onClick={() => void handleDelete()} disabled={busy}>
            Delete launch action
          </Button>
        }
      >
        <p className="merlin-metadata">This cannot be undone inside Merlin.</p>
      </Dialog>
    </section>
  )
}
