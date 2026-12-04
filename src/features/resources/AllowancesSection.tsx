import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import {
  ACCOUNT_STATUS_LABELS,
  AGGREGATE_EXCLUSION_LABELS,
  AGGREGATION_BASES,
  AGGREGATION_BASIS_LABELS,
  ALLOWANCE_SCOPES,
  ALLOWANCE_SCOPE_LABELS,
  ALLOWANCE_STATUS_LABELS,
  BALANCE_SOURCE_LABELS,
  RESET_TYPES,
  RESET_TYPE_LABELS,
  USAGE_SOURCE_LABELS,
  WRITABLE_ALLOWANCE_BASE_STATUSES,
  type AggregationBasis,
  type AllowanceAggregate,
  type AllowanceCreateInput,
  type AllowanceScope,
  type AllowanceSummary,
  type AllowanceUpdateInput,
  type AllowanceVerifyInput,
  type ResetType,
  type ResourceAccountSummary,
  type UsageRecordCreateInput,
  type UsageRecordSummary,
} from "@/resources/model"

const AMOUNT_PATTERN = /^\d+(\.\d{1,6})?$/
const ISO_TIMESTAMP_PATTERN = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2})?(\.\d+)?(Z|[+-]\d{2}:\d{2})$/i

function amountOrNull(value: string): string | null {
  const trimmed = value.trim()
  return trimmed === "" ? null : trimmed
}

function amountWithUnit(value: string | null, unit: string): string {
  return value === null ? "Unknown" : `${value} ${unit}`
}

function resetPlaceholder(type: ResetType): string {
  switch (type) {
    case "none":
      return ""
    case "daily":
      return "09:00"
    case "weekly":
      return "MON 09:00"
    case "monthly":
      return "15 09:00"
    case "rolling_window":
      return "30d"
    case "fixed_date":
    case "custom_date":
      return "2026-12-31"
  }
}

function resetHelp(type: ResetType): string {
  switch (type) {
    case "none":
      return "No scheduled reset."
    case "daily":
      return "Daily at HH:MM in UTC."
    case "weekly":
      return "Weekly as DAY HH:MM in UTC, for example MON 09:00."
    case "monthly":
      return "Monthly as DAY HH:MM in UTC. Short months use the last day."
    case "rolling_window":
      return "Rolling window as a number of days, for example 30d."
    case "fixed_date":
    case "custom_date":
      return "A single date or ISO timestamp in UTC."
  }
}

function resetDisplay(allowance: AllowanceSummary): string {
  if (allowance.resetType === "none") return "No reset schedule"
  if (!allowance.resetAt) return "No reset schedule recorded"
  return `${RESET_TYPE_LABELS[allowance.resetType]}: ${allowance.resetAt} (UTC)`
}

interface AllowancesSectionProps {
  resourceName: string
  accounts: ResourceAccountSummary[]
  sharedAllowances: AllowanceSummary[]
  accountAllowances: AllowanceSummary[]
  usageRecords: UsageRecordSummary[]
  aggregates: AllowanceAggregate[]
  busy: boolean
  editable: boolean
  onCreate: (input: AllowanceCreateInput) => Promise<void>
  onUpdate: (allowanceId: string, input: AllowanceUpdateInput) => Promise<void>
  onStatus: (allowanceId: string, status: AllowanceCreateInput["status"]) => Promise<void>
  onRecordUsage: (allowanceId: string, input: UsageRecordCreateInput) => Promise<void>
  onVerify: (allowanceId: string, input: AllowanceVerifyInput) => Promise<void>
  onTrash: (allowanceId: string) => Promise<void>
}

export function AllowancesSection({
  resourceName,
  accounts,
  sharedAllowances,
  accountAllowances,
  usageRecords,
  aggregates,
  busy,
  editable,
  onCreate,
  onUpdate,
  onStatus,
  onRecordUsage,
  onVerify,
  onTrash,
}: AllowancesSectionProps) {
  const [editor, setEditor] = useState<
    { mode: "create" } | { mode: "edit"; allowance: AllowanceSummary } | null
  >(null)
  const [usageEditor, setUsageEditor] = useState<AllowanceSummary | null>(null)
  const [verifyEditor, setVerifyEditor] = useState<AllowanceSummary | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)
  const disabled = busy || pending

  function accountAllowancesFor(accountId: string) {
    return accountAllowances.filter((allowance) => allowance.accountId === accountId)
  }

  function inheritedSharedFor(accountId: string) {
    const specific = accountAllowancesFor(accountId)
    return sharedAllowances.filter(
      (shared) => !specific.some((allowance) => allowance.overridesAllowanceId === shared.id),
    )
  }

  function usageFor(allowanceId: string) {
    return usageRecords.filter((record) => record.allowanceId === allowanceId)
  }

  async function submitCreate(input: AllowanceCreateInput) {
    setPending(true)
    setError(null)
    try {
      await onCreate(input)
      setEditor(null)
    } catch {
      throw new Error("create failed")
    } finally {
      setPending(false)
    }
  }

  async function submitUpdate(allowanceId: string, input: AllowanceUpdateInput) {
    setPending(true)
    setError(null)
    try {
      await onUpdate(allowanceId, input)
      setEditor(null)
    } catch {
      throw new Error("update failed")
    } finally {
      setPending(false)
    }
  }

  async function changeStatus(allowanceId: string, status: AllowanceCreateInput["status"]) {
    setPending(true)
    setError(null)
    try {
      await onStatus(allowanceId, status)
    } catch {
      setError("Allowance status could not be changed.")
    } finally {
      setPending(false)
    }
  }

  async function submitUsage(allowanceId: string, input: UsageRecordCreateInput) {
    setPending(true)
    setError(null)
    try {
      await onRecordUsage(allowanceId, input)
      setUsageEditor(null)
    } catch {
      throw new Error("usage failed")
    } finally {
      setPending(false)
    }
  }

  async function submitVerification(allowanceId: string, input: AllowanceVerifyInput) {
    setPending(true)
    setError(null)
    try {
      await onVerify(allowanceId, input)
      setVerifyEditor(null)
    } catch {
      throw new Error("verification failed")
    } finally {
      setPending(false)
    }
  }

  async function moveToTrash(allowanceId: string) {
    setPending(true)
    setError(null)
    try {
      await onTrash(allowanceId)
    } catch {
      setError("Allowance could not be moved to Trash. Resolve dependent overrides or try again.")
    } finally {
      setPending(false)
    }
  }

  const hasAllowances = sharedAllowances.length > 0 || accountAllowances.length > 0

  return (
    <section className="merlin-surface" aria-labelledby="resource-allowances-title">
      <h3 className="merlin-section-title" id="resource-allowances-title">
        Allowances
      </h3>
      <p className="merlin-metadata">
        Expected is declarative capacity, not provider-verified. Expired is derived from the expiry
        timestamp. A passed reset shows the current cycle as Expected until it is explicitly
        checked. Manual usage is append-only and never verifies an allowance.
      </p>

      {!hasAllowances ? (
        <p className="merlin-reading">
          No allowances recorded. Leave an amount blank for Unknown; zero is only shown when a real
          zero is stored.
        </p>
      ) : (
        <>
          <section className="merlin-allowance-group" aria-labelledby="shared-allowances-title">
            <h4 className="merlin-allowance-group-title" id="shared-allowances-title">
              Shared allowances
            </h4>
            <p className="merlin-metadata">
              A resource-shared allowance is represented once here and is never copied into account
              balances.
            </p>
            {sharedAllowances.length === 0 ? (
              <p className="merlin-reading">No shared allowances recorded.</p>
            ) : (
              <ul className="merlin-allowance-list" aria-label="Shared allowances">
                {sharedAllowances.map((allowance) => (
                  <li key={allowance.id}>
                    <AllowanceCard
                      allowance={allowance}
                      accountLabel={null}
                      usage={usageFor(allowance.id)}
                      editable={editable}
                      busy={disabled}
                      onEdit={() => setEditor({ mode: "edit", allowance })}
                      onStatus={(status) => void changeStatus(allowance.id, status)}
                      onRecordUsage={() => setUsageEditor(allowance)}
                      onVerify={() => setVerifyEditor(allowance)}
                      onTrash={() => void moveToTrash(allowance.id)}
                    />
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="merlin-allowance-group" aria-labelledby="account-allowances-title">
            <h4 className="merlin-allowance-group-title" id="account-allowances-title">
              Accounts and account-specific allowances
            </h4>
            {accounts.length === 0 ? (
              <p className="merlin-reading">
                No accounts recorded. Account-specific allowances require an account.
              </p>
            ) : (
              <ul className="merlin-account-allowance-list" aria-label="Account allowances">
                {accounts.map((account) => {
                  const specific = accountAllowancesFor(account.id)
                  const inherited = inheritedSharedFor(account.id)
                  return (
                    <li
                      key={account.id}
                      className="merlin-account-allowance"
                      data-account-status={account.status}
                    >
                      <div className="merlin-account-allowance-header">
                        <span className="merlin-account-label">{account.label}</span>
                        <span
                          className="merlin-resource-badge"
                          data-kind="account"
                          data-value={account.status}
                        >
                          {ACCOUNT_STATUS_LABELS[account.status]}
                        </span>
                      </div>
                      {inherited.length > 0 ? (
                        <p className="merlin-metadata">
                          Inherits resource-shared: {inherited.map((item) => item.name).join(", ")}
                        </p>
                      ) : null}
                      {specific.length === 0 ? (
                        <p className="merlin-reading">No account-specific allowances recorded.</p>
                      ) : (
                        <ul
                          className="merlin-allowance-list"
                          aria-label={`Allowances for ${account.label}`}
                        >
                          {specific.map((allowance) => (
                            <li key={allowance.id}>
                              <AllowanceCard
                                allowance={allowance}
                                accountLabel={account.label}
                                usage={usageFor(allowance.id)}
                                editable={editable}
                                busy={disabled}
                                onEdit={() => setEditor({ mode: "edit", allowance })}
                                onStatus={(status) => void changeStatus(allowance.id, status)}
                                onRecordUsage={() => setUsageEditor(allowance)}
                                onVerify={() => setVerifyEditor(allowance)}
                                onTrash={() => void moveToTrash(allowance.id)}
                              />
                            </li>
                          ))}
                        </ul>
                      )}
                    </li>
                  )
                })}
              </ul>
            )}
          </section>
        </>
      )}

      <AllowanceAggregationSection aggregates={aggregates} />

      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}

      {editable ? (
        <Button
          type="button"
          size="sm"
          disabled={disabled}
          onClick={() => setEditor({ mode: "create" })}
        >
          Add allowance
        </Button>
      ) : null}
      <Dialog
        open={editor !== null}
        onOpenChange={(open) => {
          if (!open) setEditor(null)
        }}
        title={
          editor?.mode === "edit"
            ? `Edit allowance ${editor.allowance.name}`
            : `Add allowance to ${resourceName}`
        }
        description={
          editor?.mode === "edit"
            ? "The stored base status is changed with the status control on the allowance. Verified and Expired are reserved for explicit verification and expiry derivation."
            : "Blank amounts are Unknown. Zero is a real zero. Expired is derived and is never stored as a base status."
        }
      >
        {editor ? (
          <AllowanceEditor
            key={editor.mode === "edit" ? editor.allowance.id : "new"}
            initial={editor.mode === "edit" ? editor.allowance : null}
            accounts={accounts}
            sharedAllowances={sharedAllowances}
            includeStatus={editor.mode === "create"}
            busy={disabled}
            onSubmit={(input) =>
              editor.mode === "edit"
                ? submitUpdate(editor.allowance.id, toUpdateInput(input))
                : submitCreate(input)
            }
          />
        ) : null}
      </Dialog>
      <Dialog
        open={usageEditor !== null}
        onOpenChange={(open) => {
          if (!open) setUsageEditor(null)
        }}
        title={usageEditor ? `Record usage for ${usageEditor.name}` : "Record usage"}
        description="Manual usage is append-only. It never verifies the allowance, never advances the last-verified timestamp, and any stated balance is shown as Expected with manual provenance."
      >
        {usageEditor ? (
          <UsageEditor
            key={`usage-${usageEditor.id}`}
            allowance={usageEditor}
            busy={disabled}
            onSubmit={(input) => submitUsage(usageEditor.id, input)}
          />
        ) : null}
      </Dialog>
      <Dialog
        open={verifyEditor !== null}
        onOpenChange={(open) => {
          if (!open) setVerifyEditor(null)
        }}
        title={verifyEditor ? `Verify allowance ${verifyEditor.name}` : "Verify allowance"}
        description="Only this explicit action sets Verified and advances the last-verified timestamp. Record the values you checked in the provider's own interface; Merlin performs no provider check."
      >
        {verifyEditor ? (
          <VerificationEditor
            key={`verify-${verifyEditor.id}`}
            allowance={verifyEditor}
            busy={disabled}
            onSubmit={(input) => submitVerification(verifyEditor.id, input)}
          />
        ) : null}
      </Dialog>
    </section>
  )
}

function toUpdateInput(input: AllowanceCreateInput): AllowanceUpdateInput {
  return {
    name: input.name,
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
}

function AllowanceCard({
  allowance,
  accountLabel,
  usage,
  editable,
  busy,
  onEdit,
  onStatus,
  onRecordUsage,
  onVerify,
  onTrash,
}: {
  allowance: AllowanceSummary
  accountLabel: string | null
  usage: UsageRecordSummary[]
  editable: boolean
  busy: boolean
  onEdit: () => void
  onStatus: (status: AllowanceCreateInput["status"]) => void
  onRecordUsage: () => void
  onVerify: () => void
  onTrash: () => void
}) {
  return (
    <article className="merlin-allowance-card" aria-label={`Allowance ${allowance.name}`}>
      <header className="merlin-allowance-header">
        <span className="merlin-allowance-name">{allowance.name}</span>
        <span className="merlin-resource-badge" data-kind="scope">
          {ALLOWANCE_SCOPE_LABELS[allowance.scope]}
        </span>
        <span className="merlin-resource-badge" data-kind="allowance" data-value={allowance.status}>
          {ALLOWANCE_STATUS_LABELS[allowance.status]}
        </span>
        <span
          className="merlin-resource-badge"
          data-kind="balance"
          data-value={allowance.balanceSource}
        >
          {BALANCE_SOURCE_LABELS[allowance.balanceSource]}
        </span>
        {allowance.expiring ? (
          <span className="merlin-resource-badge" data-kind="allowance" data-value="expiring">
            Expiring within 7 days
          </span>
        ) : null}
      </header>
      <dl className="merlin-allowance-facts">
        <div>
          <dt>Initial</dt>
          <dd>{amountWithUnit(allowance.initialAmount, allowance.unit)}</dd>
        </div>
        <div>
          <dt>Consumed</dt>
          <dd>{amountWithUnit(allowance.consumedAmount, allowance.unit)}</dd>
        </div>
        <div>
          <dt>Remaining</dt>
          <dd>{amountWithUnit(allowance.remainingAmount, allowance.unit)}</dd>
        </div>
        <div>
          <dt>Unit</dt>
          <dd>{allowance.unit}</dd>
        </div>
        <div>
          <dt>Reset</dt>
          <dd>{resetDisplay(allowance)}</dd>
        </div>
        <div>
          <dt>Expires</dt>
          <dd>{allowance.expiresAt ?? "No expiry"}</dd>
        </div>
        <div>
          <dt>Recorded base status</dt>
          <dd>{ALLOWANCE_STATUS_LABELS[allowance.baseStatus]}</dd>
        </div>
        <div>
          <dt>Last verified</dt>
          <dd>{allowance.lastVerifiedAt ?? "No verification recorded"}</dd>
        </div>
        {allowance.verificationSource === "user" ? (
          <div>
            <dt>Verification source</dt>
            <dd>Explicit user action</dd>
          </div>
        ) : null}
        {allowance.overridesAllowanceName ? (
          <div>
            <dt>Override</dt>
            <dd>Replaces shared allowance: {allowance.overridesAllowanceName}</dd>
          </div>
        ) : allowance.scope === "resource_shared" ? (
          <div>
            <dt>Scope</dt>
            <dd>Shared once at resource level</dd>
          </div>
        ) : (
          <div>
            <dt>Scope</dt>
            <dd>Additional account allowance</dd>
          </div>
        )}
        {accountLabel ? (
          <div>
            <dt>Account</dt>
            <dd>{accountLabel}</dd>
          </div>
        ) : null}
        {allowance.aggregationGroup ? (
          <div>
            <dt>Aggregation</dt>
            <dd>
              {allowance.aggregationGroup}
              {allowance.aggregationBasis
                ? ` · ${AGGREGATION_BASIS_LABELS[allowance.aggregationBasis]}`
                : ""}
            </dd>
          </div>
        ) : null}
      </dl>
      {allowance.notes ? <p className="merlin-reading">{allowance.notes}</p> : null}
      <p className="merlin-metadata">
        {allowance.balanceSource === "manual"
          ? "This balance was stated by you and is Expected, not provider-verified."
          : allowance.balanceSource === "declared"
            ? "Expected capacity is declarative, not provider-verified."
            : allowance.status === "expired"
              ? "Expired is derived from the expiry timestamp and takes precedence over the recorded status."
              : allowance.status === "stale"
                ? "Stale capacity is not treated as a definitive available balance."
                : allowance.status === "unknown"
                  ? "Unknown capacity is never shown as zero."
                  : allowance.status === "verified"
                    ? "Verified capacity comes only from an explicit verification action."
                    : "Expected capacity is not provider-verified."}
      </p>
      <div className="merlin-usage-history">
        <h5 className="merlin-usage-history-title">Usage history</h5>
        {usage.length === 0 ? (
          <p className="merlin-metadata">No usage recorded.</p>
        ) : (
          <ol className="merlin-usage-list" aria-label={`Usage history for ${allowance.name}`}>
            {usage.map((record) => (
              <li key={record.id} className="merlin-usage-record">
                <time dateTime={record.recordedAt}>{record.recordedAt}</time>
                <span
                  className="merlin-resource-badge"
                  data-kind="usage"
                  data-value={record.source}
                >
                  {USAGE_SOURCE_LABELS[record.source]}
                </span>
                <span className="merlin-usage-amount">
                  {record.amount} {record.unit}
                </span>
                {record.statedRemainingAmount ? (
                  <span className="merlin-usage-balance">
                    Stated remaining: {record.statedRemainingAmount} {record.unit}
                  </span>
                ) : null}
                {record.notes ? <span className="merlin-usage-notes">{record.notes}</span> : null}
              </li>
            ))}
          </ol>
        )}
        <p className="merlin-metadata">
          Manual records are append-only and never become a provider verification.
        </p>
      </div>
      {editable ? (
        <div className="merlin-allowance-controls">
          <Label htmlFor={`allowance-status-${allowance.id}`} className="merlin-visually-hidden">
            Status for allowance {allowance.name}
          </Label>
          <select
            id={`allowance-status-${allowance.id}`}
            className="merlin-select"
            value={allowance.baseStatus}
            disabled={busy}
            onChange={(event) => onStatus(event.target.value as AllowanceCreateInput["status"])}
          >
            {WRITABLE_ALLOWANCE_BASE_STATUSES.map((status) => (
              <option key={status} value={status}>
                {ALLOWANCE_STATUS_LABELS[status]}
              </option>
            ))}
          </select>
          <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={onEdit}>
            Edit allowance {allowance.name}
          </Button>
          <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={onRecordUsage}>
            Record usage for {allowance.name}
          </Button>
          <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={onVerify}>
            Verify allowance {allowance.name}
          </Button>
          <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={onTrash}>
            Move allowance {allowance.name} to Trash
          </Button>
        </div>
      ) : null}
    </article>
  )
}

function AllowanceAggregationSection({ aggregates }: { aggregates: AllowanceAggregate[] }) {
  if (aggregates.length === 0) return null
  return (
    <section className="merlin-allowance-group" aria-labelledby="allowance-aggregates-title">
      <h4 className="merlin-allowance-group-title" id="allowance-aggregates-title">
        Allowance totals
      </h4>
      <p className="merlin-metadata">
        Totals are display calculations only and never replace a source allowance. A provider
        confirmed basis is recorded from your reading of the provider terms; Merlin performs no
        provider check. A manually declared basis is visibly manual.
      </p>
      <ul className="merlin-aggregate-list" aria-label="Allowance aggregates">
        {aggregates.map((aggregate) => (
          <li key={aggregate.group}>
            <article
              className="merlin-aggregate"
              aria-label={`Allowance aggregate ${aggregate.group}`}
            >
              <header className="merlin-aggregate-header">
                <span className="merlin-allowance-name">{aggregate.group}</span>
                <span className="merlin-resource-badge" data-kind="aggregate-unit">
                  {aggregate.unit}
                </span>
                <span className="merlin-resource-badge" data-kind="aggregate-scope">
                  {aggregate.scope === "resource_shared"
                    ? "Shared at resource level"
                    : aggregate.accountLabel
                      ? `Account: ${aggregate.accountLabel}`
                      : "Account-specific"}
                </span>
                <span className="merlin-resource-badge" data-kind="aggregate-basis">
                  {AGGREGATION_BASIS_LABELS[aggregate.basis]}
                </span>
              </header>
              {aggregate.complete ? (
                <p className="merlin-aggregate-total">
                  Total remaining: {aggregate.totalRemaining} {aggregate.unit}
                </p>
              ) : (
                <p className="merlin-status" data-kind="warning" role="status">
                  No definitive total. Excluded members are listed below.
                </p>
              )}
              <p className="merlin-metadata">Included source allowances:</p>
              <ul aria-label={`Included allowances for ${aggregate.group}`}>
                {aggregate.included.map((member) => (
                  <li key={member.allowanceId}>
                    {member.name}: {member.remainingAmount ?? "Unknown"} {aggregate.unit}
                  </li>
                ))}
              </ul>
              {aggregate.excluded.length > 0 ? (
                <>
                  <p className="merlin-metadata">Excluded members:</p>
                  <ul aria-label={`Excluded allowances for ${aggregate.group}`}>
                    {aggregate.excluded.map((member) => (
                      <li key={member.allowanceId}>
                        {member.name}: {AGGREGATE_EXCLUSION_LABELS[member.reason]}
                      </li>
                    ))}
                  </ul>
                </>
              ) : null}
            </article>
          </li>
        ))}
      </ul>
    </section>
  )
}

interface UsageDraft {
  amount: string
  recordedAt: string
  statedRemainingAmount: string
  notes: string
}

function UsageEditor({
  allowance,
  busy,
  onSubmit,
}: {
  allowance: AllowanceSummary
  busy: boolean
  onSubmit: (input: UsageRecordCreateInput) => Promise<void>
}) {
  const [draft, setDraft] = useState<UsageDraft>({
    amount: "",
    recordedAt: "",
    statedRemainingAmount: "",
    notes: "",
  })
  const [error, setError] = useState<string | null>(null)

  function update<K extends keyof UsageDraft>(key: K, value: UsageDraft[K]) {
    setDraft((current) => ({ ...current, [key]: value }))
    setError(null)
  }

  async function submit() {
    if (!AMOUNT_PATTERN.test(draft.amount.trim())) {
      setError("Enter a non-negative usage amount with at most 6 decimal places.")
      return
    }
    if (draft.recordedAt.trim() && !ISO_TIMESTAMP_PATTERN.test(draft.recordedAt.trim())) {
      setError("Recorded time must be an ISO 8601 timestamp such as 2026-12-31T23:59:00Z.")
      return
    }
    if (
      draft.statedRemainingAmount.trim() &&
      !AMOUNT_PATTERN.test(draft.statedRemainingAmount.trim())
    ) {
      setError("Stated remaining balance must be a non-negative decimal.")
      return
    }
    setError(null)
    try {
      await onSubmit({
        amount: draft.amount.trim(),
        recordedAt: draft.recordedAt.trim() || null,
        statedRemainingAmount: amountOrNull(draft.statedRemainingAmount),
        notes: draft.notes,
      })
    } catch {
      setError("Usage could not be recorded. Check the amount, time, and balance.")
    }
  }

  const prefix = `usage-${allowance.id}`
  return (
    <form
      className="merlin-usage-form"
      aria-label={`Manual usage for ${allowance.name}`}
      onSubmit={(event) => {
        event.preventDefault()
        void submit()
      }}
    >
      <div>
        <Label htmlFor={`${prefix}-amount`}>Usage amount</Label>
        <Input
          id={`${prefix}-amount`}
          value={draft.amount}
          onChange={(event) => update("amount", event.target.value)}
          placeholder="0"
          autoComplete="off"
        />
      </div>
      <p className="merlin-metadata">Unit: {allowance.unit}. The allowance unit is preserved.</p>
      <div>
        <Label htmlFor={`${prefix}-recorded`}>Recorded time (optional)</Label>
        <Input
          id={`${prefix}-recorded`}
          value={draft.recordedAt}
          onChange={(event) => update("recordedAt", event.target.value)}
          placeholder="2026-12-31T23:59:00Z"
          autoComplete="off"
        />
        <p className="merlin-metadata">Leave blank to record the current time.</p>
      </div>
      <div>
        <Label htmlFor={`${prefix}-remaining`}>Stated remaining balance (optional)</Label>
        <Input
          id={`${prefix}-remaining`}
          value={draft.statedRemainingAmount}
          onChange={(event) => update("statedRemainingAmount", event.target.value)}
          placeholder="Blank = keep the current balance"
          autoComplete="off"
        />
        <p className="merlin-metadata">
          A stated balance is shown as Expected with manual provenance. It never verifies the
          allowance or advances the last-verified timestamp.
        </p>
      </div>
      <div>
        <Label htmlFor={`${prefix}-notes`}>Usage notes</Label>
        <Textarea
          id={`${prefix}-notes`}
          rows={2}
          value={draft.notes}
          onChange={(event) => update("notes", event.target.value)}
        />
      </div>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      <div>
        <Button type="submit" size="sm" disabled={busy}>
          Record manual usage
        </Button>
      </div>
    </form>
  )
}

interface VerificationDraft {
  verifiedAt: string
  initialAmount: string
  consumedAmount: string
  remainingAmount: string
}

function VerificationEditor({
  allowance,
  busy,
  onSubmit,
}: {
  allowance: AllowanceSummary
  busy: boolean
  onSubmit: (input: AllowanceVerifyInput) => Promise<void>
}) {
  const [draft, setDraft] = useState<VerificationDraft>({
    verifiedAt: new Date().toISOString(),
    initialAmount: allowance.initialAmount ?? "",
    consumedAmount: allowance.consumedAmount ?? "",
    remainingAmount: allowance.remainingAmount ?? "",
  })
  const [error, setError] = useState<string | null>(null)

  function update<K extends keyof VerificationDraft>(key: K, value: VerificationDraft[K]) {
    setDraft((current) => ({ ...current, [key]: value }))
    setError(null)
  }

  async function submit() {
    if (!ISO_TIMESTAMP_PATTERN.test(draft.verifiedAt.trim())) {
      setError("Enter an ISO 8601 verification timestamp.")
      return
    }
    if (!AMOUNT_PATTERN.test(draft.remainingAmount.trim())) {
      setError("Enter the known current remaining balance from the provider.")
      return
    }
    for (const [label, value] of [
      ["Initial amount", draft.initialAmount],
      ["Consumed amount", draft.consumedAmount],
    ] as const) {
      if (value.trim() && !AMOUNT_PATTERN.test(value.trim())) {
        setError(`${label} must be a non-negative decimal with at most 6 decimal places.`)
        return
      }
    }
    setError(null)
    try {
      await onSubmit({
        verifiedAt: draft.verifiedAt.trim(),
        initialAmount: amountOrNull(draft.initialAmount),
        consumedAmount: amountOrNull(draft.consumedAmount),
        remainingAmount: draft.remainingAmount.trim(),
      })
    } catch {
      setError("Verification could not be recorded. Check the timestamp and amounts.")
    }
  }

  const prefix = `verify-${allowance.id}`
  return (
    <form
      className="merlin-verification-form"
      aria-label={`Verification for ${allowance.name}`}
      onSubmit={(event) => {
        event.preventDefault()
        void submit()
      }}
    >
      <div>
        <Label htmlFor={`${prefix}-time`}>Verification timestamp</Label>
        <Input
          id={`${prefix}-time`}
          value={draft.verifiedAt}
          onChange={(event) => update("verifiedAt", event.target.value)}
          autoComplete="off"
        />
        <p className="merlin-metadata">
          Record when you checked the values. This is the only way the last-verified timestamp
          advances.
        </p>
      </div>
      <div className="merlin-allowance-amount-grid">
        <div>
          <Label htmlFor={`${prefix}-initial`}>Initial amount</Label>
          <Input
            id={`${prefix}-initial`}
            value={draft.initialAmount}
            onChange={(event) => update("initialAmount", event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor={`${prefix}-consumed`}>Consumed amount</Label>
          <Input
            id={`${prefix}-consumed`}
            value={draft.consumedAmount}
            onChange={(event) => update("consumedAmount", event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor={`${prefix}-remaining`}>Remaining amount</Label>
          <Input
            id={`${prefix}-remaining`}
            value={draft.remainingAmount}
            onChange={(event) => update("remainingAmount", event.target.value)}
            autoComplete="off"
          />
        </div>
      </div>
      <p className="merlin-metadata">
        Unit: {allowance.unit}. No provider request is made, and the result is labeled as explicit
        user verification.
      </p>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      <div>
        <Button type="submit" size="sm" disabled={busy}>
          Record verification
        </Button>
      </div>
    </form>
  )
}

interface AllowanceDraft {
  name: string
  scope: AllowanceScope
  accountId: string | null
  overridesAllowanceId: string | null
  initialAmount: string
  consumedAmount: string
  remainingAmount: string
  unit: string
  resetType: ResetType
  resetAt: string
  expiresAt: string
  status: AllowanceCreateInput["status"]
  aggregationGroup: string
  aggregationBasis: AggregationBasis | ""
  notes: string
}
function initialDraft(initial: AllowanceSummary | null): AllowanceDraft {
  if (!initial) {
    return {
      name: "",
      scope: "resource_shared",
      accountId: null,
      overridesAllowanceId: null,
      initialAmount: "",
      consumedAmount: "",
      remainingAmount: "",
      unit: "",
      resetType: "none",
      resetAt: "",
      expiresAt: "",
      status: "expected",
      aggregationGroup: "",
      aggregationBasis: "",
      notes: "",
    }
  }
  return {
    name: initial.name,
    scope: initial.scope,
    accountId: initial.accountId,
    overridesAllowanceId: initial.overridesAllowanceId,
    initialAmount: initial.initialAmount ?? "",
    consumedAmount: initial.consumedAmount ?? "",
    remainingAmount: initial.remainingAmount ?? "",
    unit: initial.unit,
    resetType: initial.resetType,
    resetAt: initial.resetAt ?? "",
    expiresAt: initial.expiresAt ?? "",
    status: "expected",
    aggregationGroup: initial.aggregationGroup ?? "",
    aggregationBasis: initial.aggregationBasis ?? "",
    notes: initial.notes,
  }
}

function validateDraft(draft: AllowanceDraft): string | null {
  if (!draft.name.trim()) return "Enter an allowance name."
  if (!draft.unit.trim()) return "Enter a unit."
  if (draft.scope === "account_specific" && !draft.accountId) {
    return "Choose an account for an account-specific allowance."
  }
  if (draft.scope === "resource_shared" && draft.overridesAllowanceId) {
    return "A shared allowance cannot override another allowance."
  }
  for (const [label, value] of [
    ["Initial amount", draft.initialAmount],
    ["Consumed amount", draft.consumedAmount],
    ["Remaining amount", draft.remainingAmount],
  ] as const) {
    if (value.trim() && !AMOUNT_PATTERN.test(value.trim())) {
      return `${label} must be a non-negative decimal with at most 6 decimal places.`
    }
  }
  if (draft.resetType !== "none" && !draft.resetAt.trim()) {
    return "Enter the reset schedule for the selected reset type."
  }
  if ((draft.aggregationGroup.trim() === "") !== (draft.aggregationBasis === "")) {
    return "Aggregation group and basis must be provided together."
  }
  return null
}

function AllowanceEditor({
  initial,
  accounts,
  sharedAllowances,
  includeStatus,
  busy,
  onSubmit,
}: {
  initial: AllowanceSummary | null
  accounts: ResourceAccountSummary[]
  sharedAllowances: AllowanceSummary[]
  includeStatus: boolean
  busy: boolean
  onSubmit: (input: AllowanceCreateInput) => Promise<void>
}) {
  const [draft, setDraft] = useState<AllowanceDraft>(() => initialDraft(initial))
  const [error, setError] = useState<string | null>(null)

  function update<K extends keyof AllowanceDraft>(key: K, value: AllowanceDraft[K]) {
    setDraft((current) => ({ ...current, [key]: value }))
    setError(null)
  }

  function changeScope(scope: AllowanceScope) {
    setDraft((current) => ({
      ...current,
      scope,
      accountId:
        scope === "account_specific" ? (current.accountId ?? accounts[0]?.id ?? null) : null,
      overridesAllowanceId: scope === "resource_shared" ? null : current.overridesAllowanceId,
    }))
    setError(null)
  }

  async function submit() {
    const problem = validateDraft(draft)
    if (problem) {
      setError(problem)
      return
    }
    setError(null)
    try {
      await onSubmit({
        name: draft.name,
        scope: draft.scope,
        accountId: draft.scope === "account_specific" ? draft.accountId : null,
        overridesAllowanceId:
          draft.scope === "account_specific" && draft.overridesAllowanceId
            ? draft.overridesAllowanceId
            : null,
        initialAmount: amountOrNull(draft.initialAmount),
        consumedAmount: amountOrNull(draft.consumedAmount),
        remainingAmount: amountOrNull(draft.remainingAmount),
        unit: draft.unit,
        resetType: draft.resetType,
        resetAt: draft.resetType === "none" ? null : draft.resetAt,
        expiresAt: draft.expiresAt.trim() ? draft.expiresAt.trim() : null,
        status: draft.status,
        aggregationGroup: draft.aggregationGroup.trim() ? draft.aggregationGroup : null,
        aggregationBasis: draft.aggregationBasis || null,
        notes: draft.notes,
      })
    } catch {
      setError(
        "Allowance could not be saved. Check the scope, amounts, reset schedule, and identifiers.",
      )
    }
  }

  const prefix = initial ? `allowance-edit-${initial.id}` : "allowance-new"

  return (
    <form
      className="merlin-allowance-form"
      aria-label={initial ? `Edit allowance ${initial.name}` : "New allowance"}
      onSubmit={(event) => {
        event.preventDefault()
        void submit()
      }}
    >
      <div>
        <Label htmlFor={`${prefix}-name`}>Allowance name</Label>
        <Input
          id={`${prefix}-name`}
          value={draft.name}
          onChange={(event) => update("name", event.target.value)}
          autoComplete="off"
        />
      </div>
      <div>
        <Label htmlFor={`${prefix}-scope`}>Scope</Label>
        <select
          id={`${prefix}-scope`}
          className="merlin-select"
          value={draft.scope}
          onChange={(event) => changeScope(event.target.value as AllowanceScope)}
        >
          {ALLOWANCE_SCOPES.map((scope) => (
            <option key={scope} value={scope}>
              {ALLOWANCE_SCOPE_LABELS[scope]}
            </option>
          ))}
        </select>
      </div>
      {draft.scope === "account_specific" ? (
        <>
          <div>
            <Label htmlFor={`${prefix}-account`}>Account</Label>
            <select
              id={`${prefix}-account`}
              className="merlin-select"
              value={draft.accountId ?? ""}
              onChange={(event) => update("accountId", event.target.value || null)}
            >
              <option value="">Choose an account</option>
              {accounts.map((account) => (
                <option key={account.id} value={account.id}>
                  {account.label} ({ACCOUNT_STATUS_LABELS[account.status]})
                </option>
              ))}
            </select>
          </div>
          <div>
            <Label htmlFor={`${prefix}-override`}>Overrides shared allowance (optional)</Label>
            <select
              id={`${prefix}-override`}
              className="merlin-select"
              value={draft.overridesAllowanceId ?? ""}
              onChange={(event) => update("overridesAllowanceId", event.target.value || null)}
            >
              <option value="">No override</option>
              {sharedAllowances.map((allowance) => (
                <option key={allowance.id} value={allowance.id}>
                  {allowance.name}
                </option>
              ))}
            </select>
            <p className="merlin-metadata">
              An override replaces the shared allowance for this account and is never added to it.
            </p>
          </div>
        </>
      ) : null}
      <div>
        <Label htmlFor={`${prefix}-unit`}>Unit</Label>
        <Input
          id={`${prefix}-unit`}
          value={draft.unit}
          onChange={(event) => update("unit", event.target.value)}
          placeholder="credits, requests, USD"
          autoComplete="off"
        />
      </div>
      <div className="merlin-allowance-amount-grid">
        <div>
          <Label htmlFor={`${prefix}-initial`}>Initial amount</Label>
          <Input
            id={`${prefix}-initial`}
            value={draft.initialAmount}
            onChange={(event) => update("initialAmount", event.target.value)}
            placeholder="Blank = Unknown"
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor={`${prefix}-consumed`}>Consumed amount</Label>
          <Input
            id={`${prefix}-consumed`}
            value={draft.consumedAmount}
            onChange={(event) => update("consumedAmount", event.target.value)}
            placeholder="Blank = Unknown"
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor={`${prefix}-remaining`}>Remaining amount</Label>
          <Input
            id={`${prefix}-remaining`}
            value={draft.remainingAmount}
            onChange={(event) => update("remainingAmount", event.target.value)}
            placeholder="Blank = Unknown"
            autoComplete="off"
          />
        </div>
      </div>
      <p className="merlin-metadata">
        Amounts are canonical decimals. Blank is Unknown; 0 is a real zero. Remaining is never
        inferred from missing data.
      </p>
      <div>
        <Label htmlFor={`${prefix}-reset-type`}>Reset type</Label>
        <select
          id={`${prefix}-reset-type`}
          className="merlin-select"
          value={draft.resetType}
          onChange={(event) => {
            const resetType = event.target.value as ResetType
            update("resetType", resetType)
            if (resetType === "none") update("resetAt", "")
          }}
        >
          {RESET_TYPES.map((resetType) => (
            <option key={resetType} value={resetType}>
              {RESET_TYPE_LABELS[resetType]}
            </option>
          ))}
        </select>
      </div>
      {draft.resetType !== "none" ? (
        <div>
          <Label htmlFor={`${prefix}-reset-at`}>Reset schedule</Label>
          <Input
            id={`${prefix}-reset-at`}
            value={draft.resetAt}
            onChange={(event) => update("resetAt", event.target.value)}
            placeholder={resetPlaceholder(draft.resetType)}
            autoComplete="off"
          />
          <p className="merlin-metadata">{resetHelp(draft.resetType)}</p>
        </div>
      ) : null}
      <div>
        <Label htmlFor={`${prefix}-expires`}>Expiry (optional)</Label>
        <Input
          id={`${prefix}-expires`}
          value={draft.expiresAt}
          onChange={(event) => update("expiresAt", event.target.value)}
          placeholder="2026-12-31T23:59:00Z"
          autoComplete="off"
        />
        <p className="merlin-metadata">
          ISO 8601 timestamp. Expired is derived; a passed expiry takes precedence over the recorded
          status.
        </p>
      </div>
      {includeStatus ? (
        <div>
          <Label htmlFor={`${prefix}-status`}>Recorded base status</Label>
          <select
            id={`${prefix}-status`}
            className="merlin-select"
            value={draft.status}
            onChange={(event) =>
              update("status", event.target.value as AllowanceCreateInput["status"])
            }
          >
            {WRITABLE_ALLOWANCE_BASE_STATUSES.map((status) => (
              <option key={status} value={status}>
                {ALLOWANCE_STATUS_LABELS[status]}
              </option>
            ))}
          </select>
          <p className="merlin-metadata">
            Verified and Expired are reserved. Verified requires explicit verification.
          </p>
        </div>
      ) : null}
      <div className="merlin-allowance-amount-grid">
        <div>
          <Label htmlFor={`${prefix}-group`}>Aggregation group (optional)</Label>
          <Input
            id={`${prefix}-group`}
            value={draft.aggregationGroup}
            onChange={(event) => update("aggregationGroup", event.target.value)}
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor={`${prefix}-basis`}>Aggregation basis</Label>
          <select
            id={`${prefix}-basis`}
            className="merlin-select"
            value={draft.aggregationBasis}
            onChange={(event) =>
              update("aggregationBasis", event.target.value as AggregationBasis | "")
            }
          >
            <option value="">No aggregation</option>
            {AGGREGATION_BASES.map((basis) => (
              <option key={basis} value={basis}>
                {AGGREGATION_BASIS_LABELS[basis]}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div>
        <Label htmlFor={`${prefix}-notes`}>Notes</Label>
        <Textarea
          id={`${prefix}-notes`}
          rows={2}
          value={draft.notes}
          onChange={(event) => update("notes", event.target.value)}
        />
      </div>
      {error ? (
        <p className="merlin-status" data-kind="error" role="alert">
          {error}
        </p>
      ) : null}
      <div>
        <Button type="submit" size="sm" disabled={busy}>
          {initial ? "Save allowance" : "Create allowance"}
        </Button>
      </div>
    </form>
  )
}
