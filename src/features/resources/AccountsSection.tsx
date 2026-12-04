import { useEffect, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import { ApiKeysSection, type ApiKeyActions } from "@/features/resources/ApiKeysSection"
import {
  ResourceAttachmentsSection,
  type ResourceAttachmentStore,
} from "@/features/resources/ResourceAttachmentsSection"
import {
  ACCOUNT_STATUSES,
  ACCOUNT_STATUS_LABELS,
  type AccountStatus,
  type ApiKeySummary,
  type ResourceAccountCreateInput,
  type ResourceAccountSummary,
  type ResourceAccountUpdateInput,
  type ResourceDetail,
} from "@/resources/model"
import type { ResourceStore } from "@/resources/store"

interface AccountsSectionProps {
  resourceName: string
  accounts: ResourceAccountSummary[]
  apiKeys: ApiKeySummary[]
  apiKeyActions: ApiKeyActions
  attachmentsStore?: ResourceAttachmentStore
  busy: boolean
  editable: boolean
  showHeading?: boolean
  onCreate: (input: ResourceAccountCreateInput) => Promise<void>
  onUpdate: (accountId: string, input: ResourceAccountUpdateInput) => Promise<void>
  onStatus: (accountId: string, status: AccountStatus) => Promise<void>
}

export function AccountsSection({
  resourceName,
  accounts,
  apiKeys,
  apiKeyActions,
  attachmentsStore,
  busy,
  editable,
  showHeading = true,
  onCreate,
  onUpdate,
  onStatus,
}: AccountsSectionProps) {
  const [createOpen, setCreateOpen] = useState(false)
  const [newLabel, setNewLabel] = useState("")
  const [newEmail, setNewEmail] = useState("")
  const [newNotes, setNewNotes] = useState("")
  const [newStatus, setNewStatus] = useState<AccountStatus>("active")
  const [editingId, setEditingId] = useState<string | null>(null)
  const [editLabel, setEditLabel] = useState("")
  const [editEmail, setEditEmail] = useState("")
  const [editNotes, setEditNotes] = useState("")
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const disabled = busy || pending

  useEffect(() => {
    if (!createOpen) return
    setNewLabel("")
    setNewEmail("")
    setNewNotes("")
    setNewStatus("active")
    setError(null)
  }, [createOpen])

  function startEdit(account: ResourceAccountSummary) {
    setEditingId(account.id)
    setEditLabel(account.label)
    setEditEmail(account.email ?? "")
    setEditNotes(account.notes)
    setError(null)
  }

  async function submitCreate() {
    if (!newLabel.trim()) {
      setError("Enter an account label.")
      return
    }
    setPending(true)
    setError(null)
    try {
      await onCreate({
        label: newLabel,
        email: newEmail.trim() ? newEmail : null,
        notes: newNotes,
        status: newStatus,
      })
      setCreateOpen(false)
    } catch {
      setError("Account could not be created. Check the label, email, and status.")
    } finally {
      setPending(false)
    }
  }

  async function submitEdit(accountId: string) {
    if (!editLabel.trim()) {
      setError("Enter an account label.")
      return
    }
    setPending(true)
    setError(null)
    try {
      await onUpdate(accountId, {
        label: editLabel,
        email: editEmail.trim() ? editEmail : null,
        notes: editNotes,
      })
      setEditingId(null)
    } catch {
      setError("Account could not be updated. Check the label and email.")
    } finally {
      setPending(false)
    }
  }

  async function changeStatus(accountId: string, status: AccountStatus) {
    setPending(true)
    setError(null)
    try {
      await onStatus(accountId, status)
    } catch {
      setError("Account status could not be changed.")
    } finally {
      setPending(false)
    }
  }

  return (
    <section
      className="merlin-surface"
      aria-labelledby={showHeading ? "resource-accounts-title" : undefined}
      aria-label={showHeading ? undefined : `Account list for ${resourceName}`}
    >
      {showHeading ? (
        <h3 className="merlin-section-title" id="resource-accounts-title">
          Accounts
        </h3>
      ) : null}
      <p className="merlin-metadata">
        Only an Active account can positively establish an account route. Idle, Unassigned, and
        Archived accounts remain visible but do not establish readiness. An account status never
        changes an allowance status or balance.
      </p>
      {accounts.length === 0 ? (
        <p className="merlin-reading">
          No accounts recorded. An account is optional; email is optional too.
        </p>
      ) : (
        <ul className="merlin-account-list" aria-label="Resource accounts">
          {accounts.map((account) => (
            <li key={account.id} className="merlin-account" data-account-status={account.status}>
              <div className="merlin-account-main">
                <span className="merlin-account-label">{account.label}</span>
                <span
                  className="merlin-resource-badge"
                  data-kind="account"
                  data-value={account.status}
                >
                  {ACCOUNT_STATUS_LABELS[account.status]}
                </span>
                {account.email ? (
                  <span className="merlin-account-email">{account.email}</span>
                ) : null}
                <div className="merlin-account-controls">
                  <Label
                    htmlFor={`account-status-${account.id}`}
                    className="merlin-visually-hidden"
                  >
                    Status for {account.label}
                  </Label>
                  <select
                    id={`account-status-${account.id}`}
                    className="merlin-select"
                    value={account.status}
                    disabled={disabled || !editable}
                    onChange={(event) =>
                      void changeStatus(account.id, event.target.value as AccountStatus)
                    }
                  >
                    {ACCOUNT_STATUSES.map((status) => (
                      <option key={status} value={status}>
                        {ACCOUNT_STATUS_LABELS[status]}
                      </option>
                    ))}
                  </select>
                  {editable ? (
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      aria-label={`Edit account ${account.label}`}
                      aria-expanded={editingId === account.id}
                      onClick={() =>
                        editingId === account.id ? setEditingId(null) : startEdit(account)
                      }
                      disabled={disabled}
                    >
                      {editingId === account.id ? "Cancel edit" : "Edit"}
                    </Button>
                  ) : null}
                </div>
              </div>
              {account.notes ? <p className="merlin-account-notes">{account.notes}</p> : null}
              <ApiKeysSection
                account={account}
                keys={apiKeys.filter((key) => key.accountId === account.id)}
                editable={editable}
                busy={busy}
                actions={apiKeyActions}
              />
              {attachmentsStore ? (
                <ResourceAttachmentsSection
                  resourceId={account.resourceId}
                  accountId={account.id}
                  ownerLabel={`account ${account.label} in ${resourceName}`}
                  store={attachmentsStore}
                  editable={editable}
                  busy={busy}
                />
              ) : null}
              {editingId === account.id ? (
                <form
                  className="merlin-account-edit"
                  aria-label={`Edit account ${account.label}`}
                  onSubmit={(event) => {
                    event.preventDefault()
                    void submitEdit(account.id)
                  }}
                >
                  <div>
                    <Label htmlFor={`account-edit-label-${account.id}`}>Account label</Label>
                    <Input
                      id={`account-edit-label-${account.id}`}
                      value={editLabel}
                      onChange={(event) => setEditLabel(event.target.value)}
                      autoComplete="off"
                    />
                  </div>
                  <div>
                    <Label htmlFor={`account-edit-email-${account.id}`}>Email (optional)</Label>
                    <Input
                      id={`account-edit-email-${account.id}`}
                      value={editEmail}
                      onChange={(event) => setEditEmail(event.target.value)}
                      autoComplete="off"
                    />
                  </div>
                  <div>
                    <Label htmlFor={`account-edit-notes-${account.id}`}>Notes</Label>
                    <Textarea
                      id={`account-edit-notes-${account.id}`}
                      rows={2}
                      value={editNotes}
                      onChange={(event) => setEditNotes(event.target.value)}
                    />
                  </div>
                  <div>
                    <Button type="submit" size="sm" disabled={disabled}>
                      Save account
                    </Button>
                  </div>
                </form>
              ) : null}
            </li>
          ))}
        </ul>
      )}
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      {editable ? (
        <Dialog
          open={createOpen}
          onOpenChange={setCreateOpen}
          trigger={
            <Button type="button" size="sm" disabled={disabled}>
              Add account
            </Button>
          }
          title={`Add account to ${resourceName}`}
          description="Email is optional. Account status is independent from ownership and allowance status."
          footer={
            <Button type="button" size="sm" onClick={() => void submitCreate()} disabled={disabled}>
              Create account
            </Button>
          }
        >
          <div>
            <Label htmlFor="new-account-label">Account label</Label>
            <Input
              id="new-account-label"
              value={newLabel}
              onChange={(event) => setNewLabel(event.target.value)}
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor="new-account-email">Email (optional)</Label>
            <Input
              id="new-account-email"
              value={newEmail}
              onChange={(event) => setNewEmail(event.target.value)}
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor="new-account-status">Account status</Label>
            <select
              id="new-account-status"
              className="merlin-select"
              value={newStatus}
              onChange={(event) => setNewStatus(event.target.value as AccountStatus)}
            >
              {ACCOUNT_STATUSES.filter((status) => status !== "archived").map((status) => (
                <option key={status} value={status}>
                  {ACCOUNT_STATUS_LABELS[status]}
                </option>
              ))}
            </select>
          </div>
          <div>
            <Label htmlFor="new-account-notes">Notes</Label>
            <Textarea
              id="new-account-notes"
              rows={3}
              value={newNotes}
              onChange={(event) => setNewNotes(event.target.value)}
            />
          </div>
          {error ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {error}
            </p>
          ) : null}
        </Dialog>
      ) : null}
    </section>
  )
}

export function ResourceAccountsPreview({
  store,
  resourceId,
  resourceName,
}: {
  store: ResourceStore
  resourceId: string
  resourceName: string
}) {
  const [state, setState] = useState<"loading" | "ready" | "error">("loading")
  const [detail, setDetail] = useState<ResourceDetail | null>(null)

  useEffect(() => {
    let active = true
    setState("loading")
    setDetail(null)
    store
      .get(resourceId)
      .then((loaded) => {
        if (!active) return
        setDetail(loaded)
        setState("ready")
      })
      .catch(() => {
        if (!active) return
        setState("error")
      })
    return () => {
      active = false
    }
  }, [store, resourceId])

  if (state === "loading") {
    return (
      <p className="merlin-status" data-kind="pending" role="status">
        Loading accounts
      </p>
    )
  }
  if (state === "error") {
    return (
      <p className="merlin-status" data-kind="error" role="alert">
        Accounts could not be loaded.
      </p>
    )
  }
  if (!detail) return null
  return (
    <div className="merlin-resource-accounts-preview">
      <AccountsSection
        resourceName={resourceName}
        accounts={detail.accounts}
        apiKeys={detail.apiKeys}
        apiKeyActions={{
          onCreate: async () => undefined,
          onUpdateLabel: async () => undefined,
          onArchive: async () => undefined,
          onReveal: async () => {
            throw new Error("API keys are read-only in the preview")
          },
          onHide: async () => {
            throw new Error("API keys are read-only in the preview")
          },
          onCopy: async () => undefined,
        }}
        busy={false}
        editable={false}
        showHeading={false}
        onCreate={async () => undefined}
        onUpdate={async () => undefined}
        onStatus={async () => undefined}
      />
      <p className="merlin-metadata">
        Open the resource to add accounts or edit account details and allowances.
      </p>
    </div>
  )
}
