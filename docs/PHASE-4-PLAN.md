# Phase 4 — Resources Milestone Plan

Status: **Phase 4 automated acceptance complete (2026-12-09).** P4-M1 through P4-M11 are implemented,
verified, committed, and pushed. The complete §7 automated matrix passes, including the Phase 2 Docs and
attachment regressions and the Phase 3 project/activity/launch regressions. Manual Windows 11 acceptance,
real resource launch smoke checks, packaged-installer smoke checks, hosted CI, and product-owner
acceptance remain pending and are never inferred. See §10 for the acceptance-closure evidence map.

Date: 2026-12-01

Authoritative requirements:

- `docs/IMPLEMENTATION-PLAN.md` Phase 4
- `docs/PRD.md` §7 (workbench Resources panel and project resource allocation) and §8
- `docs/UX-SPEC.md` §4 (workbench Resources panel) and §6
- `docs/DATA-MODEL.md` §5–§13 and §14 (attachment metadata)
- `docs/SECURITY.md` §2, §4, §5, §6, and §9
- `docs/ARCHITECTURE.md` §5, §7, §8, and §9
- `docs/DOCS-AND-VAULT.md` §8, §10, and §11
- `docs/DECISIONS.md` D-003, D-004, D-012, D-034, D-080, D-081, D-082, D-083, and D-090
- `docs/PHASE-3-PLAN.md` §3 and §9 for the accepted Phase 2/3 boundaries and residual limitations
- `AGENTS.md`

If these documents genuinely conflict during implementation, stop with `MERLIN_STATUS: NEEDS_INPUT`
or `BLOCKED`; do not guess around a consequential product, security, privacy, or data-integrity
decision.

## 1. Entry conditions

1. Phase 3 automated acceptance is complete under D-090. P3-M1 through P3-M8 are implemented, verified,
   committed, and pushed. **Met.**
2. The Phase 2 Docs, Project Store, attachment, encrypted-envelope, secret-detection, export, and
   Phase 3 launch-action foundations exist in the repository and remain green. **Met at the automated
   level.**
3. The Phase 2 `attachments`, `attachment_references`, and `attachment_derivatives` metadata model
   (V11/V12), `security/attachment_envelope.rs` (`MLATTCH1`), `security/secret_detection.rs`, and
   `services/docs_attachments.rs` are reused. Phase 4 extends their ownership and lifecycle; it does
   not build a second attachment protocol. **Met.**
4. The Phase 2 `security/credentials.rs` Windows Credential Manager boundary and the synthetic
   `tests/credentials.rs` proof are reused. The existing references are preflight-only; Phase 4
   generalizes the boundary to product API-key references. **Met for reuse.**
5. The Phase 3 `project_activity_events` table (V16) already recognizes `resource_allocated`; the typed
   launch-action table (V17) already validates application, terminal, URL, and folder actions but is
   project-owned only. Both are extended, not duplicated. **Met.**
6. The existing frontend shell, typed in-memory navigation, density contract, semantic tokens,
   shadcn/Base UI controls, UI SDK boundaries, and accessible table/list patterns are reused. No
   router, URL state, or browser storage is introduced. **Met.**
7. Manual Windows 11 acceptance for earlier phases, real launch smoke checks, packaged-installer smoke
   checks, and hosted CI remain pending. They do not block implementation and are never inferred.

## 2. Scope boundary

Phase 4 delivers the complete Resources product area:

- Exactly three fixed categories: AI Coding, LLM & API Access, and Other Developer Resources.
- Resource listing, search, filters, detail, references, and ownership lifecycle.
- Multiple accounts per resource.
- Resource-shared and account-specific allowances, overrides, reset/expiry derivation, usage records,
  verification timestamps, and display-only aggregation.
- API-key metadata, Windows Credential Manager references, masking, explicit reveal/copy, and archive.
- A manually curated model list and descriptive associations.
- Potential resources, including source URL, notes, redacted evidence attachments, and claim.
- Resource-project allocation and the project workbench Resources panel.
- Resource archive, trash, retention, and history.
- Resource launch actions.
- Resource/account attachments, encrypted revisions, encrypted trash, shared references, export
  cleanup, and suspected-secret purge.
- Accessibility, keyboard operation, and Windows 11 Credential Manager verification.

Phase 4 extends existing identity, storage, credential, attachment, launch-action, and activity
surfaces. It does not add a second resource identity, a second attachment protocol, a second
Credential Manager implementation, a second launch-action implementation, or a second project
activity stream.

Out of scope for Phase 4:

- Overview summary, attention items, Ready to use selection, and resource summaries (Phase 5).
- Usage Journal recording, pause, clear, export, retention, or any journal UI (Phase 6). Phase 4
  resource history is not the Usage Journal.
- Cloud sync, user accounts, multi-user collaboration, remote storage, or cross-device migration.
- AI features, LLM calls, agent integration, the deferred UI SDK Agent Bridge, or automatic content
  sharing.
- GitHub API, provider APIs, automatic balance retrieval, automatic API-key tests, automatic account
  login/switching, OAuth, live model catalogues, or usage import. Every Phase 4 balance is manual or
  explicitly verified by the user.
- Generic/custom resource categories or a taxonomy editor. Three categories are fixed.
- Automatic CLI usage collection, scraping, OCR, keystroke/clipboard/screenshot surveillance, or
  background polling.
- Arbitrary dashboard layout editing, card grids, external theme installation, or a theme picker.
- A generic shell executor, command-string interpolation, secrets in launch arguments, or secret
  access from document rendering.
- Deleting resources without archive and trash. Permanent deletion is limited to the explicit
  archive-first, confirmed, 30-day-retention workflow below.
- Product-owner acceptance. That is recorded separately.

## 3. Reused foundations and invariants

- **Database:** `AppDatabase`, WAL, foreign keys, busy timeout, and append-only Refinery migrations.
  Phase 4 uses V18 onward. Reserved numbers may be renumbered in order if the migration tip changes;
  they are never skipped or reused.
- **Resource identity:** one canonical resource per product/service. Access methods are launch actions
  under that resource, never duplicate resources. A resource may exist without an account, allowance,
  launch action, model, allocation, or attachment.
- **Phase 3 project identity:** `projects` and project statuses are reused unchanged. Allocation joins
  the existing project record and never creates a second project or a second project detail surface.
- **Phase 3 activity:** `project_activity_events` remains the only project activity stream. Allocation
  uses the existing `resource_allocated` event type with non-secret metadata. No second activity table,
  no Git event, and no consumption event are created.
- **Phase 3 launch actions:** the existing typed `application`, `terminal`, `url`, and `folder`
  validation and process-launch boundaries are extended to resource ownership. No shell executor,
  no command string, no secrets in arguments, and no capability expansion.
- **Phase 2 attachments:** the existing `MLATTCH1` DPAPI-wrapped AES-256-GCM envelope, SHA-256 content
  hashing, private/shared classification, redaction confirmation, local secret detection, quarantine,
  purge, export warning, reference counting, and project-store confinement are reused. Resource/account
  attachments use the same envelope and scanning rules.
- **Phase 2 Credential Manager:** the existing `keyring` 4.2.0 boundary, strict reference parsing,
  zeroizing reads, synthetic Windows proof, and content-free credential errors are reused. Phase 4 adds
  a production credential namespace and never stores a raw secret in SQLite, Markdown, logs, errors,
  crash reports, attachments, or source control.
- **Phase 2/3 recovery invariants:** atomic writes, same-directory staging, path canonicalization,
  confinement, source-preserving conflict behavior, and reference-counted attachment removal remain in
  force. Phase 4 must not weaken a Phase 2 or Phase 3 recovery guarantee.
- **UI:** semantic tokens only, no hardcoded theme colors or typography, compact data-dense layouts,
  accessible names, visible focus, keyboard operation, reduced-motion respect, and persisted settings
  in SQLite. Resource details remain canonical on the Resources page; the workbench links to them.
- **Navigation:** the existing typed in-memory navigation is extended with an optional selected resource
  ID. No router, URL, hash, deep link, browser history, or browser storage is added.
- **Verification:** every native command runs through
  `powershell -NoProfile -File scripts/native.ps1 <command>`.

## 4. Milestone sequence

| Order | Milestone | Outcome | Depends on |
| --- | --- | --- | --- |
| 1 | P4-M1 | Resource identity, fixed categories, ownership, potential resources, listing, and detail foundation | Phase 3 complete |
| 2 | P4-M2 | Multiple accounts, shared/account-specific allowances, overrides, reset/expiry states, and readiness derivation core | P4-M1 |
| 3 | P4-M3 | Manual usage records, verification timestamps, allowance history, and display-only aggregation | P4-M2 |
| 4 | P4-M4 | API-key metadata and Windows Credential Manager integration | P4-M2 |
| 5 | P4-M5 | Manually curated models and descriptive project associations | P4-M1 |
| 6 | P4-M6 | Resource-project allocation, project list count, and project activity | P4-M2, P4-M3 |
| 7 | P4-M7 | Resource/account archive, 30-day trash, retention, and resource history | P4-M1–P4-M6 |
| 8 | P4-M8 | Resource/account attachment storage and shared references on the Phase 2 attachment foundation | P4-M7 |
| 9 | P4-M9 | Encrypted attachment revisions and trash, export cleanup, suspected-secret purge, and purge integration | P4-M8 |
| 10 | P4-M10 | Resource launch actions and final readiness/access-route wiring | P4-M7, P4-M9 |
| 11 | P4-M11 | Phase 4 acceptance, regression, accessibility, and Windows closure (corrective only) | P4-M1–P4-M10 |

P4-M1 through P4-M10 are implementation slices. P4-M11 is a verification and closure slice and may
produce corrective fixes only, with no new scope. Each milestone is assigned to exactly one
`merlin-worker` and ends with the slice closeout. A milestone that provably cannot fit one bounded
worker returns `MERLIN_STATUS: SPLIT_REQUIRED` with a proposed two-part split; the supervisor then runs
one plan-amendment worker to record that split here before dispatching the first sub-slice. A worker
never shrinks scope or weakens a gate to fit, and never splits itself silently.

## 5. Milestone details

### P4-M1 — Resource identity, fixed categories, ownership, listing, and detail foundation

Build:

- V18 adds `resources`, `resource_references`, and an append-only non-secret
  `resource_history_events` table.
- `resources` stores name, description, category (`ai_coding`, `llm_api`, `other_developer`),
  ownership (`potential`, `owned`, `archived`), product information, optional source URL for potential
  resources, `claimed_at`, archive metadata, and timestamps. The archive fields are schema-only here;
  P4-M7 supplies the archive/trash workflow.
- Potential resources use the same resource record. A potential resource may store a source URL,
  description/notes, and references. Claiming is an explicit ownership transition `potential` to
  `owned` with `claimed_at`; it preserves the same record and writes history. No separate claim inbox,
  review queue, or second potential-resource identity is created. Evidence attachments arrive in
  P4-M8/P4-M9.
- `resource_references` stores a label and an HTTPS URL validated by the existing HTTPS rules. No URL
  is fetched; an external reference opens only on explicit user action in the system browser.
- `resource_history_events` records non-secret resource/ownership/reference events. Later milestones
  append account, allowance, usage, credential, allocation, and lifecycle events. It never stores
  secrets, attachment content, or document content.
- Commands: `resources_list`, `resource_get`, `resource_create`, `resource_update`,
  `resource_claim`, `resource_reference_add`, and `resource_reference_remove`. List supports search,
  fixed category filters, ownership filters, and readiness filters.
- UI: replace the Phase 3 `ResourcesPage` placeholder with a compact expandable list, not cards. Show
  fixed category filters/sections, counts, search, ownership status, derived readiness, and useful
  allowance summary when one exists. Rows expand inline to show accounts (honest empty state until
  P4-M2). Resource detail is one scrollable page with overview and references; sections that do not
  exist yet show an honest not-yet-available state rather than fabricated records.
- Readiness is a pure derived value, never a stored resource status. Until P4-M10 wires enabled
  resource launch actions into the derivation, the command boundary reports `Unknown` for an owned
  resource instead of claiming `Available`. The derivation function itself is introduced here and
  completed in P4-M2/P4-M10.
- Creation checks for a case-insensitive name match and offers the existing resource instead of
  silently creating a duplicate. Multiple access methods cannot create multiple resource rows because
  access methods are not resource identity.

Acceptance:

- Only the three fixed categories can be stored or selected. No custom category, category editor, or
  free-text category escapes validation.
- A resource can be created, edited, searched, filtered, opened, and claimed without an account,
  allowance, launch action, model, allocation, or attachment.
- Potential and owned ownership states are visibly distinct and persist across restart. The archived
  enum and filter are present so persisted rows can be read, but the archive workflow itself is
  introduced in P4-M7; no archived row is fabricated before then.
- Source URLs and references accept only validated HTTPS URLs; they are inert until clicked.
- A resource is never presented as Available while access routes are unevaluated. Unknown is never
  displayed as zero or as a fabricated available state.
- The compact list, filters, expansion, and detail are keyboard operable with accessible names.
- The Phase 3 placeholder tests are replaced by real resource assertions, not deleted or weakened.

Verification:

- Unit: category and ownership validation, potential-to-owned claim, reference URL validation, list
  search/filter predicates, readiness state typing, and history-event minimization.
- Integration: V18 migration, restart round trips, duplicate-name detection, invalid category
  rejection, and archived-row search.
- Frontend/accessibility: compact list, expandable accounts placeholder, fixed filters, focus, names,
  empty/loading/error states, and no fabricated counts or balances.
- Native: `pnpm format:check`, `pnpm typecheck`, `pnpm lint`, `pnpm test:frontend`, `pnpm test:rust`,
  and `pnpm test:rust:harness`.

Dependencies: Phase 3 automated acceptance (D-090).

### P4-M2 — Accounts, allowances, overrides, reset/expiry, and readiness derivation core

Build:

- V19 adds `resource_accounts` and `allowances`.
- Accounts store a label, optional email, notes, and status (`active`, `idle`, `unassigned`,
  `archived`). Email is never required. One resource has zero or more accounts.
- Allowances store name, scope (`resource_shared` or `account_specific`), nullable account, nullable
  `overrides_allowance_id`, initial/consumed/remaining amounts, unit, reset type and schedule, expiry,
  status, last verified timestamp, aggregation group/basis, and notes. One account may have multiple
  allowances, such as a recurring quota plus promotional credits. Scope invariants are enforced: a
  shared allowance has no account; an account-specific allowance requires an account; only an
  account-specific allowance may override the resource-shared allowance it replaces for that account.
- Amounts are nullable. `Unknown` is represented by null or an explicitly unknown value, never by
  zero. Amounts use canonical decimal text and fixed-point comparison/display; floating-point storage
  is not introduced. `remaining` is never inferred from missing data.
- `expired` is derived when `expires_at` has passed and takes presentation precedence over a prior
  verification state. It is never written as a user-selected source status. A reset that has occurred
  since the last verification makes the current cycle `Expected` until explicitly checked.
- Reset schedules support daily, weekly, monthly, fixed-date, rolling-window, and custom-date. The
  schedule is stored and evaluated on read using stored timestamps; no background timer or polling
  mutates allowances.
- Effective allowance resolution: a resource-shared allowance is represented once at resource level
  and is never copied into each account. An account-specific override replaces the referenced shared
  allowance only for that account's effective view; it is never added to it. The shared record remains
  the source for every other account.
- Readiness derivation core: a pure function from ownership, enabled access routes, account state,
  and the effective allowance context. The PRD rules are encoded exactly:
  - Potential or archived ownership is not Available.
  - `Active` is the only account status that positively establishes an account route. `Idle` and
    `Unassigned` do not establish readiness. `Archived` accounts cannot be used.
  - The resource must have an enabled declared access route. In this plan an access route is an
    enabled resource launch action, which is introduced in P4-M10. Until then the command layer must
    not claim Available.
  - A route is capacity-ready when it has no allowance requirement, or a non-expired resource-shared
    allowance of known Verified/Expected capacity, or an Active account with a non-expired allowance
    of verified or explicitly Expected capacity.
  - Unknown or Stale account/allowance data surfaces `Unknown`, never Available. Expired, archived,
    disabled, or otherwise blocked routes surface `Unavailable`.
  - Expected is always shown as expected, not provider-verified.
- Commands: account create/update/status, allowance create/update/status, and reads for resource
  detail and list summaries. No usage command is introduced until P4-M3. `Verified` and
  `last_verified_at` are reserved for the explicit P4-M3 verification action; M2 may store only
  declarative Expected, Stale, or Unknown base states, and Expired remains derived.
- UI: account list/expansion, inline quick edit, account status, allowance detail with shared once and
  overrides explicitly identified, expiry/reset state, last-verified display, readiness filters, and
  allowance-status filters for expiring, Expired, Expected, Stale, and Unknown. `expiring` is a derived
  filter for a non-expired allowance whose `expires_at` falls within the next seven days; it is not a
  stored status. No aggregate total is shown until P4-M3 implements aggregation eligibility.

Acceptance:

- Multiple accounts per resource persist independently; status transitions survive restart. Account
  status never changes an allowance's status or balance.
- A resource-shared allowance is displayed once at resource level, not copied into account totals.
- An account-specific allowance may override one shared allowance for that account and never adds to
  it. Removing an override restores the shared view deterministically.
- Expiry is derived with precedence over prior verification. A passed reset shows the new cycle as
  Expected until checked. No background job changes stored allowances.
- Unknown values are never shown as zero and never contribute to a definitive total.
- Readiness is derived, never stored. Ownership, account status, allowance status, and readiness remain
  visually distinct.
- Keyboard operation covers account expansion, quick edit, filter changes, and allowance detail.

Verification:

- Unit: account status rules, scope/override invariants, expiry precedence, reset-cycle derivation,
  unknown-versus-zero, and a readiness truth table covering potential, archived, owned, no route,
  disabled route, Active/Idle/Unassigned/Archived accounts, shared allowance, override, expired,
  unknown, stale, expected, and verified.
- Integration: V19 migration, shared/override round trips, restart, malformed/foreign identifiers, and
  shared balances not copied or double-counted.
- Frontend/accessibility: account expansion, allowance detail, override labeling, status distinctions,
  keyboard operation, names, and empty/error states.
- Native: the standard frontend/Rust gates.

Dependencies: P4-M1.

### P4-M3 — Manual usage records, verification timestamps, and display-only aggregation

Build:

- V20 adds `usage_records` and any missing explicit verification metadata on allowances.
- Usage records store allowance, amount, unit, recorded time, source (`manual` or `imported`), and
  notes. Phase 4 creates only `manual` records; no importer exists, so `imported` is never fabricated.
- A manual usage record appends history and may update a known current balance only as a user-stated
  adjustment. It never sets an allowance to `Verified`, never advances `last_verified_at`, and never
  presents the balance as provider-verified. A complete user-supplied current balance is shown as
  Expected with its manual provenance; an incomplete balance remains Unknown.
- An explicit verification action is the only path that sets `Verified` or advances
  `last_verified_at`. It records the user's verification timestamp and source values. A provider check
  is never simulated or inferred.
- Reset/expiry presentation is re-evaluated after usage and verification without a background writer.
- Aggregation is a display calculation only. It is allowed only when allowances share the same
  resource, account or explicitly shared scope, unit, and simultaneous availability, and their
  provider terms establish additive balances. A manually declared additive group is allowed only with
  visible `manually_declared` provenance. An override is never aggregated with the shared allowance it
  overrides. Different billing systems, differently scoped shared balances, and Unknown, Stale, or
  Expired values are excluded from a definitive total. Native coding-tool credits remain under their AI
  Coding resource; BYOK API credits remain under their LLM & API resource. No cross-category or
  cross-billing-system aggregate is produced. Source allowances and provenance are preserved; no merged
  balance is persisted as a new source of truth.
- UI: allowance usage history, verification timestamp, manual/expected labeling, per-allowance status,
  and aggregate display with unit, scope, basis, and provenance visible. An incomplete aggregate shows
  the excluded members rather than a definitive total.

Acceptance:

- Manual usage records survive restart and are visibly manual, not provider-verified.
- The last-verified timestamp changes only on explicit verification. Usage alone does not claim
  verification, and manual records never upgrade an allowance to Verified.
- A passed reset becomes Expected until checked; a passed expiry is Expired even when a prior
  verification exists. Unknown remains distinct from zero.
- Aggregation never includes an override with its shared allowance, never merges different units,
  billing systems, or AI Coding and LLM & API categories, never treats Unknown/Stale/Expired as a
  definitive total, and never persists a merged source balance.
- Usage and verification actions are keyboard operable and announced.

Verification:

- Unit: usage application and provenance, verification timestamp rules, reset-cycle behavior,
  expiry precedence, fixed-point amount parsing, and every aggregation eligibility/ineligibility case.
- Integration: V20 migration, usage/verification round trips, manual records never becoming verified,
  shared/override aggregation exclusion, and restart.
- Frontend/accessibility: usage history, verification control, manual labels, aggregate provenance,
  incomplete totals, keyboard operation, and names.
- Native: the standard frontend/Rust gates.

Dependencies: P4-M2.

### P4-M4 — API-key metadata and Windows Credential Manager integration

Build:

- V21 adds `api_keys` (account, label, credential reference, optional non-secret masked identifier,
  created/last-used/archived timestamps). A raw key is never stored in SQLite.
- Generalize the existing `security/credentials.rs` boundary to a production credential reference
  namespace while preserving the existing preflight reference parser and proof behavior. The existing
  `keyring` dependency, zeroizing reads, strict parsing, and content-free error mapping are reused. No
  plaintext fallback is added.
- Commands: create/update-label/archive/list/reveal/hide/copy. The raw secret crosses the native
  boundary only for create and an explicit reveal/copy action. List responses never include it.
  Copy writes only on explicit user action; if the native clipboard is used, the secret is not
  returned to the frontend. If reveal returns the secret to the trusted Merlin-owned UI, it is held only
  for the explicit reveal and cleared on hide, navigation, or unmount. No clipboard read, monitoring,
  or journaling is introduced.
- `masked_identifier` is an optional user-provided non-secret hint. It is never derived from the raw
  secret, so no fragment of the key is persisted.
- `last_used_at` is set only from a reliable source. Phase 4 has no automatic provider check and no
  reliable use signal, so it remains unknown rather than "never used".
- Account detail shows multiple keys per account, labels, archived state, masked display by default,
  explicit reveal/hide, and explicit one-click copy. Account archival hides active key actions; it does
  not silently delete secrets.
- Credential Manager failure fails closed with a content-free error. Deleting a credential happens only
  on the explicit permanent-purge path in P4-M7, never as a side effect of a read, archive, or failure.
- No automatic API key test, provider request, login, or usage refresh is performed.

Acceptance:

- Multiple keys per account persist with labels and archive state.
- Masking is the default. Reveal and copy require explicit user action. No list, summary, launch
  action, activity event, history event, Markdown document, attachment, or log contains the secret.
- SQLite and WAL scans for a synthetic key fail to find the secret; errors are content-free.
- A real Windows Credential Manager round trip succeeds with test cleanup and leaves only a validated
  non-secret reference in SQLite.
- Archiving a key does not erase metadata. Permanent secret deletion is tied to the owning
  account/resource purge path and is retry-safe.
- No automatic key verification or provider call occurs.

Verification:

- Unit: strict production/preflight references, label/mask validation, archive rules, error mapping,
  and no-secret serialization.
- Integration: V21 migration, key CRUD, account association, archived-account behavior, and list
  responses without secrets.
- Security: synthetic secret absent from SQLite, WAL, error strings, and any written Markdown or
  history; real Windows Credential Manager round trip with cleanup.
- Frontend/accessibility: multiple keys, mask/reveal/hide, copy confirmation, archive confirmation,
  keyboard operation, names, and reduced-motion-safe feedback.
- Native: the standard frontend/Rust gates plus `--test credentials`.

Dependencies: P4-M2.

### P4-M5 — Models and descriptive associations

Build:

- V22 adds `resource_models` and descriptive project associations.
- Models belong to a provider resource; store name, optional description/pricing note, active flag,
  and timestamps. The list is manually curated. No live catalogue, scraping, provider sync, or
  background refresh is introduced.
- Project associations are descriptive join rows. They may state that a project uses or prefers a
  model, but they never claim measured consumption, allocate usage, change allowance balances, or make
  a resource ready.
- No harness measurement entity is introduced. A model's harness note, if any, is descriptive text and
  never presented as measured per-harness consumption. The same rule applies to project associations.
- Models are optional. Other Developer Resources, MCP servers, skills, repositories, and
  non-credit resources are not forced to have credit, usage, allowance, or model fields.
- Hackathon rewards and promotional offers use the same resource, account, allowance, reference,
  notes, and expiry fields when they are tracked. An unclaimed reward is a potential resource; claiming
  it transitions the same record to owned. Awarded amount, redemption, restrictions, and expiry use the
  allowance/notes fields; no separate reward ledger or duplicate balance accounting is introduced.
- UI shows a model list in resource detail only when models exist, with active/inactive state and
  project associations labeled descriptive. No pricing claim becomes a balance.

Acceptance:

- Models and associations persist across restart and are editable manually.
- Associations never alter readiness, allowance status, usage records, or project activity.
- No live model catalogue or external fetch exists.
- Non-credit resources remain usable without credit/usage/model fields.
- A reward that becomes a resource has one source balance and no duplicate accounting.
- Keyboard operation and labels cover model creation/editing and association changes.

Verification:

- Unit: model validation, active/inactive behavior, association dedupe, and descriptive-only
  invariants.
- Integration: V22 migration, model CRUD, project association round trips, and no allowance/usage
  mutation from an association.
- Frontend/accessibility: optional model section, association labels, keyboard operation, and names.
- Native: the standard frontend/Rust gates.

Dependencies: P4-M1.

### P4-M6 — Resource-project allocation and project activity

Build:

- V23 adds `resource_project_allocations` as a join of resource, project, allocated time, and optional
  notes. Allocation is idempotent for the same pair; removal removes only the join.
- Commands: allocate, unallocate, list allocations for a project, and list projects for a resource.
  Only owned, non-archived resources may be newly allocated. Potential and archived resources are not
  silently allocated.
- Allocation is not measured consumption. It never changes allowance balances, usage records,
  readiness, or credential state. Removing an allocation never deletes the resource, account,
  allowance, attachment, or project.
- Allocation inserts the existing `resource_allocated` Merlin event into `project_activity_events` with
  non-secret metadata: resource identifier and category. Summary text is bounded and content-free.
  No new event type is invented for unallocation; removal is recorded in resource history instead.
  Allocation and removal never fabricate Git activity or consumption.
- The project workbench Resources panel replaces the Phase 3 honest placeholder with allocated
  resources and relevant accounts. It supports allocation and removal here. Resource details remain
  canonical on the Resources page. Selecting a resource uses the existing typed in-memory navigation
  with an optional selected resource ID; no router or deep link is added.
- The project list gains the deferred "Resources allocated" count, sourced from the join. The project
  detail shows the same allocation surface without duplicating resource detail.

Acceptance:

- Allocations survive restart; duplicate allocation is idempotent; removal leaves resource and project
  intact.
- The workbench Resources panel shows only real allocations and accounts, with an honest empty state
  and no fabricated usage, balance, or consumption. Allocation/removal are keyboard operable and
  announced.
- Allocating a resource emits one factual Merlin activity event; removal does not fabricate activity.
- Opening a project or the workbench does not create allocation, activity, or consumption.
- The project list count is a count of allocation joins, never a usage total.

Verification:

- Unit: allocation eligibility, idempotence, removal, project counts, activity summary/metadata
  minimization, and no consumption mutation.
- Integration: V23 migration, allocation round trips, activity insertion, archived-resource rejection,
  resource/project deletion boundaries, and restart.
- Frontend/accessibility: workbench Resources panel, allocation/removal, canonical navigation,
  project list count, keyboard operation, names, and empty/error states.
- Native: the standard frontend/Rust gates plus the Phase 3 `activity_db` regression.

Dependencies: P4-M2, P4-M3.

### P4-M7 — Resource archive, trash, retention, and history

Build:

- V24 completes archive/trash metadata and retention behavior for resources, accounts, and allowances.
  Existing archive fields from V18 are used; no deletion path bypasses archive.
- Resource archive is reversible and stores the prior ownership status, archive reason, and timestamp.
  Restore returns to the valid prior status deterministically. Archived resources are excluded from
  default active views but remain searchable and restorable. Archiving never deletes dependent
  accounts, allowances, credentials, references, attachments, models, or allocations.
- Account archive/restore uses the existing account status. Archived accounts cannot be used for
  readiness or new keys. Allowances can be moved to trash without losing their source values or usage
  records; no new allowance status enum is introduced. An override that depends on a removed shared
  allowance is resolved explicitly, never silently re-pointed.
- Permanent deletion requires an archived resource or account, or an allowance that has been explicitly
  removed from its account or resource, plus explicit confirmation and entry into a 30-day trash
  recovery window. Trash is excluded from active views and remains restorable until purge. Purge is
  explicit and only permitted after the retention window; there is no background polling or automatic
  time-based deletion. A record past its window remains in trash until the user acts.
- A resource with an active project allocation cannot be permanently purged until the allocation is
  removed. Purging a resource tree deletes accounts, allowances, models, allocations, references, and
  non-secret history only after the confirmation; it deletes Credential Manager entries before
  metadata finalization and is retry-safe. P4-M9 and P4-M10 extend the purge inventory to attachments
  and launch actions; until those slices exist, those classes cannot exist.
- Resource history display shows chronology for resource, account, allowance, usage, verification,
  credential, allocation, archive, and trash events with non-secret labels. History is not the Usage
  Journal and does not collect document, attachment, or secret content.
- Destructive controls require clear confirmation, show what will be retained, and announce results.

Acceptance:

- Archive and restore preserve all data and survive restart. No archive, trash, or purge action
  fabricates activity or zeroes unknown values.
- Trash recovery works within the window; purge is refused before the window, refused while an
  allocation exists, and requires explicit confirmation. There is no background deletion.
- Permanent purge removes only the intended resource tree and deletes credential entries with a
  retry-safe order.
- History is factual, chronological, source-labeled, and content-free.
- Keyboard operation covers archive, restore, trash, restore, purge confirmation, and history
  navigation with accessible names and focus return.

Verification:

- Unit: archive/restore transitions, prior-status fallback, retention eligibility, allocation purge
  guard, history ordering, and content minimization.
- Integration: V24 migration, archive/trash/restore/purge round trips, restart, failed credential
  deletion retry, and no unintended resource deletion.
- Security: purge deletes credential entries and never writes secrets into history or errors.
- Frontend/accessibility: destructive confirmations, focus return, archive filters, trash view,
  history, and announced result messages.
- Native: the standard frontend/Rust gates.

Dependencies: P4-M1–P4-M6.

### P4-M8 — Resource/account attachment storage and shared references

Build:

- V25 generalizes the Phase 2 attachment ownership model instead of creating a second attachment
  protocol. Existing project attachments remain valid and unchanged in behavior. Resource and account
  attachments are added as private, encrypted managed attachments; project document references,
  shared `assets/` registration, and Phase 2 reference-count semantics remain intact.
- Managed resource/account attachment payloads live in a confined Merlin resource store keyed by the
  owning resource, with the same same-directory staging, atomic publication, SHA-256 verification,
  and no plaintext fallback as Phase 2. Project attachments stay in the Project Store.
- An attachment can be referenced by multiple records. Removing one reference removes only that
  reference; it never deletes the payload. A payload becomes eligible for explicit removal only when
  no available reference remains. Shared references are metadata links, never duplicate payload copies.
- Reuse the D-080 `MLATTCH1` envelope with per-payload context, the redaction confirmation, bounded
  local secret detection, import refusal, quarantine, active-copy purge, export warning, reference
  counting, and content-free errors. A quarantined attachment is blocked from preview, new references,
  export, and derivative creation. Purge never modifies external files.
- Resource and account detail adds a References/Attachments section. Import requires the explicit
  redaction confirmation and warns that encryption does not replace redaction. Export requires the
  sensitive-attachment warning and never leaves plaintext temporary material behind. Ordinary
  attachment removal/trash is deferred to P4-M9; this slice supports reference removal, quarantine, and
  purge of active copies only.
- No revision or trash class is claimed in this milestone; P4-M9 adds them and extends the purge
  inventory. UI copy must not imply versions or trash exist before P4-M9.
- The Phase 2 attachment tests and project attachment behavior are regression gates for this slice.

Acceptance:

- Resource/account attachments are encrypted at rest with the same envelope and do not fall back to
  plaintext when DPAPI/protection is unavailable.
- Full-secret imports are refused; suspected exposed attachments can be quarantined and purged from
  active managed copies. No raw secret enters SQLite, WAL, logs, history, Markdown, or errors.
- Shared references work: removing one reference does not delete a payload still referenced by
  another record.
- Project attachment behavior, project document references, and Phase 2 recovery semantics do not
  regress.
- Export warns for sensitive attachments; a failed export leaves no plaintext partial or temporary
  file behind.
- Reference removal, import, export, quarantine, and active-copy purge are keyboard operable and
  announced. Ordinary attachment removal is not offered before P4-M9.

Verification:

- Unit: owner resolution, reference counting across owners, redaction confirmation, secret refusal,
  quarantine state, export warning, and content-free error mapping.
- Integration: V25 migration of existing project attachments, resource/account attachment round trips,
  DPAPI envelope round trips, restart, and shared-reference removal.
- Filesystem/recovery: temporary directories, atomic publication failure, missing payload, path
  traversal, and simulated write failure.
- Security: synthetic secret absent from SQLite/WAL/logs; no plaintext fallback; quarantine blocks
  render/export; Phase 2 attachment security suite passes.
- Frontend/accessibility: resource/account attachment section, import/export, reference removal,
  quarantine, keyboard operation, names, and destructive confirmation.
- Native: the standard frontend/Rust gates plus `--test docs_attachments --test attachment_envelope
  --test attachment_sensitive_data`.

Dependencies: P4-M7.

### P4-M9 — Encrypted attachment revisions, trash, export cleanup, and suspected-secret purge

Build:

- V26 adds encrypted managed revisions and trash for resource/account attachments. Revision payloads
  use the D-080 envelope with their own context and are content-hash deduplicated. Retain the latest 30
  revisions per attachment, matching the bounded revision policy in `DOCS-AND-VAULT.md` §8; autosave
  does not create a revision; a replacement requires explicit user action and the same redaction
  confirmation and secret detection as import. No plaintext revision exists.
- Removing a resource/account attachment moves it to an encrypted trash entry with a 30-day recovery
  window, restore, and explicit purge. The Phase 2 project attachment removal behavior is unchanged;
  project attachments do not gain an unrequested version/trash model, and the Phase 2 regression suite
  must still pass.
- Export writes directly to the user-chosen destination or through a same-directory staged file that
  is removed on failure. No plaintext temporary, pending, or partially written export material is left
  behind. Completed external exports are outside Merlin's control; known external locations are
  reported and never silently recalled.
- Suspected-secret purge covers every managed class for the affected attachment: active payload,
  derivatives, revisions, trash entries, and pending export staging. It deletes files before a single
  transactional metadata finalization, retries safely after partial file removal, and reports external
  locations without modifying them.
- Resource/account purge from P4-M7 is extended to attachments: all owning resources/accounts use the
  same attachment purge inventory and retry-safe ordering. A resource/account cannot be reported
  permanently deleted while a managed attachment class remains.
- Quarantine blocks preview, export, new references, revision creation, and trash restore until the
  issue is resolved or purged.

Acceptance:

- Encrypted revisions and encrypted trash survive restart, are deduplicated, and do not fall back to
  plaintext.
- Purge removes every managed active copy, derivative, revision, trash entry, and pending export
  staging entry for the attachment. External completed exports are reported, not recalled.
- Export cleanup leaves no plaintext partial or temporary file behind after a simulated failure.
- Project attachment removal and Phase 2 recovery behavior remain unchanged.
- The 30-day trash window is enforced on explicit restore/purge; no background polling deletes files.

Verification:

- Unit: revision retention/dedupe, trash eligibility, purge inventory, quarantine blocking, and
  content-free errors.
- Integration: V26 migration, replacement/revision/trash round trips, resource/account purge
  integration, and restart.
- Filesystem/recovery: temporary directories, simulated partial file deletion, atomic export failure,
  and retry-safe purge.
- Security: every managed class encrypted; purge removes synthetic secret material from active,
  derivative, revision, trash, and staging paths; external locations are never modified.
- Frontend/accessibility: revision/trash views, restore/purge confirmations, export warnings, keyboard
  operation, and announced results.
- Native: the standard frontend/Rust gates plus the Phase 2 attachment and Docs regression suites.

Dependencies: P4-M8.

### P4-M10 — Resource launch actions and final readiness wiring

Build:

- V27 generalizes the Phase 3 `launch_actions` owner from project-only to explicit owner type/id
  (`project` or `resource`) while migrating existing project rows unchanged. No second launch-action
  table, no shell executor, and no capability expansion.
- Resource actions use the existing typed kinds: `application`, `terminal`, `url`, and `folder`.
  Application/terminal actions use an executable plus a structured argument array; URL is validated
  HTTPS and opens through the existing system browser boundary; folder is a canonical existing
  directory opened through the existing system file-manager boundary. Shell/script hosts remain denied.
  Resource actions reject the repository-path compatibility token because they have no repository
  context; project actions keep their existing token behavior. No secret is accepted in a label,
  argument, URL, or working directory.
- Resource detail gains the launch-actions section: create/edit/enable/disable/delete, explicit preview
  of the configured executable and arguments before execution, and content-free failure messages.
  Launching a resource does not create project activity, usage, consumption, or a readiness change.
- Final readiness wiring: enabled resource launch actions now supply the access-route input to the
  P4-M2 derivation. The complete truth table is applied to the list, detail, filters, and summaries.
  No available claim is made without an enabled route; Unknown, Stale, Expired, blocked, archived, and
  disabled cases remain distinct. The transitional Unknown state from P4-M1/P4-M2 is removed.
- The project workbench Resources panel continues to show allocations and relevant accounts; resource
  quick actions remain canonical on the Resources page unless an existing accepted surface already
  exposes them.

Acceptance:

- Project launch actions behave exactly as before. Every resource action kind validates and rejects
  unsafe configuration with content-free errors.
- Terminal actions never interpret a shell string. Resource actions never interpolate repository paths
  or secrets.
- Launching a resource creates no project activity and no usage/consumption. It does not modify
  allowance balances or verification timestamps.
- The derivation matches every PRD readiness case: owned/non-archived, enabled route, no allowance
  requirement, shared Verified/Expected, Active account Verified/Expected, override replaces shared,
  Unknown/Stale yields Unknown, and blocked/archived/disabled/expired yields Unavailable.
- Unknown remains distinct from zero in all list/detail/filter surfaces.
- Launch-action configuration and execution are keyboard operable and announced.

Verification:

- Unit: owner migration rules, per-kind validation, argument handling, shell-host denial, URL/folder
  checks, secret rejection, repository-token rejection for resource actions, and the complete
  readiness truth table.
- Integration: V27 migration and project-action regression, resource action CRUD/execute, readiness
  list/detail/filter updates, and zero activity/consumption after a launch.
- Security: no shell, no command interpolation, no secret exposure, no capability expansion, and no
  activity or usage fabrication.
- Frontend/accessibility: action editor, preview, enable/disable, errors, keyboard operation, names,
  and reduced motion.
- Windows: real resource launch smoke checks are manual and pending; automated tests use injected
  fakes.
- Native: the standard frontend/Rust gates plus the Phase 3 `launch_actions_db` and
  `launch_validation` regressions.

Dependencies: P4-M7, P4-M9.

### P4-M11 — Phase 4 acceptance, regression, accessibility, and Windows closure

Build:

- Corrective fixes only. No new feature scope, unplanned surface, or unrelated dependency. A corrective
  schema change, if a genuine failed gate requires one, uses a forward migration within the existing
  acceptance and is recorded.
- Run the complete Phase 4 verification matrix, the Phase 2 Docs and attachment regressions, the
  Phase 3 project/activity/launch regressions, accessibility checks, the theme checks, the production
  build, build isolation, and the production boundary.
- Verify the full purge inventory across resources, accounts, allowances, credentials, attachments,
  revisions, trash, pending exports, and launch actions after the final integration.
- Update `BUILD-STATUS.md`, this plan's status line, and `docs/DECISIONS.md` for material decisions.
  Update `README.md` only if a command changed.
- Record manual Windows 11 acceptance, real launch smoke checks, packaged-installer smoke checks, and
  hosted CI as pending unless actually verified.

Acceptance:

- Every Phase 4 acceptance statement in `docs/IMPLEMENTATION-PLAN.md` is covered by a passing
  automated check or an explicitly recorded manual item.
- Every requirement in §6 below maps to evidence from this plan.
- No Phase 2 Docs/attachment or Phase 3 project/activity/launch regression is accepted silently.
- The production package excludes harness and proof surfaces.
- No raw secret, document content, attachment payload, fabricated usage, fabricated activity, or
  fabricated resource state is introduced.
- Product-owner acceptance is not claimed.

Verification: the complete matrix in §7. Manual items remain explicitly pending.

Dependencies: P4-M1–P4-M10.

## 6. Acceptance requirement coverage

| Requirement | Treatment | Milestone |
| --- | --- | --- |
| No duplicate resource for different access methods | One canonical resource owns all launch actions; access methods never create a second resource. Creation detects a normalized-name match and offers the existing record. | P4-M1, P4-M10 |
| Three fixed categories | Database check and UI filters accept only AI Coding, LLM & API Access, and Other Developer Resources. No custom category path. | P4-M1 |
| Resource listing and details | Compact expandable list with counts, search, filters, ownership/readiness, account expansion, and one canonical scrollable detail page. | P4-M1–P4-M10 |
| Multiple accounts | Zero or more accounts per resource, each with independent status and optional email/label. | P4-M2 |
| Allowances and reset/expiry states | Shared and account-specific allowances; daily/weekly/monthly/fixed-date/rolling-window/custom-date schedules; derived expiry; Expected after reset until checked. | P4-M2 |
| Shared/account-specific allowance and override behavior | Shared balance displayed once and never copied; an override replaces it only for that account and is never added. | P4-M2, P4-M3 |
| Unknown distinct from zero | Nullable amounts and explicit unknown states; no zero substitution; definitive totals exclude unknown/stale/expired. | P4-M1, P4-M2, P4-M3, P4-M10 |
| Readiness/availability derivation | Pure derived function from ownership, enabled launch routes, account status, and effective allowance status. Unknown is surfaced for unknown/stale data; Unavailable for blocked/archived/disabled/expired. | P4-M2, P4-M10 |
| Aggregation eligibility | Display-only; requires same resource/scope/unit/simultaneous availability/additive terms; manual provenance visible; never aggregates overrides with shared, different billing systems, or unknown/stale/expired values. | P4-M3 |
| Manual usage records and verification timestamps | Append-only manual usage, never provider-verified; only explicit verification advances `last_verified_at`; reset cycles remain Expected. | P4-M3 |
| API-key metadata and Credential Manager integration | Metadata-only SQLite rows with validated credential references; raw keys in Windows Credential Manager; masked by default; explicit reveal/copy; no automatic test. | P4-M4 |
| Credential Manager references | Strict non-secret reference persisted; strict production/preflight parsing; real Windows round-trip proof with cleanup. | P4-M4 |
| Secrets never in SQLite/logs/Markdown | No raw secret in database, WAL, errors, history, Markdown, attachment content, or launch arguments; synthetic-secret scans. | P4-M4, P4-M8, P4-M9, P4-M10 |
| Models and descriptive associations | Manually curated model records; project/harness notes are descriptive and never imply measured consumption. | P4-M5 |
| Potential resources | Same resource identity with `potential` ownership, source URL, notes, references, claim transition, and later evidence attachments. No separate inbox. | P4-M1, P4-M8 |
| Resource-project allocation | Join record; allocation/removal in the workbench; project list count; existing `resource_allocated` activity; no consumption. | P4-M6 |
| Allocation does not imply consumption | Allocation never changes allowance, usage, readiness, or credentials; no usage/total is shown for an allocation. | P4-M6, P4-M10 |
| Archive/trash/history | Archive first, reversible restore, 30-day trash recovery, explicit purge, allocated-resource guard, factual non-secret history. | P4-M7 |
| Resource launch actions | Typed application/terminal/URL/folder actions under resource ownership; no shell; no secrets; no activity or consumption. | P4-M10 |
| Attachment storage | Reuse Phase 2 encrypted managed private attachments for resource/account evidence; no second protocol. | P4-M8 |
| Encrypted revisions and trash | New resource/account revisions and 30-day trash use the same envelope and are included in purge; project attachment behavior unchanged. | P4-M9 |
| Shared references | Multiple record references; removing one reference does not delete a referenced payload; no duplicate payload copies. | P4-M8 |
| Export cleanup | Sensitive-export warning; direct/staged export with no plaintext temp left behind; completed external exports are reported, never recalled. | P4-M8, P4-M9 |
| Suspected-secret purge | Detection refusal, quarantine, purge across active/derivative/revision/trash/pending-export classes, retry-safe ordering, external locations reported. | P4-M8, P4-M9 |
| Accessibility and keyboard operation | Lists, expansion, filters, account/allowance detail, masks, destructive confirmations, error/status messages, focus return, names, reduced motion. | P4-M1–P4-M11 |
| Windows 11 Credential Manager/workflow verification | Real Windows Credential Manager round trip and DB/WAL secret scans; manual Windows 11 workflow and packaged-installer acceptance recorded separately. | P4-M4, P4-M11 |
| No fabricated analytics or states | Empty/unknown/error states are honest; no zeros for unknown, no fabricated activity, no fabricated usage, no unverified availability. | P4-M1–P4-M11 |

## 7. Verification matrix

Every native command uses the repository entry point:
`powershell -NoProfile -File scripts/native.ps1 <command>`. A gate is not passed unless it actually runs
and exits 0. Hosted CI is unverified because GitHub CLI is unavailable.

| Gate | Command | Required evidence |
| --- | --- | --- |
| Format | `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` | Prettier and `cargo fmt --check` exit 0. |
| Types | `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` | All TypeScript projects exit 0. |
| Lint | `powershell -NoProfile -File scripts/native.ps1 pnpm lint` | Frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings` exit 0. |
| Frontend behavior | `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` | Resource list/detail, accounts, allowances, usage, credentials, models, allocation, archive/trash, attachments, and launch actions pass with keyboard/focus/name coverage. |
| Rust domain/integration | `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` | V18–V27 migrations, repositories, derivation, validation, attachment, credential, allocation, and purge tests pass. |
| Harness Rust | `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` | Harness-feature builds and tests pass. |
| Themes | `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` | Contrast and semantic-token checks pass for every bundled theme. |
| Chromium accessibility | `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e` | Resource workflows render and pass axe WCAG 2.0/2.1 A/AA checks and keyboard navigation. |
| Optimized harness | `powershell -NoProfile -File scripts/native.ps1 pnpm build:test-harness` | Harness builds; record the optimized harness SHA-256. |
| Real WebView2 | `powershell -NoProfile -File scripts/native.ps1 pnpm test:webview2` | Resources and existing project/workbench flows pass in a real WebView2 session. |
| Phase 2 Docs regression | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test docs_edit --test docs_conflicts --test docs_backup --test docs_trash --test docs_reconciliation --test docs_manifest --test docs_propagation` | 74 existing Phase 2 Docs tests still pass; no recovery behavior weakened. |
| Phase 2 attachment regression | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test docs_attachments --test attachment_envelope --test attachment_sensitive_data --test dpapi_aes_gcm --test credentials` | Encrypted attachment, secret detection, DPAPI, and Windows Credential Manager proofs pass. |
| Phase 3 project/activity/launch regression | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test projects_db --test layout_db --test settings_db --test todos_db --test milestones_db --test activity_db --test launch_actions_db --test launch_validation` | Existing Phase 3 behavior and activity/launch boundaries still pass. `projects_db` is the integration target that carries project lifecycle coverage; there is no standalone `project_lifecycle` integration target. |
| Phase 4 focused suites | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test resources_db --test resource_accounts_db --test resource_allowances_db --test resource_usage_db --test resource_credentials_db --test resource_models_db --test resource_allocations_db --test resource_lifecycle_db --test resource_attachments_db --test attachment_versions_db --test resource_launch_actions_db` | New Phase 4 repositories, derivation, purge, and security tests pass, including temporary-directory failure cases. |
| Secret scans | Covered by the focused credential/attachment/security suites | Synthetic secret absent from SQLite, WAL, history, errors, Markdown fixtures, attachments, revisions, trash, and pending export staging. |
| Build isolation | `powershell -NoProfile -File scripts/native.ps1 pnpm verify:build-isolation` | Production build excludes harness and proof surfaces. |
| Windows production build | `powershell -NoProfile -File scripts/native.ps1 pnpm tauri build --features custom-protocol,production --no-binary-patching` | Executable and NSIS installer build; record SHA-256 and size. |
| Production boundary | `powershell -NoProfile -File scripts/native.ps1 pnpm verify:production-boundary` | All gates pass for the built executable and installer. |
| Whitespace | `git diff --check` | Exit 0; no whitespace errors. |
| Manual Windows 11 acceptance | Not a command | Credential Manager workflow, resource creation/use, launch smoke checks, and packaged-installer smoke checks are performed by the product owner or recorded pending. Never inferred. |
| Hosted CI | Not available locally | Unverified because GitHub CLI is unavailable. |

## 8. Decisions and risks

### 8.1 Ordinary technical decisions resolved by this plan

1. **One resource, many access methods.** A resource row is the product identity; launch actions are
   access methods. Creation detects normalized-name duplicates and offers the existing resource rather
   than creating parallel records. No hard cross-category uniqueness rule is introduced because two
   legitimate products could share a name.
2. **Categories are a database enum and a fixed UI filter set.** No custom category table, taxonomy
   editor, or free-text category is introduced.
3. **Ownership, account status, allowance status, and readiness are separate.** Readiness is derived
   on read and never stored. Unknown is a first-class value derived from missing/non-authoritative
   data, never zero.
4. **Readiness uses enabled launch actions as declared access routes.** The authoritative model does
   not link launch actions to individual accounts, so account-specific eligibility is evaluated at the
   resource level: a resource has an enabled route precondition, and capacity readiness comes from a
   shared allowance or from at least one Active account with a non-expired Verified/Expected allowance.
   The truth table and UI keep the four states distinct. Until P4-M10 wires enabled launch actions, the
   intermediate UI shows Unknown rather than inventing an available state.
5. **Shared allowance is represented once; an account override replaces it only for that account.**
   No copied balances, no additive override, and no merged source record.
6. **Amounts are nullable canonical decimals, not floating point.** Derived totals and aggregate
   displays are computed in memory and never persisted as a new source of truth. `expired` is derived
   from `expires_at` and is never stored as a user-selected source status. The UX `expiring` filter is
   derived for non-expired allowances whose expiry falls within seven days; it is not a stored status.
   Reset cycles are evaluated on read; no background mutation.
7. **Manual usage never becomes verification.** Only an explicit verification action advances
   `last_verified_at` or sets `Verified`. Complete user-supplied current balances are displayed as
   Expected/manual, not provider-verified.
8. **Credential references are generalized, not forked.** The existing keyring/zeroize boundary is
   extended to product references. The preflight reference parser and proof remain valid. No raw secret
   or secret fragment is stored; `masked_identifier` is a user-supplied non-secret hint. Copy and export
   act only on explicit user action and never read or monitor the clipboard.
9. **Resource/account attachments extend the Phase 2 attachment model.** Existing project attachment
   rows, paths, references, and removal behavior are preserved. Resource/account attachments use the
   same envelope and a confined resource store; shared references are metadata links. Revisions and
   30-day trash are added for resource/account attachments only; project attachments keep their
   accepted Phase 2 semantics. This is recorded in D-091.
10. **Attachment revisions are bounded and encrypted.** Latest 30 revisions per resource/account
    attachment, content-hash deduplicated, with no autosave revisions and no plaintext temporary copy.
    Purge covers active, derivatives, revisions, trash, and pending export staging. External completed
    exports are reported, never recalled.
11. **Resource launch actions extend the existing typed launch table.** Project rows migrate unchanged.
    Resource actions use literal structured arguments only; the repository-path token is denied because
    there is no project repository context. No shell, interpolation, or secret-bearing arguments.
12. **Allocation uses the existing Phase 3 activity event.** The existing `resource_allocated` event is
    reused with non-secret metadata. No unallocation event type is added, because the Phase 3 table and
    its accepted schema are not rebuilt for a new event. Removal is recorded in resource history and
    never shown as consumption. Account-project relevance is represented by the resource-project
    allocation and the allocated resource's accounts; no separate account-project join is invented
    because the authoritative data model does not define one.
13. **Archive first, then 30-day trash, then explicit purge.** No background deletion. A resource with
    an active allocation cannot be purged. Credential deletion precedes metadata finalization and is
    retry-safe.
14. **Potential claim state is the ownership transition.** `potential` to `owned` with `claimed_at` is
    the claim. No separate claim-state workflow is invented. Evidence attachments arrive later.
15. **Canonical resource detail navigation uses the existing in-memory typed navigation with an
    optional selected resource ID.** No router, URL, hash, deep link, or browser storage is added.
16. **Phase 3 placeholder assertions are replaced, not weakened.** The Resources page and workbench
    Resources panel gain real behavior; tests are updated to assert the real list/empty states and the
    absence of fabricated values.

### 8.2 Risks and mitigations

1. **Attachment ownership migration is the highest-risk change.** V25 must preserve every Phase 2
   project attachment row, path, reference, and security behavior. Mitigation: migration copy tests,
   pre/post counts, and the full Phase 2 attachment regression gate before P4-M8 closes.
2. **Credential Manager and DPAPI are machine/user bound.** The real Windows proof uses synthetic
   values and cleanup. DPAPI/profile loss makes private attachments unrecoverable (D-080); no plaintext
   fallback is added. Hosted CI remains unable to verify the Windows keyring path.
3. **Secret detection is bounded and non-exhaustive.** It reduces risk but cannot prove an attachment
   has no secret. Redaction confirmation remains mandatory; screenshots and OCR are not inspected;
   purge cannot recall completed external exports or guarantee SSD/journal erasure.
4. **Readiness is combinatorial.** A wrong branch can claim availability. Mitigation: a complete truth
   table, pure derivation tests, and final list/detail/filter assertions in P4-M10.
5. **Reset schedules and time zones can produce boundary errors.** Store timestamps with offsets,
   evaluate deterministically on read, test boundaries, and never use a background timer.
6. **Trash retention without background polling.** A record past 30 days remains until explicit purge;
   this is safe and intentional. Tests must not assume automatic deletion.
7. **Purge integration spans P4-M7 through P4-M10.** Resource purge must include credentials,
   attachments, revisions, trash, pending exports, and launch actions. P4-M9/P4-M10 extend the inventory
   and P4-M11 verifies the complete path; a partially integrated purge is a closure blocker.
8. **Attachment revisions and trash are new managed classes.** They must join every managed-copy,
   export, and purge inventory. A future class must use the same envelope and purge inventory; this plan
   does not authorize a class that can be silently orphaned.
9. **Project activity references a resource that may later be archived or trashed.** Historical
   activity remains factual and is not deleted when the resource leaves active use; it must never be
   rewritten to imply consumption.
10. **Manual acceptance and hosted CI.** Windows 11 manual acceptance, real launch smoke checks,
    packaged-installer smoke checks, and hosted CI remain pending and are never inferred. Real
    Credential Manager and launch workflows require a Windows 11 build; automated fakes do not count as
    manual acceptance.

## 9. Definition of done

Phase 4 is complete at the automated level when:

- P4-M1 through P4-M11 are implemented, verified, committed, and pushed.
- Every Phase 4 acceptance statement in `docs/IMPLEMENTATION-PLAN.md` and every row in §6 is covered by
  a passing automated check or an explicitly recorded manual item.
- The Phase 2 Docs and attachment regression suites, and the Phase 3 project/activity/launch regression
  suites, still pass with no weakened assertion or recovery behavior.
- Synthetic-secret scans prove no raw secret in SQLite, WAL, history, errors, Markdown, attachments,
  revisions, trash, or pending export staging; real Windows Credential Manager round trips pass.
- Resource/account attachment revisions and trash are encrypted, project attachment behavior is
  unchanged, and the complete purge inventory is retry-safe.
- The production build excludes harness/proof surfaces and the production-boundary gates pass.
- `BUILD-STATUS.md` records the exact commands, exit codes, counts, hashes, remaining manual acceptance,
  and unverified hosted CI.

Product-owner acceptance is recorded separately. It is never inferred from code existing, from this
plan being executed, or from automated checks passing.

## 10. Acceptance closure evidence (2026-12-09)

P4-M11 closed Phase 4 at the automated level. Exact commands, exit codes, counts, hashes, and sizes are
recorded in `BUILD-STATUS.md`; every command below ran through
`powershell -NoProfile -File scripts/native.ps1 <command>`. This section maps the acceptance statements
and §6 rows to that evidence and records the residual manual items explicitly.

### 10.1 Phase 4 acceptance (`docs/IMPLEMENTATION-PLAN.md`)

| Acceptance statement | Automated evidence |
| --- | --- |
| No duplicate resource for different access methods | `resources_db`: `duplicate_names_are_detected_case_insensitively_without_creating_a_row`; `ResourcesPage.test.tsx`: "offers the existing resource instead of silently creating a duplicate"; `resource_launch_actions_db`: every access route is a launch action under the one resource, and `project_launch_actions_keep_their_phase_three_behavior` preserves project actions. |
| Unknown is distinct from zero | `resource_allowances_db`: `unknown_versus_zero_and_base_status_write_rules_are_enforced`; `services::amount` fixed-point tests; `ResourcesPage.test.tsx`: Unknown-versus-Available/Unavailable and blank-remaining-Unknown tests; Chromium populated resource list asserts the Unknown badge without a fabricated value. |
| Shared/account-specific allowances behave correctly | `resource_allowances_db`: `shared_and_override_allowances_round_trip_without_copying_or_adding_balances`; `services::allowances`: override-replaces-shared and capacity tests; `ResourcesPage.test.tsx`: shared shown once, overrides labeled, never added. |
| Secrets never enter SQLite or logs | `resource_credentials_db`: `synthetic_key_is_absent_from_sqlite_wal_history_errors_and_markdown`; `attachment_sensitive_data`; `docs_attachments`; `resource_attachments_db`: secret refusal and no-trace import; `resource_launch_actions_db`: secret-like labels/arguments/URLs/executables rejected with content-free errors. |
| Allocation does not imply consumption | `resource_allocations_db`: `allocation_and_removal_never_change_consumption_readiness_or_credentials`, `project_list_count_is_join_count_not_usage_and_opening_fabricates_nothing`; `resource_models_db`: associations never change readiness, allowances, usage, or activity. |

### 10.2 §6 acceptance-requirement coverage

| §6 requirement | Evidence |
| --- | --- |
| No duplicate resource for different access methods | `resources_db` duplicate-name test; frontend duplicate-offer test; `resource_launch_actions_db` one-route-per-action tests. |
| Three fixed categories | `resources_db`: `invalid_categories_ownership_and_schema_values_are_rejected`; `services::resources`: `fixed_categories_and_ownership_values_parse_exactly`; frontend fixed-category create test. |
| Resource listing and details | `resources_db` round-trip/list/filter tests; `ResourcesPage.test.tsx` 36 behavior tests; Chromium populated resource list test; WebView2 resource create/detail/list smoke. |
| Multiple accounts | `resource_accounts_db`: restart, status, validation, foreign-ID tests; frontend account create/quick-edit/status test; `resource_lifecycle_db` account archive/restore/purge. |
| Allowances and reset/expiry states | `resource_allowances_db`: scope/amount/derived-expiry/reset tests; `services::allowances` daily/weekly/monthly/fixed/rolling/custom and expiry-precedence units. |
| Shared/account-specific allowance and override behavior | `resource_allowances_db`: shared/override round trip; `services::allowances`: override replaces and is never added; `resource_usage_db`: override never aggregated with shared. |
| Unknown distinct from zero | `resource_lifecycle_db`: archive/trash do not zero unknown amounts; `resource_allowances_db`; `resources_db`; frontend Unknown and blank-amount tests. |
| Readiness/availability derivation | `services::readiness` complete truth table; `resource_launch_actions_db`: `readiness_truth_table_uses_enabled_resource_routes_and_capacity`; `resources_db`: `commands_support_search_filters_and_never_report_owned_as_available`; frontend list/detail/filter assertions. |
| Aggregation eligibility | `services::aggregation` every eligible/ineligible case; `resource_usage_db`: shared/override never aggregated; frontend aggregate provenance and excluded-member display. |
| Manual usage records and verification timestamps | `resource_usage_db`: manual round trip, manual never verified, explicit-verification-only, reset/expiry re-evaluation; `services::usage`; frontend manual/verification tests. |
| API-key metadata and Credential Manager integration | `resource_credentials_db` CRUD/reveal/copy/archive and summary serialization; `services::api_keys`; `credentials`: real Windows Credential Manager round trip with SQLite scan; frontend mask/reveal/hide/copy test. |
| Credential Manager references | `credentials`: `credential_reference_parser_is_strict_and_versioned` and `windows_credential_manager_round_trip_keeps_synthetic_secret_out_of_sqlite`; `resource_credentials_db` V21 migration. |
| Secrets never in SQLite/logs/Markdown | `resource_credentials_db` synthetic-key scan; `attachment_sensitive_data`; `docs_attachments`; `attachment_versions_db` content-free purge dumps; `resource_launch_actions_db` content-free unsafe-config errors. |
| Models and descriptive associations | `resource_models_db` 6 tests including no readiness/allowance/usage/activity mutation; `services::resource_models`; frontend optional-model/descriptive-label test. |
| Potential resources | `resources_db`: claim transitions the same record and history; `resource_models_db`: reward claim reuses one source balance; frontend claim test. |
| Resource-project allocation | `resource_allocations_db` 7 tests; `ProjectResourcesPanel.test.tsx`; frontend project list allocation-count assertions. |
| Allocation does not imply consumption | `resource_allocations_db`: allocation/removal never changes consumption, readiness, or credentials; `resource_models_db` association invariants. |
| Archive/trash/history | `resource_lifecycle_db`: archive/restore, retention, allowance trash, allocation guard, credential ordering, history minimization, and the P4-M11 integrated purge test; frontend archive/trash/focus tests. |
| Resource launch actions | `resource_launch_actions_db` 8 tests; `launch_validation` 5 tests; `services::launch_actions`; frontend preview/enable/disable/editor tests; real launch smoke checks remain manual/pending. |
| Attachment storage | `resource_attachments_db` 9 tests; `docs_attachments` 9-test Phase 2 regression; `services::resource_attachments` atomic publication and export-staging units. |
| Encrypted revisions and trash | `attachment_versions_db` 12 tests: V26, deduplicated bounded revisions, encrypted trash, quarantine blocking, retry safety, and purge inventory; frontend revision/trash controls. |
| Shared references | `resource_attachments_db`: shared references are metadata links and removing one keeps the payload; `attachment_versions_db`: sibling-row purge and external shared-reference refusal. |
| Export cleanup | `services::resource_attachments` staged export and failure tests; `attachment_versions_db`: failed export completion removes the partial copy and pending staging; frontend export warning/cleanup tests. |
| Suspected-secret purge | `attachment_sensitive_data` 8 tests; `attachment_versions_db` purge of active/derivative/revision/trash/pending-export classes; `resource_attachments_db` refusal/quarantine/purge. |
| Accessibility and keyboard operation | 376 frontend tests with keyboard/focus/name/reduced-motion assertions across resources; 9 Chromium tests including populated resource list axe and keyboard filtering; 3 real WebView2 tests including resource create/detail/list; theme contrast validation. |
| Windows 11 Credential Manager/workflow verification | Automated Windows Credential Manager round trip and DB/WAL scan pass; real Windows 11 workflow and packaged-installer acceptance remain manual/pending. |
| No fabricated analytics or states | `resources_db`, `resource_launch_actions_db`, `resource_allocations_db`, `resource_usage_db`, and frontend list/detail/empty/error states assert no fabricated availability, activity, usage, counts, or balances. |

### 10.3 Corrective changes and residual manual items

P4-M11 made corrective-only changes:

- The §7 Phase 3 regression command listed a nonexistent `project_lifecycle` integration target and
  exited 101. The command was corrected to use `projects_db`, which carries project lifecycle
  integration coverage, with no test removed or assertion weakened.
- A Chromium accessibility test for a populated resource list exposed a real WCAG 2.5.3
  "Label in Name" violation in the category filter buttons: `aria-label` replaced the visible label.
  The buttons now expose their visible label plus the count through accessible text, and the 36
  frontend resource tests keep their existing accessible-name expectations.
- One integrated purge test was added to `resource_lifecycle_db` to prove a single resource purge
  accounts for credentials, accounts, allowances, usage, models, launch actions, active attachment
  payloads, revisions, encrypted trash, pending export staging, and completed external exports.
- Chromium and optimized-WebView2 coverage was extended to render a populated resource list and create
  a real resource through the native IPC boundary.

Explicitly pending and never inferred: manual Windows 11 acceptance, real resource/application/
terminal/URL/folder launch smoke checks, packaged-installer smoke checks, hosted CI for the pushed tip,
and product-owner acceptance. Automated fakes are not manual acceptance.
