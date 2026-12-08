# Phase 5 — Overview Milestone Plan

Status: **Phase 5 planning gate is complete (2026-12-09).** No Phase 5 implementation slice has
started. P5-M1 — Overview read model, canonical snapshot, and attention eligibility — is the next
slice. This plan sequences Phase 5 work only; it does not claim that Overview is implemented, that any
Phase 5 automated check has run, that manual Windows 11 acceptance has been performed, that hosted CI
passes, or that the product owner has accepted Phase 5. Those claims are recorded only when their
evidence actually exists.

Date: 2026-12-09

Authoritative requirements:

- `docs/IMPLEMENTATION-PLAN.md` Phase 5 and the Definition of done
- `docs/PRD.md` §4–§8 and §11 (principles, navigation, Overview, project/resource facts, non-functional
  requirements)
- `docs/UX-SPEC.md` §1, §2, §8, and §9 (shell, Overview, interaction, density)
- `docs/DATA-MODEL.md` §1, §3–§8, §12–§14 (project, todo, milestone, activity, resource, allowance,
  launch action, allocation, and synchronization records)
- `docs/SECURITY.md` §2, §3, §5, §6, §7, and §9
- `docs/ARCHITECTURE.md` §1, §3, §4, §5, §9, and §11
- `docs/DECISIONS.md` D-002, D-034, D-063, D-064, D-087, D-090, D-091, and D-092
- `docs/PHASE-4-PLAN.md` §2–§3, §8.2, and §10 for the accepted Phase 4 boundaries, risks, and residual
  limitations
- `docs/PHASE-3-PLAN.md` §3 and §9 for the accepted typed-navigation, activity, and launch-action
  boundaries
- `AGENTS.md`

If these documents genuinely conflict during implementation, stop with `MERLIN_STATUS: NEEDS_INPUT`
or `BLOCKED`; do not guess around a consequential product, security, privacy, or data-integrity
decision.

## 1. Entry conditions

1. Phase 4 automated acceptance is complete under D-092. P4-M1 through P4-M11 are implemented,
   verified, committed, and pushed, and `docs/PHASE-4-PLAN.md` §10 records the closure evidence.
   **Met at the automated level.**
2. At planning time HEAD was `b0deb905acf02dc72518dedbcc21c4e228282fef` and `origin/main` resolved to
   the same commit. The working tree was clean before this plan was written. **Met at planning time.**
3. The accepted Phase 2 Docs/attachment foundations, Phase 3 project/todo/milestone/activity/launch
   foundations, and Phase 4 resource/account/allowance/readiness/allocation foundations exist in the
   repository and pass their accepted automated suites. **Met at the automated level.**
4. The existing project, resource, allowance, activity, launch-action, settings, and layout repositories
   are the canonical data sources. Overview must aggregate and link to them; it must not create a
   second project identity, resource identity, activity stream, readiness definition, or launch
   mechanism. **Met for reuse.**
5. The current Overview destination is an honest placeholder. It renders `Overview` and an explicit
   not-implemented description; it does not fabricate projects, resources, activity, or readiness.
   **Met as the starting point.**
6. No Phase 5 implementation slice has started. `BUILD-STATUS.md` names this planning gate as the next
   task. **Met.**
7. Manual Windows 11 acceptance for Phases 1–4, including real Credential Manager and attachment
   workflows; real application/terminal/URL/folder launch smoke checks; packaged-installer smoke
   checks; hosted CI for the pushed tip; and product-owner acceptance remain pending. They do not block
   Phase 5 planning or implementation, and they are never inferred from automated fakes. **Pending and
   explicitly recorded.**
8. The Windows verification environment is available only through
   `powershell -NoProfile -File scripts/native.ps1 <command>` as documented in `AGENTS.md`. **Available
   at planning time; each worker must re-run, never assume.**

## 2. Scope boundary

Phase 5 delivers the Overview destination only:

- A header that shows the current local date and bounded quick-add actions.
- A compact factual summary: active projects, resource count, and the exact number of attention items.
- Conditional attention items for the accepted facts: expiring resources, claim deadlines, overdue or
  due-today todos, due-soon or overdue milestones, sync errors, and unresolved conflicts.
- An active/passive project preview that links to the canonical project record.
- A resource category summary over the three fixed categories.
- A compact Ready to use selection of unallocated, owned resources whose accepted derived readiness is
  Available, with their underlying ownership, account, and allowance certainty.
- Recent source-labeled project activity.
- A coming-up chronology of explicitly dated facts.
- Read-only overview queries, minimal typed navigation additions, accessibility, and Windows build
  verification.

Phase 5 is a read/aggregation and presentation phase. It reuses the accepted Phase 2–4 records and
derivations. It does not add a second source of truth.

Out of scope for Phase 5:

- Usage Journal recording, pause, clear, export, retention, or journal UI (Phase 6).
- New analytics, productivity scores, streaks, gamification, inferred performance, charts, or giant
  dashboards. Counts, dates, readiness, and source labels are facts; rankings and predictions are not.
- The full calendar, scheduling engine, recurrence engine, or next-reset projection. Coming up shows
  explicitly stored dates only.
- Provider APIs, automatic balance retrieval, automatic API-key tests, usage import, scraping, OCR, or
  any remote fetch. No network call is introduced by Overview.
- Background polling, timers, filesystem scanning, Git log refresh, or watcher expansion. Overview
  loads on mount or explicit retry and otherwise stays event-driven.
- New project or resource identity, a second activity stream, a second readiness derivation, a second
  allocation model, or a second launch executor.
- A new navigation model: no router, URL, hash, deep link, browser history, browser storage, or
  persisted navigation state. The existing typed in-memory navigation may gain only the minimal
  selected-project and one-shot create intent described below.
- Cloud sync, accounts, collaboration, external storage, AI features, agent integration, the deferred
  UI SDK Agent Bridge, or external theme loading.
- Theme or density changes beyond the accepted Merlin Dark contract, semantic tokens, and default or
  compact density.
- New database tables or migrations. If a genuine failed gate requires a corrective migration, it is
  treated as corrective work in P5-M7 and recorded; it is never invented for convenience.
- Weakening or deleting any Phase 2, 3, or 4 assertion. Placeholder assertions that Phase 5 replaces
  are replaced with real Overview assertions of equal or stronger specificity.
- Manual acceptance and product-owner acceptance. Those are separate, explicit records.

## 3. Reused foundations and invariants

- **Database:** `AppDatabase`, WAL, foreign keys, busy timeout, and append-only Refinery migrations.
  The migration tip is V27. Phase 5 adds no migration in the planned slices. Overview queries are
  read-only and parameterized.
- **Project identity and lifecycle:** `projects`, `repository_connections`, `docs_roots`, project
  statuses, and `ProjectSummary` remain canonical. Overview previews link to the existing project
  record; they never copy or re-create it.
- **Project activity:** `project_activity_events` remains the only project activity stream. Overview
  reads and labels it; it does not write journal events or invent activity. Git and Merlin sources
  remain distinct.
- **Resource identity, categories, ownership, and readiness:** the three fixed categories
  (`ai_coding`, `llm_api`, `other_developer`), ownership states, account states, allowance states, and
  the accepted derived readiness truth table from D-091 remain authoritative. Overview consumes the
  result; it never stores a readiness value or defines a competing one.
- **Shared and account-specific allowances:** the shared allowance is represented once; an account
  override replaces it only for that account and is never added. Expected is labeled Expected. Unknown
  and Stale never appear as available capacity. Unknown is never displayed as zero.
- **Allocation:** `resource_project_allocations` remains the only allocation record. Ready to use
  excludes any allocated resource. Showing a resource as ready does not allocate it, consume it, or
  change any allowance.
- **Launch actions:** the existing typed `application`, `terminal`, `url`, and `folder` actions,
  validation, and execute commands remain the only launch path. Overview may expose a first enabled
  action preview and call the existing execute command on explicit user action. It introduces no
  shell executor, interpolation, secret argument, new action kind, or automatic launch.
- **Docs, attachments, and secrets:** Overview reads no document body, document preview, attachment
  payload, attachment derivative, credential reference, raw secret, or log content. Project activity
  summaries are already content-free; Overview does not expose their metadata. No document or
  attachment storage is changed, so the Phase 2 filesystem/recovery gate is not applicable to new
  Overview behavior; it is still re-run as a regression at closure.
- **UI:** semantic tokens only; no hardcoded theme colors, font families, radii, shadows, or border
  widths in components. Merlin Dark remains the only bundled theme. Default and compact density,
  visible focus, accessible names, keyboard operation, reduced-motion respect, and compact data-dense
  layout remain in force. No card grid and no decorative chart.
- **Navigation:** the existing typed in-memory `NavigationState` is extended only with an optional
  selected project ID and an optional one-shot create intent. It is not persisted. No router, URL,
  hash, deep link, browser history, or browser storage is added. Navigation back to a destination
  clears these optional fields.
- **Settings:** application settings remain in SQLite through the existing settings commands. No
  browser storage, no new setting key, and no theme picker are added.
- **Verification:** every native command runs through
  `powershell -NoProfile -File scripts/native.ps1 <command>`. A gate is not passed unless it actually
  runs and exits 0. Manual checks and hosted CI are recorded separately and never inferred.

## 4. Milestone sequence

| Order | Milestone | Outcome | Depends on |
| --- | --- | --- | --- |
| 1 | P5-M1 | Overview read model, canonical snapshot, summary counts, and attention eligibility | Phase 4 automated acceptance |
| 2 | P5-M2 | Overview page foundation: local date, factual summary, quick-add, loading/error/empty states | P5-M1 |
| 3 | P5-M3 | Conditional attention items, canonical project links, selected-project navigation, and empty-state density | P5-M2 |
| 4 | P5-M4 | Active/passive project preview and resource category summary | P5-M3 |
| 5 | P5-M5 | Ready to use selection, readiness certainty, and the existing launch quick action | P5-M4 |
| 6 | P5-M6 | Recent activity and coming-up chronology | P5-M5 |
| 7 | P5-M7 | Phase 5 acceptance, regression, accessibility, and Windows closure (corrective only) | P5-M1–P5-M6 |

P5-M1 through P5-M6 are implementation slices. P5-M7 is a verification and closure slice and may
produce corrective fixes only, with no new scope. Each milestone is assigned to exactly one
`merlin-worker` and ends with the slice closeout. A milestone that provably cannot fit one bounded
worker returns `MERLIN_STATUS: SPLIT_REQUIRED` with a proposed two-part split; the supervisor then runs
one plan-amendment worker to record that split here before dispatching the first sub-slice. A worker
never shrinks scope or weakens a gate to fit, and never splits itself silently.

The split between P5-M1 (read model) and P5-M2 (page foundation) is deliberate: it keeps the query and
attention-derivation work independent from the first visual Overview slice. Later milestones add one
Overview section per bounded slice. No milestone implements a second product area.

## 5. Milestone details

### P5-M1 — Overview read model, canonical snapshot, and attention eligibility

Build:

- Add a read-only `overview_snapshot` typed Tauri command and `services/overview.rs`. Register the
  command in `commands/mod.rs` and the `tauri::generate_handler!` list in `lib.rs`. The command accepts
  one validated local calendar date (`today`, canonical `YYYY-MM-DD`) and returns typed, camelCase DTOs.
  It performs no write and opens no watcher.
- Compose the canonical sources needed by this milestone: `ProjectService::list_projects`, `ResourceService`
  resource/allowance summaries, `TodosRepository`, `MilestonesRepository`, `SyncConflictRepository`, and
  the existing incomplete sync-operation read. Add only the narrow read methods that are genuinely
  missing, such as global open-todo reads with IDs, titles, due dates, and project IDs; global upcoming
  milestones; and all open conflicts. Every query is parameterized and bounded. Activity and allocation
  reads arrive with P5-M6 and P5-M5 respectively.
- Return a factual summary with exact counts: active projects, non-archived resources, and attention
  items. Return canonical IDs for every linked project/resource. The DTOs omit filesystem paths,
  repository URLs, document paths, attachment data, credential references, API-key metadata, launch
  arguments, and activity metadata.
- Implement the pure attention derivation in this milestone. The derivation takes the validated local
  date and the current instant as explicit inputs; production passes `OffsetDateTime::now_utc()` and
  tests pass fixed values. Eligible sources are:
  - an owned, non-archived resource with at least one allowance whose existing `expiring` flag is true
    (the accepted seven-day expiry window), grouped once per resource;
  - a potential, non-archived resource with a dated allowance whose `expires_at` is at or before the
    accepted current instant plus seven days, used as the claim deadline because the accepted model
    has no separate claim-deadline column; past deadlines remain visible until the resource is claimed
    or archived;
  - a todo whose status is not done and whose `due_at` is on or before `today` (overdue or due today),
    whether standalone or project-owned;
  - an upcoming milestone whose `target_date` is on or before `today + 7` days;
  - a non-archived project with a `recovery_required` sync operation, grouped once per project;
  - a non-archived project with open sync conflicts, grouped once per project with an exact conflict
    count.
- Exclude archived projects and resources, done/cancelled records, resolved conflicts, non-error
  incomplete sync operations, and every record whose required date is unknown. No missing date becomes
  a zero-day or "today" value.
- Return attention items in deterministic order: sync recovery and open conflicts first, then dated
  items oldest-first, then type and canonical ID/title. The summary attention count is the number of
  returned items after grouping.
- Add focused unit tests for attention eligibility, grouping, ordering, date boundaries, archived
  exclusion, and unknown-date exclusion. Add a new `overview_db` integration target for an empty
  database, a populated database, canonical-ID equality with the project/resource list commands,
  unknown-versus-zero preservation, and synthetic-secret/document canaries proving the snapshot does not
  query attachment payloads or credentials and does not serialize document content, activity metadata,
  filesystem paths, or launch configuration.
- Do not change the frontend placeholder in this milestone. Do not add a schema migration, dependency,
  setting, provider call, background timer, or write command.

Acceptance:

- An empty database returns zero for the factual counts, an empty attention list, and no fabricated
  project, resource, activity, or readiness record.
- Populated data returns canonical project/resource IDs and exact counts; the same resource keeps the
  readiness state reported by the accepted resource list.
- Unknown amounts, unknown dates, and Stale/Unknown allowances are never converted to zero or to an
  available/ready claim.
- The command is read-only, content-free with respect to secrets and document bodies, and serializes no
  filesystem path or launch configuration.
- Existing Phase 4 behavior and tests are unchanged. No migration is added.
- The focused Rust and integration tests pass; frontend/typecheck/lint remain green because the visible
  product still uses the placeholder.

Verification:

- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check`
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck`
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness`
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test overview_db`
- `git diff --check`

Dependencies: Phase 4 automated acceptance (D-092).

### P5-M2 — Overview page foundation, local date, factual summary, and quick-add

Build:

- Replace the `OverviewPage` placeholder with the real Overview foundation. Keep an explicit
  browser-unavailable state for a browser-only preview; the native Tauri app renders the real page.
  Do not describe Overview as "not implemented" in the shipped product.
- Add a typed frontend overview model and store whose read path invokes only `overview_snapshot` with
  the local calendar date. Quick-add uses its existing documented command separately. No browser
  storage, no generic IPC, no direct SQL, and no mocked production data.
- Header: show the current local date factually and provide bounded quick-add actions. Recompute the
  local date on window focus/visibility change; if the local date changed, reload the snapshot once
  through the same read command. Do not add a timer or polling loop.
- Factual summary row: active projects, non-archived resources, and the exact attention-item count from
  P5-M1. Counts are exact database facts. A zero is shown as zero; an unavailable count is an error,
  never zero.
- Quick-add actions:
  - `Add todo` opens a compact dialog/inline form and creates a standalone todo through the existing
    `todo_create` command with `projectId: null`. Title is required; due date is optional and uses the
    existing date validation. On success, the snapshot is reloaded so a due/overdue todo can appear in
    attention or coming up. The real WebView2 suite verifies restart persistence at closure.
  - `New project` and `New resource` navigate to their canonical destinations and request the existing
    create dialog with a one-shot `createIntent` on the existing typed `NavigationState`. The intent is
    cleared on navigation, dialog close, or restart. No second project/resource create form, no router,
    no URL, and no browser storage is introduced.
- Loading state is a short status message, not fabricated skeleton counts. Load failure shows a
  content-free error and an explicit Retry button. Retry is the only manual refresh; a focus/visibility
  date rollover reloads once and does not poll.
- Empty-state density: when the database has no projects or resources, keep the header, factual zeros,
  and one compact start block with the quick-add actions. Do not render empty attention, project,
  resource, ready, activity, or coming-up panels.
- Use existing common controls, semantic tokens, density roles, focus behavior, and accessible names.
  No card grid, chart, or decorative gradient.
- Replace the Phase 1 Overview placeholder assertions in `src/app/AppShell.test.tsx` and the Chromium
  product-shell test with real Overview-foundation assertions. Do not delete or weaken the navigation,
  focus, no-browser-storage, no-external-request, or no-fabricated-data assertions.
- Add `src/features/overview/OverviewPage.test.tsx` coverage for the date, focus/visibility date
  refresh with one reload, summary, quick-add todo, project/resource create intents,
  loading/error/retry, browser-unavailable, empty-state density, keyboard order, focus return, and
  accessible names.

Acceptance:

- The native Overview page renders the local date and factual summary and no longer says it is not
  implemented. It refreshes the date on a focus/visibility date rollover with one snapshot reload and
  no polling. Browser-only mode gives an honest unavailable state, not fabricated data.
- Quick-add creates a standalone todo through the existing command (with its restart persistence
  verified in the real WebView2 suite at closure); project/resource shortcuts open the existing create
  dialogs and create no duplicate form.
- Empty database and empty sections do not render placeholder panels or fabricated counts.
- All new controls are keyboard operable with visible focus and accessible names; no browser storage,
  external request, console error, or new theme/density behavior is introduced.
- The updated shell test still proves three enabled destinations, active-state announcement, focus
  preservation, and honest unavailable/empty handling.

Verification:

- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check`
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck`
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes`
- `git diff --check`

Dependencies: P5-M1.

### P5-M3 — Conditional attention items, canonical project links, and selected-project navigation

Build:

- Render the attention items returned by `overview_snapshot` as a compact, source-labeled list or
  compact rows. Do not recompute eligibility or readiness in the frontend.
- Each item shows only factual fields: kind label, record title, relevant date or exact grouped count,
  and canonical target. No severity score, inferred priority, document content, attachment content, or
  secret.
- Empty attention state: render no attention section, no heading, no placeholder card, and no blank
  reserved region. The factual summary still shows the exact zero count. Do not render an empty panel
  "for symmetry".
- Add `selectedProjectId` to the existing typed `NavigationState`. `ProjectsPage` accepts the requested
  project ID and selects it after its normal project load; if it is unavailable, the page falls back to
  its existing deterministic selection and reports honestly. Sidebar navigation and restart clear the
  selected ID. No router, URL, hash, or persistence is added.
- Canonical links:
  - resource attention items navigate to the Resources destination with the selected resource ID;
  - project-owned todo, milestone, sync, and conflict items navigate to the Projects destination with
    the selected project ID;
  - a standalone-todo item navigates to the Projects destination, where standalone todos live.
- Use a semantic list/row structure, visible focus, accessible names that include the target and date,
  and status text that does not rely on color alone. Respect reduced motion if any row transition is
  introduced; avoid nonessential motion.
- Add frontend behavior tests for every attention kind, grouped conflicts/sync errors, empty state with
  no section, unknown date exclusion, ordering, keyboard traversal, focus, accessible names, the exact
  navigation callbacks, and the `ProjectsPage` requested-project selection/fallback. Add a Chromium
  populated-Overview test with mocked IPC that passes axe WCAG 2.0/2.1 A/AA and asserts no empty
  attention panel.

Acceptance:

- Every accepted attention source is represented when its stored fact is eligible, and absent when it
  is not. No item is fabricated from a missing or unknown value.
- When there is nothing to report, the attention section consumes no space and no empty placeholder is
  rendered.
- Every attention action navigates to the canonical project/resource record through the existing typed
  navigation. No dead link, no second detail surface, and no arbitrary destination rearrangement.
- The section is keyboard operable with visible focus, accessible names, and announced status changes.

Verification:

- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check`
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck`
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes`
- `git diff --check`

Dependencies: P5-M2.

### P5-M4 — Active/passive project preview and resource category summary

Build:

- Extend `overview_snapshot` with an active/passive project preview. Include each project's canonical
  ID, name, status, next milestone (title and optional target date), exact open-todo count (status
  `todo` or `in_progress`), exact allocated-resource count, and a non-secret repository state
  (available, unavailable, or not connected). Do not serialize repository paths, remote URLs, Docs-root
  paths, or project descriptions that are not needed.
- Show active projects first and passive projects second. Each group shows at most five rows and the
  exact group total; if more exist, a "View all projects" action navigates to the Projects
  destination. Archived and planned projects are not part of the active/passive preview. A project
  with no next milestone shows an honest "No upcoming milestone" rather than an invented milestone.
- Use the selected-project navigation introduced in P5-M3 for project rows. The project preview must
  select the canonical project workbench and must not add a second navigation path or a second project
  detail surface.
- Extend `overview_snapshot` with exactly three fixed resource category counts (`AI Coding`, `LLM & API
  Access`, `Other Developer Resources`) over non-archived resources, with an exact owned/potential split.
  No custom category, taxonomy editor, or free-text category appears. Omit the category section when
  there are no resources; never render fabricated zero categories.
- Render compact project and resource summary sections with canonical links. The project rows and the
  resource "View all" action use the existing typed navigation. Empty sections are omitted under the
  same density rule as P5-M2/P5-M3.
- Add Rust integration coverage for canonical IDs/counts, archived/planned exclusion, cap-plus-total
  behavior, and no fabricated fields. Add frontend tests for active/passive ordering, exact totals,
  cap behavior, empty sections, keyboard/focus/names, and navigation callbacks. Update the populated
  Chromium test to cover both summaries and axe.

Acceptance:

- The project preview contains only canonical project records with factual status, milestone, open-todo,
  allocation, and repository-state fields. It never fabricates a project or a next milestone.
- Opening a project preview selects the canonical project workbench; the selected ID is session-only and
  resets on navigation/restart.
- The resource summary shows exactly the three fixed categories and exact counts; no custom category or
  invented total appears.
- Empty project/resource sections consume no space, and the populated sections remain keyboard
  operable with accessible names and visible focus.

Verification:

- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check`
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck`
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust`
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test overview_db`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes`
- `git diff --check`

Dependencies: P5-M3.

### P5-M5 — Ready to use resources, readiness certainty, and launch quick action

Build:

- Extend `overview_snapshot` with a Ready to use selection. A candidate must be owned, non-archived, have
  the accepted derived readiness `Available`, and have no resource-project allocation row, including one
  attached to an archived project. Unknown, Unavailable, Potential, Archived, and allocated resources
  are excluded. No allocation, usage, credential, or readiness record is changed. Add only the narrow
  read methods needed for this slice: the set of allocated resource IDs and an enabled-launch-action
  preview per resource that returns only ID and label.
- Return at most five candidates and the exact total eligible count. Order candidates deterministically
  by case-insensitive resource name, then ID. No relevance score, recommendation engine, usage
  prediction, or fabricated priority is introduced.
- Return a readiness basis for each candidate from the same accepted inputs used by the readiness
  derivation: no allowance requirement, shared Verified/Expected allowance, or an Active account with
  Verified/Expected allowance. Prefer a Verified basis over Expected, then shared over account, and
  name the actual supporting allowance/account label. Unknown/Stale data must not be reported as the
  supporting basis. Do not derive a second readiness state in the frontend.
- Return only the first enabled launch action preview needed for the quick action: action ID and label,
  ordered deterministically by case-insensitive action name, then ID. Do not serialize executable paths,
  arguments, working directories, URLs, folder paths, or any secret. If no enabled action is available
  at read time, omit the quick action rather than inventing one.
- Render compact rows showing resource name, ownership (Owned), the supporting route, the account label
  and Active status when the basis is account-specific, and the allowance status (Verified/Expected) or
  no-allowance-tracked. Label Expected as Expected; label verified as Verified; label a route with no
  allowance requirement as no allowance tracked, never "unlimited" or a fabricated balance. Do not show
  missing amounts as zero. Link each row to the canonical resource detail and provide the existing
  "View all resources" link.
- The launch quick action calls the existing `resource_launch_action_execute` command only on explicit
  user action. It performs the accepted typed launch validation and displays a content-free
  success/failure message. It does not create activity, consumption, or an allocation, and it does not
  run automatically.
- Add unit tests for every ownership/readiness/allocation/certainty combination, basis selection,
  deterministic ordering, cap plus total, and no-mutation guarantees. Add frontend tests for Expected
  labeling, Unknown exclusion, empty state, quick-action visibility, failure handling, keyboard/focus,
  accessible names, and canonical links. Add a Chromium populated-Overview test with axe and a mocked
  launch execute; real launch smoke checks remain manual and pending.

Acceptance:

- Only owned, unallocated, non-archived resources with accepted readiness Available appear. No Unknown,
  Stale, Expired, Potential, Archived, or allocated resource is presented as ready capacity.
- The displayed ownership, account, and allowance certainty matches the supporting accepted evidence;
  Expected is visibly Expected and no unknown amount is displayed as zero.
- The section shows at most five rows with exact totals, and the canonical resource link and full
  Resources link work through existing typed navigation.
- The quick action uses the existing validated launcher, is user-initiated, and causes no allocation,
  consumption, or fabricated activity.
- The section is keyboard operable with accessible names, visible focus, and announced status/error.

Verification:

- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check`
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck`
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust`
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test overview_db`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes`
- `git diff --check`

Dependencies: P5-M4.

### P5-M6 — Recent activity and coming-up chronology

Build:

- Extend `overview_snapshot` with recent project activity from the existing `project_activity_events`
  stream: at most ten events across non-archived projects, ordered by `occurred_at` descending with the
  existing deterministic tie-breakers. Use a minimized activity read that selects only the event ID,
  canonical project ID, source, event type, content-free summary, and occurred-at timestamp; do not
  select `metadata_json`, `external_id`, document contents, paths, attachment data, or credentials.
  Return the canonical project name for the link. No journal event is created or read.
- The recent activity section is explicitly "Recent activity" and shows the source/type and a factual
  timestamp. Each item links to the canonical project. Empty activity omits the section; it does not
  render a fabricated event or a zero-event panel.
- Extend `overview_snapshot` with coming-up items built only from explicitly stored dates in non-archived
  projects/resources: upcoming milestone target dates, open todo due dates, owned-resource allowance
  `expires_at`, and potential-resource claim deadlines (the same allowance expiry used by attention).
  Include date-only items from `today + 8` through `today + 30` days and timestamp items from the
  accepted current instant plus 8 days through plus 30 days, so they do not duplicate the attention
  window. Do not compute a next-reset date, recurrence, forecast, or inferred deadline. Items with no
  stored date are excluded; no missing date becomes zero or "today".
- Sort coming-up items ascending by date, then kind, then canonical ID/title. Show the explicit
  30-day horizon in the section label, use real dates, and link each item to its canonical project or
  resource. If the section is empty, omit it.
- Add Rust unit/integration tests for ordering, the ten-event limit, archived-project exclusion,
  source labeling, metadata exclusion, the 8–30 day window, boundary dates at 7/8/30/31 days, archived
  project/resource exclusion from coming up, unknown date exclusion, and no reset projection. Add
  frontend tests for both sections, empty-state omission, canonical links, keyboard/focus, accessible
  names, and no fabricated relative-day text. Extend the Chromium populated-Overview test; add real
  WebView2 coverage for both sections and canonical links in P5-M7.

Acceptance:

- Recent activity is factual, source-labeled, bounded, and excludes archived projects and all metadata,
  document, attachment, and secret payloads. No journal or usage event is introduced.
- Coming up contains only explicitly dated facts for non-archived projects/resources in the stated
  window, in ascending order; no reset, recurrence, forecast, or unknown-date value is fabricated.
- Both sections link to canonical project/resource records through the existing typed navigation and
  are keyboard operable with accessible names and visible focus.
- Empty sections consume no space and are not replaced by placeholder panels or fabricated rows.

Verification:

- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check`
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck`
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust`
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test overview_db`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e`
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes`
- `git diff --check`

Dependencies: P5-M5.

### P5-M7 — Phase 5 acceptance, regression, accessibility, and Windows closure

Build:

- Corrective fixes only. No new feature scope, unplanned section, or unrelated dependency. A corrective
  change required by a genuine failed gate is allowed only within the accepted Phase 5 contract and is
  recorded.
- Run the complete Phase 5 verification matrix in §7, the Phase 2 Docs and attachment regressions, the
  Phase 3 project/activity/launch regressions, the Phase 4 focused suites, accessibility checks, the
  theme checks, the optimized harness, the real WebView2 suite, the production build, build isolation,
  and the production boundary.
- Verify the final Overview against every acceptance statement and every §6 row. Replace any remaining
  placeholder assertion with an equally specific real assertion; do not delete or weaken navigation,
  focus, accessible-name, no-browser-storage, no-external-request, no-secret, or no-fabricated-data
  coverage.
- Verify the read-only security boundary with synthetic canaries: no credential reference, API-key
  metadata, document body, attachment payload, activity metadata, filesystem path, or launch
  configuration appears in the Overview snapshot, UI, console, or test logs.
- Verify that no background timer/polling, network request, new migration, new setting key, browser
  storage, or second launch/readiness implementation was introduced.
- Update `BUILD-STATUS.md`, this plan's status line, and `docs/DECISIONS.md` only if a material decision
  changed. Update `README.md` only if a command changed.
- Record manual Windows 11 acceptance, real launch smoke checks, packaged-installer smoke checks,
  hosted CI, and product-owner acceptance as pending unless actually verified. Automated fakes are not
  manual acceptance.

Acceptance:

- Every Phase 5 acceptance statement in `docs/IMPLEMENTATION-PLAN.md` is covered by a passing automated
  check or an explicitly recorded manual item.
- Every row in §6 maps to evidence from this plan.
- No Phase 2 Docs/attachment, Phase 3 project/activity/launch, or Phase 4 resource regression is
  accepted silently.
- No fabricated analytics, fabricated project/resource/activity/readiness data, unknown-as-zero value,
  secret, document content, attachment payload, or dead navigation link is introduced.
- The production package excludes harness/proof surfaces and the production-boundary gates pass.
- Product-owner acceptance is not claimed.

Verification: the complete matrix in §7. Manual items remain explicitly pending.

Dependencies: P5-M1–P5-M6.

## 6. Acceptance requirement coverage

### 6.1 Phase 5 acceptance statements (`docs/IMPLEMENTATION-PLAN.md`)

| Acceptance statement | Treatment | Milestones |
| --- | --- | --- |
| No fabricated analytics. | Overview reads only stored project/resource/allowance/todo/milestone/activity/conflict facts. Counts are exact; readiness is the accepted derivation; no scores, streaks, charts, forecasts, recommendations, or invented dates are added. Tests assert empty/unknown cases and exact counts. | P5-M1, P5-M2, P5-M3, P5-M4, P5-M5, P5-M6; verified in P5-M7 |
| Empty attention state does not waste space. | When the attention list is empty, the section, its heading, and any placeholder region are omitted. The factual summary still shows an exact zero. Tests assert the absence of the section and of fabricated empty rows. | P5-M3; verified in P5-M7 |
| Resource and project actions navigate to canonical records. | Attention items, project preview rows, Ready to use rows, resource summary links, recent activity, and coming-up items use the existing typed navigation and canonical project/resource IDs. No second detail surface or dead link is introduced. | P5-M3, P5-M4, P5-M5, P5-M6; verified in P5-M7 |

### 6.2 Phase 5 build and Overview requirements

| Requirement | Treatment | Milestones |
| --- | --- | --- |
| Factual summary | Exact active-project, non-archived-resource, and attention-item counts from canonical records. No analytics. | P5-M1, P5-M2 |
| Current local date and quick-add actions | Local date plus standalone-todo add and typed shortcuts to the existing project/resource create dialogs. No duplicate create form. | P5-M2 |
| Conditional attention items | Expiring resources, claim deadlines, overdue/due-today todos, due-soon/overdue milestones, sync errors, and unresolved conflicts, derived from stored facts only. | P5-M1, P5-M3 |
| Active/passive project preview | Canonical project records, active then passive, factual fields, cap plus exact totals, selected-project navigation. | P5-M4 |
| Resource summary | Exactly the three fixed categories with exact counts over non-archived resources; no custom category. | P5-M4 |
| Ready to use resources | Up to five owned, unallocated, non-archived resources with accepted readiness Available, readiness certainty, and the existing launch quick action. Expected is labeled Expected; Unknown/Stale/Expired/Potential/Archived/allocated are excluded. | P5-M5 |
| Recent activity | At most ten source-labeled, content-free project activity events; no journal and no metadata. | P5-M6 |
| Coming up chronology | Explicitly dated milestones, todos, allowance expiries, and claim deadlines in the 8–30 day window; no reset/forecast. | P5-M6 |
| Unknown distinct from zero | Nullable/unknown values remain unknown; no zero substitution; readiness Unknown excluded from Ready; unknown dates excluded from attention/coming up. | P5-M1, P5-M3, P5-M5, P5-M6; verified in P5-M7 |
| Ownership, account, and allowance certainty | Ready rows show the actual supporting basis from the accepted readiness inputs; Expected is labeled; no second readiness derivation. | P5-M5 |
| Canonical navigation | Existing typed in-memory navigation with optional selected resource/project IDs and one-shot create intent; no router/URL/hash/deep link/browser storage. | P5-M2, P5-M3, P5-M4, P5-M5, P5-M6 |
| Accessibility and keyboard operation | Keyboard order, visible focus, accessible names, non-color-only status, reduced motion, and axe Chromium/WebView2 checks across all sections. | P5-M2–P5-M7 |
| Security and content exclusion | Snapshot DTOs omit secrets, credential references, API-key metadata, document bodies, attachment payloads, activity metadata, filesystem paths, and launch configuration. Synthetic canaries. | P5-M1, P5-M5, P5-M6, P5-M7 |
| Windows 11 build and navigation | Real WebView2 Overview render, section navigation, and canonical-record links; production build and boundary gates. | P5-M6, P5-M7 |
| Filesystem/recovery | Not applicable to new Overview behavior. No document/attachment storage changes. Re-run Phase 2 Docs and attachment regressions at closure. | P5-M7 |

## 7. Verification matrix

Every native command uses the repository entry point:
`powershell -NoProfile -File scripts/native.ps1 <command>`. A gate is not passed unless it actually runs
and exits 0. Hosted CI is unverified because GitHub CLI is unavailable locally.

Baseline at the planning gate (from `BUILD-STATUS.md`, not a Phase 5 result): 376 frontend tests in 49
files, 367 Rust tests (102 unit, 265 integration), 370 harness tests, 9 Chromium tests, and 3 real
WebView2 tests. Phase 5 must record its own counts and hashes; the baseline is not evidence that Phase 5
passed.

| Gate | Command | Required evidence |
| --- | --- | --- |
| Format | `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` | Prettier and `cargo fmt --check` exit 0. |
| Types | `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` | All TypeScript projects exit 0. |
| Lint | `powershell -NoProfile -File scripts/native.ps1 pnpm lint` | Frontend ESLint and both Rust Clippy runs with `-D warnings` exit 0. |
| Frontend behavior | `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` | Overview summary, quick-add, attention, project/resource summaries, Ready to use, activity, and coming up pass with keyboard/focus/name/empty/error coverage. |
| Rust domain/integration | `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` | Overview derivation, canonical queries, unknown-versus-zero, security canaries, and all existing suites pass. |
| Harness Rust | `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` | Harness-feature builds and tests pass. |
| Overview focused | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test overview_db` | Empty/populated snapshot, canonical IDs, attention eligibility/ordering, readiness basis, chronology, and canary tests pass. |
| Themes | `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` | Contrast and semantic-token checks pass for every bundled theme. |
| Chromium accessibility | `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e` | Product shell and populated/empty Overview pass axe WCAG 2.0/2.1 A/AA, keyboard, focus, navigation, and empty-state checks with no console error or external request. |
| Optimized harness | `powershell -NoProfile -File scripts/native.ps1 pnpm build:test-harness` | Harness builds; record the optimized harness SHA-256. |
| Real WebView2 | `powershell -NoProfile -File scripts/native.ps1 pnpm test:webview2` | Overview renders, navigates to canonical project/resource records, and persists through the native IPC boundary; record the test count. |
| Phase 2 Docs regression | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test docs_edit --test docs_conflicts --test docs_backup --test docs_trash --test docs_reconciliation --test docs_manifest --test docs_propagation` | 74 existing Phase 2 Docs tests still pass; no recovery behavior weakened. |
| Phase 2 attachment regression | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test docs_attachments --test attachment_envelope --test attachment_sensitive_data --test dpapi_aes_gcm --test credentials` | 25 existing Phase 2 attachment/credential tests still pass; no encryption, redaction, or Credential Manager behavior weakened. |
| Phase 3 project/activity/launch regression | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test projects_db --test layout_db --test settings_db --test todos_db --test milestones_db --test activity_db --test launch_actions_db --test launch_validation` | 64 existing Phase 3 tests still pass. `projects_db` carries project lifecycle coverage; there is no standalone `project_lifecycle` integration target. |
| Phase 4 focused suites | `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test resources_db --test resource_accounts_db --test resource_allowances_db --test resource_usage_db --test resource_credentials_db --test resource_models_db --test resource_allocations_db --test resource_lifecycle_db --test resource_attachments_db --test attachment_versions_db --test resource_launch_actions_db` | 85 existing Phase 4 focused tests still pass; readiness, allocation, security, and purge behavior unchanged. |
| Build isolation | `powershell -NoProfile -File scripts/native.ps1 pnpm verify:build-isolation` | Production build excludes harness/proof surfaces; run after the production build so executable checks are included. |
| Windows production build | `powershell -NoProfile -File scripts/native.ps1 pnpm tauri build --features custom-protocol,production --no-binary-patching` | Executable and NSIS installer build; record SHA-256 and size. |
| Production boundary | `powershell -NoProfile -File scripts/native.ps1 pnpm verify:production-boundary` | All gates pass for the built executable and installer; record hashes. |
| Whitespace | `git diff --check` | Exit 0; no whitespace errors. |
| Manual Windows 11 acceptance | Not a command | Real Overview render/navigation, quick-add, Ready to use launch smoke action, empty/populated states, and packaged-installer smoke checks are performed by the product owner or recorded pending. Never inferred. |
| Hosted CI | Not available locally | Unverified because GitHub CLI is unavailable. Do not infer success from local workflow-equivalent commands. |

## 8. Decisions and risks

### 8.1 Ordinary technical decisions resolved by this plan

1. **One read-only Overview snapshot.** A single typed `overview_snapshot` command composes the
   canonical repositories. There is no generic query command, no SQL from the frontend, no arbitrary
   filter object, and no write. This keeps the Overview boundary small and testable.
2. **No schema migration and no new identity.** Phase 5 consumes V1–V27 records. It does not add a
   migration, a second project/resource table, a second activity stream, or a stored readiness column.
   A corrective migration is allowed only if a genuine failed gate requires it in P5-M7.
3. **Attention is a pure derivation over stored facts.** The plan defines the exact eligible sources,
   exclusions, grouping, and ordering above. It does not score severity, predict urgency, or infer a
   missing date.
4. **Claim deadlines use the existing potential-resource allowance expiry.** The accepted data model
   has no separate claim-deadline column. A potential resource's dated allowance expiry is the only
   stored claim deadline fact; it is evaluated as a timestamp with the accepted current instant.
   Overview labels that date factually and never invents a deadline when no dated allowance exists. A
   future dedicated claim-deadline field would require separate authorization; it is not added here.
5. **Ready to use is a selection, not a recommendation.** The candidate set is owned, non-archived,
   unallocated, and derived Available. It is ordered by name and capped at five; no relevance score,
   usage forecast, or ranking is computed. The exact eligible total is shown so the cap is not
   misleading.
6. **Readiness certainty comes from the accepted derivation.** The Overview basis is a presentation of
   the same inputs that produced `Available`. It does not create a second readiness state. Verified is
   preferred over Expected, and the supporting shared/account allowance is named. Unknown/Stale data is
   never reported as the basis for Available.
7. **Expected is labeled Expected.** A manual or reset-derived capacity is not presented as
   provider-verified. A resource with no allowance requirement is labeled "no allowance tracked", not
   "unlimited" or zero.
8. **Project preview is bounded and canonical.** Active projects are shown before passive projects,
   at most five per group, with exact group totals. Opening a project uses the existing typed
   navigation with a selected project ID. Planned and archived projects are outside the preview.
9. **Empty sections are omitted.** The attention section is absent when empty; project, resource,
   ready, activity, and coming-up sections are likewise omitted when they have no content. A compact
   start block covers the all-empty database. This is the density rule that satisfies "do not force
   users to scroll through empty sections".
10. **Header date and quick-add are bounded.** The date is the local calendar date. Quick-add creates a
    standalone todo through the existing todo command; project/resource shortcuts open the existing
    create dialogs through a one-shot typed intent. No duplicate project/resource form and no router is
    added.
11. **Recent activity is read-only and minimized.** Overview reads at most ten content-free project
    activity events and drops metadata. It does not read or write the Phase 6 Usage Journal.
12. **Coming up shows explicit dates only.** The window is `today + 8` through `today + 30` days for
    date-only items and the accepted current instant plus 8 through plus 30 days for timestamp expiry
    items, so it complements rather than duplicates attention. Milestone target dates, todo due dates,
    allowance expiry dates, and claim deadlines are included. Next-reset dates, recurrence, and
    forecasts are not computed.
13. **Date-only and timestamp facts use their accepted clocks.** Date-only todo/milestone values compare
    against the supplied local calendar date. Allowance expiry and other timestamp facts use the
    existing UTC-instant evaluation. The pure derivation takes the local date and current instant as
    explicit inputs; production passes `now_utc()` and tests pass fixed values. The same clock is used
    for attention, Ready eligibility, ordering, and coming up; stored values are not timezone-shifted or
    re-derived.
14. **Loading is event-driven.** Overview loads on mount, on explicit Retry, and once when a
    focus/visibility event reveals a new local date. There is no background polling, timer, watcher
    expansion, Git log refresh, document scan, or network request.
15. **Placeholder assertions are replaced, not weakened.** The Phase 1 Overview placeholder assertions
    in `AppShell.test.tsx` and Chromium are replaced by equally specific real Overview assertions. All
    navigation, focus, no-browser-storage, no-external-request, and no-fabricated-data assertions stay
    in force.

### 8.2 Risks and mitigations

1. **Fabricated analytics is the central product risk.** A summary can quietly become a score, a
   "relevance" ranking, or a forecast. Mitigation: the plan permits only exact counts, stored dates,
   accepted readiness, and source-labeled facts; no charts, scores, streaks, recommendations, or
   reset forecasts. Tests assert empty/unknown cases and the absence of fabricated values.
2. **Unknown-versus-zero regressions.** Nullable amounts, missing dates, and Unknown/Stale readiness are
   easy to coerce to zero or "today" in UI helpers. Mitigation: DTOs keep missing values nullable,
   Ready excludes Unknown, attention/coming-up exclude missing dates, and tests scan for zero
   substitution and fabricated relative-day text.
3. **A second readiness derivation could drift from Phase 4.** Overview needs a readiness basis that
   Phase 4 did not serialize. Mitigation: the basis is produced from the same accepted inputs and
   derivation path, with equivalence tests against the existing truth table. The frontend never
   recomputes readiness.
4. **Selected-project navigation can silently fail.** ProjectsPage currently selects its own first
   project. Mitigation: add the requested project ID to the existing typed navigation, select it after
   the normal load, clear it on destination changes/restart, and test missing/archived fallbacks. No
   router or URL state is used.
5. **Empty states can waste the first viewport.** Mitigation: omit empty sections, keep the factual
   summary, and show one compact start block only when the database has nothing. Chromium/WebView2
   checks assert no empty attention panel and no fabricated placeholder rows.
6. **The Overview snapshot can over-fetch sensitive data.** Reusing full project/resource models could
   serialize paths, launch configuration, activity metadata, or credential-adjacent fields. Mitigation:
   typed minimal DTOs, no credential/API-key/document/attachment reads, no metadata, and synthetic
   canaries in Rust and UI tests.
7. **Claim-deadline semantics are incomplete in the accepted data model.** There is no dedicated
   claim-deadline column. Mitigation: use only a potential resource's dated allowance expiry, label it
   as that date, and do not invent a deadline. A dedicated field is a separate product decision.
8. **Attention volume can make the page long.** The plan does not cap attention or coming-up items.
   Mitigation: compact one-line rows, deterministic ordering, and omission of empty sections. If volume
   becomes a real usability problem, a later authorized slice may add grouping; the current plan does
   not hide facts with a fabricated cap.
9. **Time-zone and date-boundary errors.** Date-only items and timestamp items use different accepted
   clocks. Mitigation: inject a fixed local date in tests, cover 7/8/30/31-day boundaries for both
   clocks, cover month/year and leap-date boundaries, and never timezone-shift stored values.
10. **Quick-add could create a second creation surface.** Mitigation: standalone todos use the existing
    command; project/resource shortcuts open their existing dialogs through a one-shot intent. No
    duplicate form or validation path is added. P5-M2 is the largest page-foundation slice; if the
    summary plus quick-add intents cannot close in one bounded worker, it returns `SPLIT_REQUIRED` with
    a page-foundation/quick-add split and never drops the quick-add action.
11. **Manual acceptance and hosted CI remain pending.** Windows 11 manual acceptance, real launch smoke
    checks, packaged-installer smoke checks, and hosted CI are not automated by this plan. Mitigation:
    record them explicitly as pending in every closure report; never infer them from Chromium,
    WebView2, or workflow-equivalent local commands.

## 9. Definition of done

Phase 5 is complete at the automated level when:

- P5-M1 through P5-M7 are implemented, verified, committed, and pushed.
- Every Phase 5 acceptance statement in `docs/IMPLEMENTATION-PLAN.md` and every row in §6 is covered by
  a passing automated check or an explicitly recorded manual item.
- The complete §7 matrix passes, including the Phase 2 Docs and attachment regressions, the Phase 3
  project/activity/launch regressions, the Phase 4 focused suites, Chromium/WebView2 accessibility, the
  theme checks, the optimized harness, the production build, build isolation, and the production
  boundary.
- Overview renders only factual summary counts, stored dated facts, accepted readiness, canonical
  records, and source-labeled activity. No fabricated analytics, project/resource/activity/readiness
  record, unknown-as-zero value, secret, document body, or attachment payload is introduced.
- Empty attention state consumes no space; every project/resource action navigates to its canonical
  record through the existing typed navigation.
- The read-only Overview command adds no migration, background polling, network call, browser storage,
  new setting key, or second readiness/launch implementation.
- `BUILD-STATUS.md` records the exact commands, exit codes, test counts, hashes, remaining manual
  acceptance, and unverified hosted CI.

Product-owner acceptance is recorded separately. It is never inferred from code existing, from this plan
being executed, or from automated checks passing. Manual Windows 11 acceptance, real launch smoke
checks, packaged-installer smoke checks, hosted CI for the pushed tip, and product-owner acceptance
remain pending until their own evidence exists.
