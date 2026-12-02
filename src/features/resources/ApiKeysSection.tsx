import { useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import type {
  ApiKeyCreateInput,
  ApiKeyReveal,
  ApiKeySummary,
  ResourceAccountSummary,
} from "@/resources/model"

export interface ApiKeyActions {
  onCreate: (accountId: string, input: ApiKeyCreateInput) => Promise<void>
  onUpdateLabel: (accountId: string, keyId: string, label: string) => Promise<void>
  onArchive: (accountId: string, keyId: string) => Promise<void>
  onReveal: (accountId: string, keyId: string) => Promise<ApiKeyReveal>
  onHide: (accountId: string, keyId: string) => Promise<ApiKeySummary>
  onCopy: (accountId: string, keyId: string) => Promise<void>
}

interface ApiKeysSectionProps {
  account: ResourceAccountSummary
  keys: ApiKeySummary[]
  editable: boolean
  busy: boolean
  actions: ApiKeyActions
}

const GENERIC_MASK = "••••••••"

export function ApiKeysSection({ account, keys, editable, busy, actions }: ApiKeysSectionProps) {
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [status, setStatus] = useState<string | null>(null)
  const [createOpen, setCreateOpen] = useState(false)
  const [newLabel, setNewLabel] = useState("")
  const [newMask, setNewMask] = useState("")
  const [newSecret, setNewSecret] = useState("")
  const [createError, setCreateError] = useState<string | null>(null)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [editLabel, setEditLabel] = useState("")
  const [archiveTarget, setArchiveTarget] = useState<ApiKeySummary | null>(null)
  const [revealedId, setRevealedId] = useState<string | null>(null)
  const secretRef = useRef<string | null>(null)

  const disabled = busy || pending
  const canManage = editable && account.status !== "archived"
  const keySignature = keys.map((key) => `${key.id}:${key.archivedAt ?? ""}`).join("|")

  useEffect(() => {
    return () => {
      secretRef.current = null
    }
  }, [])

  useEffect(() => {
    secretRef.current = null
    setRevealedId(null)
  }, [account.id, keySignature])

  useEffect(() => {
    if (createOpen) return
    setNewLabel("")
    setNewMask("")
    setNewSecret("")
    setCreateError(null)
  }, [createOpen])

  function clearRevealed() {
    secretRef.current = null
    setRevealedId(null)
  }

  async function submitCreate() {
    if (!newLabel.trim()) {
      setCreateError("Enter an API key label.")
      return
    }
    if (!newSecret.trim()) {
      setCreateError("Enter the API key value.")
      return
    }
    setPending(true)
    setCreateError(null)
    setError(null)
    setStatus(null)
    try {
      await actions.onCreate(account.id, {
        label: newLabel,
        maskedIdentifier: newMask.trim() ? newMask : null,
        secret: newSecret,
      })
      setCreateOpen(false)
      setStatus("API key added. The secret was stored in Windows Credential Manager.")
    } catch {
      setCreateError("API key could not be added. Check the label and key value.")
      setNewSecret("")
    } finally {
      setPending(false)
    }
  }

  async function submitLabel(key: ApiKeySummary) {
    if (!editLabel.trim()) {
      setError("Enter an API key label.")
      return
    }
    setPending(true)
    setError(null)
    setStatus(null)
    try {
      await actions.onUpdateLabel(account.id, key.id, editLabel)
      setEditingId(null)
      setStatus("API key label updated.")
    } catch {
      setError("API key label could not be updated.")
    } finally {
      setPending(false)
    }
  }

  async function reveal(key: ApiKeySummary) {
    setPending(true)
    setError(null)
    setStatus(null)
    try {
      const result = await actions.onReveal(account.id, key.id)
      secretRef.current = result.secret
      setRevealedId(key.id)
      setStatus(`API key ${key.label} revealed. Hide it when done.`)
    } catch {
      clearRevealed()
      setError("API key could not be revealed. Windows Credential Manager may be unavailable.")
    } finally {
      setPending(false)
    }
  }

  function hide(key: ApiKeySummary) {
    clearRevealed()
    setStatus(`API key ${key.label} hidden.`)
    void actions.onHide(account.id, key.id).catch(() => undefined)
  }

  async function copy(key: ApiKeySummary) {
    setPending(true)
    setError(null)
    setStatus(null)
    try {
      await actions.onCopy(account.id, key.id)
      setStatus(`API key ${key.label} copied to the clipboard.`)
    } catch {
      setError("API key could not be copied. Windows Credential Manager or the clipboard failed.")
    } finally {
      setPending(false)
    }
  }

  async function confirmArchive() {
    if (!archiveTarget) return
    setPending(true)
    setError(null)
    setStatus(null)
    try {
      await actions.onArchive(account.id, archiveTarget.id)
      if (revealedId === archiveTarget.id) clearRevealed()
      setArchiveTarget(null)
      setStatus(
        "API key archived. Metadata remains and the Credential Manager secret was not deleted.",
      )
    } catch {
      setError("API key could not be archived.")
    } finally {
      setPending(false)
    }
  }

  return (
    <section className="merlin-api-keys" aria-label={`API keys for ${account.label}`}>
      <h4 className="merlin-api-key-title">API keys</h4>
      <p className="merlin-metadata">
        Secrets are stored in Windows Credential Manager. SQLite stores metadata and a non-secret
        reference only. Values are masked until you explicitly reveal or copy them.
      </p>
      {account.status === "archived" ? (
        <p className="merlin-status" data-kind="warning" role="status">
          This account is archived. Key actions are hidden; stored metadata and Credential Manager
          secrets are not deleted.
        </p>
      ) : null}
      {keys.length === 0 ? (
        <p className="merlin-reading">No API keys recorded for this account.</p>
      ) : (
        <ul className="merlin-api-key-list" aria-label={`API keys for ${account.label}`}>
          {keys.map((key) => {
            const archived = key.archivedAt !== null
            const revealed = revealedId === key.id && secretRef.current !== null
            return (
              <li key={key.id} className="merlin-api-key" data-archived={archived}>
                <div className="merlin-api-key-main">
                  <span className="merlin-api-key-label">{key.label}</span>
                  {archived ? (
                    <span
                      className="merlin-resource-badge"
                      data-kind="api-key"
                      data-value="archived"
                    >
                      Archived
                    </span>
                  ) : null}
                  <code className="merlin-api-key-value" data-revealed={revealed}>
                    <span className="merlin-visually-hidden">
                      {revealed ? "Revealed API key value: " : "Masked API key value: "}
                    </span>
                    {revealed ? secretRef.current : (key.maskedIdentifier ?? GENERIC_MASK)}
                  </code>
                  <div className="merlin-api-key-controls">
                    {canManage && !archived ? (
                      <>
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          aria-label={`${revealed ? "Hide" : "Reveal"} API key ${key.label}`}
                          aria-expanded={revealed}
                          onClick={() => (revealed ? hide(key) : void reveal(key))}
                          disabled={disabled}
                        >
                          {revealed ? "Hide" : "Reveal"}
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          aria-label={`Copy API key ${key.label}`}
                          onClick={() => void copy(key)}
                          disabled={disabled}
                        >
                          Copy
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          aria-label={`Edit label for API key ${key.label}`}
                          aria-expanded={editingId === key.id}
                          onClick={() => {
                            if (editingId === key.id) {
                              setEditingId(null)
                              return
                            }
                            setEditingId(key.id)
                            setEditLabel(key.label)
                            setError(null)
                          }}
                          disabled={disabled}
                        >
                          Edit label
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="destructive"
                          aria-label={`Archive API key ${key.label}`}
                          onClick={() => setArchiveTarget(key)}
                          disabled={disabled}
                        >
                          Archive
                        </Button>
                      </>
                    ) : null}
                  </div>
                </div>
                <p className="merlin-metadata">
                  Last used: {key.lastUsedAt ?? "Unknown (no reliable use signal)"} · Added{" "}
                  {key.createdAt}
                  {archived ? ` · Archived ${key.archivedAt}` : ""}
                </p>
                {revealed ? (
                  <p className="merlin-metadata" role="status">
                    The revealed value stays visible only until you hide it or leave this resource.
                  </p>
                ) : null}
                {editingId === key.id ? (
                  <form
                    className="merlin-api-key-edit"
                    aria-label={`Edit label for API key ${key.label}`}
                    onSubmit={(event) => {
                      event.preventDefault()
                      void submitLabel(key)
                    }}
                  >
                    <div>
                      <Label htmlFor={`api-key-label-${key.id}`}>API key label</Label>
                      <Input
                        id={`api-key-label-${key.id}`}
                        value={editLabel}
                        onChange={(event) => setEditLabel(event.target.value)}
                        autoComplete="off"
                      />
                    </div>
                    <div>
                      <Button type="submit" size="sm" disabled={disabled}>
                        Save label
                      </Button>
                    </div>
                  </form>
                ) : null}
              </li>
            )
          })}
        </ul>
      )}
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      {status ? (
        <p className="merlin-status" data-kind="success" role="status">
          {status}
        </p>
      ) : null}
      {canManage ? (
        <Dialog
          open={createOpen}
          onOpenChange={setCreateOpen}
          trigger={
            <Button type="button" size="sm" disabled={disabled}>
              Add API key
            </Button>
          }
          title={`Add API key to ${account.label}`}
          description="The key value is written to Windows Credential Manager. SQLite stores only the label, optional non-secret hint, and a reference. Never derive the hint from the key."
          footer={
            <Button type="button" size="sm" onClick={() => void submitCreate()} disabled={disabled}>
              Create API key
            </Button>
          }
        >
          <div>
            <Label htmlFor={`new-api-key-label-${account.id}`}>API key label</Label>
            <Input
              id={`new-api-key-label-${account.id}`}
              value={newLabel}
              onChange={(event) => setNewLabel(event.target.value)}
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor={`new-api-key-mask-${account.id}`}>
              Masked identifier hint (optional)
            </Label>
            <Input
              id={`new-api-key-mask-${account.id}`}
              value={newMask}
              onChange={(event) => setNewMask(event.target.value)}
              autoComplete="off"
            />
          </div>
          <div>
            <Label htmlFor={`new-api-key-secret-${account.id}`}>API key value</Label>
            <Input
              id={`new-api-key-secret-${account.id}`}
              type="password"
              value={newSecret}
              onChange={(event) => setNewSecret(event.target.value)}
              autoComplete="off"
              spellCheck={false}
            />
          </div>
          {createError ? (
            <p className="merlin-status" data-kind="error" role="alert">
              {createError}
            </p>
          ) : null}
        </Dialog>
      ) : null}

      <Dialog
        open={archiveTarget !== null}
        onOpenChange={(open) => {
          if (!open) setArchiveTarget(null)
        }}
        title={archiveTarget ? `Archive API key ${archiveTarget.label}` : "Archive API key"}
        description="Archiving keeps the label, masked hint, timestamps, and the Credential Manager secret. The secret is deleted only by the explicit permanent-purge workflow in a later milestone."
        footer={
          <Button
            type="button"
            variant="destructive"
            size="sm"
            onClick={() => void confirmArchive()}
            disabled={disabled}
          >
            Archive key
          </Button>
        }
      />
    </section>
  )
}
