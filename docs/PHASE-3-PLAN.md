# Phase 3 — Projects Milestone Plan

Status: **Phase 3 automated acceptance is complete (2026-12-01, D-090).** P3-M1 through P3-M8 are
implemented, verified, committed, and pushed to `origin/main`. All §7 automated gates pass and the
Phase 2 Docs regression matrix still passes. Manual Windows 11 acceptance, hosted CI, real launch
smoke checks, and packaged-application manual smoke checks remain pending and are never inferred. This
plan sequences Phase 3 work and may not weaken the authoritative product contract.

Date: 2026-11-30

Authoritative requirements:

- `docs/PRD.md` §7
- `docs/UX-SPEC.md` §3–§4
- `docs/DATA-MODEL.md` §1–§5 and §12
- `docs/SECURITY.md` §4
- `docs/ARCHITECTURE.md` §7 and §9
- `docs/IMPLEMENTATION-PLAN.md` Phase 3

## 1. Entry conditions

1. Phase 2 automated acceptance is complete under D-085. **Met.**
2. The Phase 2 project, repository-connection, Docs-root, manifest, editor, reconciliation, backup,
   conflict, trash, and attachment foundations are reused. **Met.**
3. The existing project identity is extended, not duplicated. Phase 2 already stores `projects`,
   `repository_connections`, and `docs_roots` in V3. **Met.**
4. The existing persisted four-panel layout contract (`PanelLayout`, `preflight_get_layout`,
   `preflight_save_layout`, key `preflight.panel_layout.v1`) is reused for the workbench. **Met.**
5. Manual Windows 11 acceptance for earlier phases and hosted CI remain pending. They do not block
   implementation and are never inferred.

## 2. Scope boundary

Phase 3 delivers the Projects product area: project list and lifecycle, the fixed four-panel
workbench, todos and scratchpads, linked project Docs, milestones, factual Git and Merlin activity,
typed launch actions, and the ChatGPT Project URL action.

Phase 3 extends the Phase 2 project record. It does not create a second project identity, a second
Docs implementation, a second editor, or a second resizable-panel implementation.

Out of scope for Phase 3:

- Resources, accounts, allowances, usage records, API-key metadata, Credential Manager integration,
  and resource allocation. The workbench Resources panel is present with an honest empty/unavailable
  state; Phase 4 fills it.
- Overview aggregation and attention items.
- A general project-management suite: no priority, dependencies, nested subtasks, Gantt charts,
  custom workflows, arbitrary dashboard layouts, or arbitrary panel rearrangement.
- GitHub API integration, remote repository browsing, background repository polling, or Git history
  rewriting.
- A generic unrestricted shell executor, terminal command strings, or secrets in launch arguments.
- Cloud sync, multi-user collaboration, AI features, or agent integration.
- Deletion of projects. Archived projects are preserved and restorable.

## 3. Reused foundations and invariants

- `AppDatabase`, WAL, foreign keys, busy timeout, and append-only Refinery migrations.
- `projects`, `repository_connections`, and `docs_roots` from V3; Phase 2 Docs commands, manifest,
  editor, watcher, reconciliation, backup, conflicts, trash, and attachments.
- Existing canonical-path, confinement, hash, atomic-write, and same-directory staging helpers.
- Existing `git_context` fixed-argument bounded lookup. Phase 3 adds a fixed-argument bounded commit
  log; no shell string, no network, no user-controlled Git arguments, no continuous polling.
- Existing `launch` validation primitives: HTTPS URL parsing, direct-process `Command`, canonical
  executable/working-directory checks, no shell, denied shell/script hosts.
- Existing settings persistence and the D-057 density contract. No browser storage.
- Semantic design tokens and the existing shadcn/Base UI and UI SDK boundaries.

## 4. Milestone sequence

| Milestone | Outcome |
| --- | --- |
| P3-M1 | Project list, lifecycle, archive/restore, and project detail foundation |
| P3-M2 | Four-panel workbench shell with persisted global layout |
| P3-M3 | Todos, scratchpads, and linked project Docs |
| P3-M4 | Milestones |
| P3-M5 | Factual Git and Merlin project activity |
| P3-M6 | Typed launch actions and ChatGPT Project URL |
| P3-M7 | Workbench Docs and Resources panels, project detail integration |
| P3-M8 | Phase 3 acceptance, regression, accessibility, and Windows build closure |

P3-M1 through P3-M7 are implementation slices. P3-M8 is a verification and closure slice and may
produce corrective fixes only. Each slice is assigned to one `merlin-worker` and ends with the slice
closeout.

## 5. Milestone details

### P3-M1 — Project list and lifecycle

Build:

- Extend the project record with archive metadata (`archived_at`, `archive_reason`) and a nullable
  `chatgpt_project_url` column; no duplicate project table. P3-M1 validates and saves the URL using
  the existing HTTPS rules; P3-M6 adds the external-open action.
- Project list as a compact searchable table, not a card grid. Columns that have real sources now:
  project, status, repository state, Docs state. Add last meaningful activity, next milestone, open
  todos, and allocated resources as their sources arrive in later slices; show an honest unavailable
  state, never a fabricated zero.
- Status lifecycle: planned, active, passive, archived. Archive and restore are reversible and
  preserve data. Archive and restore record a Merlin activity event once P3-M5 exists; until then,
  store the timestamps without fabricating activity.
- Project detail/edit surface for name, description, status, repository connection, Docs
  configuration, and archive reason. Reuse the Phase 2 project creation flow.
- Search and simple status filters. A repository-unavailable project remains accessible.

Acceptance:

- A project can exist and be edited without a repository.
- Status changes, archive, and restore survive restart.
- Archived projects are excluded from the default active view but remain searchable and restorable.
- No project is deleted by archive or status change.
- Creating or opening a project does not fabricate activity.

Verification:

- Unit: lifecycle transitions, archive/restore rules, validation, and search/filter predicates.
- Integration: V13 migration, project repository round trips, Tauri command validation, and
  repository-unavailable reads.
- Frontend: table keyboard navigation, search, filters, empty/error/loading states, and accessible
  names.
- Native: `pnpm typecheck`, `pnpm lint`, `pnpm test:frontend`, `pnpm test:rust`,
  `pnpm test:rust:harness`.

### P3-M2 — Four-panel workbench and persisted layout

Build:

- Project workbench with fixed Docs, Todos, Activity, and Resources panels. No arbitrary
  rearrangement.
- Reuse the existing `PanelLayout` contract and `preflight_get_layout` /
  `preflight_save_layout`; persist layout globally in SQLite, never browser storage. Reuse the
  installed UI SDK resizable primitive and existing keyboard behavior.
- Defaults give Docs and Todos more space; Activity and Resources are secondary.
- Resize, collapse, restore, and reset to default. Visible focus, accessible names, and reduced
  motion.
- Project header with name, status, repository state, and actions. Docs panel opens the existing
  dedicated full-size editor view, not an editor squeezed into the panel.

Acceptance:

- The four panels are fixed in order and cannot be rearranged.
- Layout survives restart and is global across projects.
- Collapse/restore/reset and keyboard operation work, with focus preserved.
- A malformed persisted layout falls back safely without overwriting unrelated settings.

Verification:

- Unit: layout validation, migration of the existing proof layout, reset rules.
- Integration: SQLite persistence and command round trips; malformed layout fallback.
- Accessibility/frontend: UI SDK keyboard resize, collapse/restore, focus visibility, ARIA names,
  reduced motion.
- Native: the standard frontend/Rust gates.

### P3-M3 — Todos, scratchpads, and linked Docs

Build:

- V14 adds todos and a todo-to-Docs join table. `project_id` is nullable for standalone todos.
  Linked Docs store metadata references (Docs-root/project and relative path), never document
  content.
- States: to do, in progress, done. Optional due date. One scratchpad per todo. Created and
  completed timestamps. No priority, dependencies, nested subtasks, or complex workflow.
- Create/edit/status/complete actions; grouped by state and due date where useful. Todo detail shows
  the scratchpad and linked Docs; selecting a linked Doc opens the existing editor.
- Standalone todos surface in a compact "Standalone todos" section below the Projects table using the
  same controls. No new navigation destination and no fabricated project association.
- Completing a todo records a Merlin activity event once P3-M5 exists. Until then, persist the
  completion timestamp and leave activity backfill to P3-M5.

Acceptance:

- Todos and scratchpads survive restart.
- A todo can be standalone or belong to a project.
- A todo can link zero or more existing project Docs; missing Docs links degrade visibly without
  deleting the link or the document.
- Completion sets `completed_at`; reopening clears it.
- Todo changes never mutate document bytes.

Verification:

- Unit: state transitions, completion timestamps, due-date validation, link normalization, and
  missing-link behavior.
- Integration: V14 migration, project/standalone todo round trips, join-table integrity, and
  command validation.
- Frontend/accessibility: create/edit/complete, grouping, scratchpad, linked-Doc navigation, keyboard
  operation, and names.
- Native: the standard frontend/Rust gates.

### P3-M4 — Milestones

Build:

- V15 adds milestones: optional title, optional target date, status (upcoming, completed, cancelled),
  description, timestamps.
- Create/edit/status actions in the workbench or project detail. No Gantt chart, dependencies, or
  nesting.
- Next-milestone derivation for the project list: the next upcoming milestone by target date, with a
  stable fallback for undated milestones.
- Milestone status changes record a Merlin activity event once P3-M5 exists.

Acceptance:

- Milestones survive restart.
- Upcoming, completed, and cancelled states persist and are visibly distinct.
- The project list shows the correct next milestone or an honest empty state.
- Milestone changes never fabricate Git activity.

Verification:

- Unit: status transitions, next-milestone ordering, optional title/date handling.
- Integration: V15 migration, milestone round trips, and project-list derivation.
- Frontend/accessibility: create/edit/status controls, keyboard operation, and labels.
- Native: the standard frontend/Rust gates.

### P3-M5 — Factual Git and Merlin activity

Build:

- V16 adds project activity events with source (`git` | `merlin`), event type, summary, occurred time,
  and optional non-secret structured metadata.
- Git commits are read through a fixed-argument, bounded `git log` that mirrors the Phase 2
  `git_context` rules: no shell, no user-controlled arguments, stripped repository overrides, a
  process timeout, and no network. Deduplicate by commit identity. Import on explicit project open
  or refresh; no continuous background polling.
- First-commit date comes from Git when available and is never presented as project creation time.
- Merlin events: todo completion, milestone status change, document change, and archive/restore.
  Resource allocation is emitted by Phase 4 through the same event table. Opening a project or
  launching an application is never activity.
- Activity panel shows chronological, source-labeled events with timestamps. Missing repository or
  Git failure shows an honest unavailable state and preserves previously imported events.

Acceptance:

- Git and Merlin events are visually and structurally distinguishable.
- Activity is factual and source-labeled; no fabricated project-work events.
- Git unavailability does not erase prior events or fabricate new ones.
- No document content, secret, or arbitrary repository file content enters activity metadata.

Verification:

- Unit: event classification, source labeling, deduplication, next/previous ordering, and metadata
  minimization.
- Integration: V16 migration, event insertion from todo/milestone/document changes, and Git import
  dedupe.
- Filesystem/recovery: temporary Git repositories for bounded log, missing Git, unavailable
  repository, shallow history, and timeout behavior.
- Security: fixed arguments, no shell, no network, no content leakage.
- Frontend/accessibility: chronological list, source distinction, keyboard operation.
- Native: the standard frontend/Rust gates.

### P3-M6 — Typed launch actions and ChatGPT Project URL

Build:

- V17 adds launch actions per project with an explicit action kind: `application`, `terminal`,
  `url`, `folder`. Store validated, non-secret configuration only.
- `application`: canonical existing `.exe`, argument array, optional working directory. No shell.
- `terminal`: a typed executable and argument array launched in a new console with no shell-string
  interpretation. Shell/script hosts remain denied. The user sees the configured executable and
  arguments before execution; no secrets in arguments.
- `url`: HTTPS only, using the existing `ValidatedHttpsUrl` rules. Open through the system browser.
- `folder`: canonical existing directory, opened through the system file manager.
- Compatibility token: actions may receive the canonical repository path through an explicit typed
  argument, never through string interpolation.
- ChatGPT Project URL uses the same HTTPS validation and external browser action. No embedded
  WebView.
- Failures are content-free and do not expose environment data. No generic shell executor.

Acceptance:

- Every action kind validates and rejects unsafe configuration.
- Launching an application or URL does not create project work activity.
- A project without a repository can still use URL and folder actions; repository-dependent actions
  report an honest unavailable state.
- Terminal actions never interpret a shell command string.

Verification:

- Unit: action-kind validation, argument arrays, URL schemes, executable/working-directory
  canonicalization, denied shell hosts, repository-path token substitution, and secret rejection.
- Integration: V17 migration, launch-action CRUD, Tauri command boundary, and failure mapping.
- Security: no shell executor, no command interpolation, no secret exposure, and no capability
  expansion.
- Frontend/accessibility: configuration form, confirmation/error states, keyboard operation, and
  names.
- Windows: real application/folder/URL launch smoke checks; terminal launch in a Windows 11 build.
- Native: the standard frontend/Rust gates.

### P3-M7 — Workbench Docs and Resources integration

Build:

- Docs panel reuses the Phase 2 file tree, folders, recent documents, and create file/folder actions.
  Selecting a Doc opens the dedicated full-size editor view. No second editor or second Docs
  protocol.
- Resources panel is present with an honest empty/unavailable state until Phase 4; it must not show
  fabricated resources, allocations, accounts, or usage.
- Project detail integrates the workbench, todos, milestones, activity, and launch actions without
  duplicating canonical surfaces.
- Re-run the Phase 2 Docs golden paths affected by project navigation: open, edit, save, conflict
  visibility, missing repository, backup fallback, and trash.

Acceptance:

- Project Docs operations use the Phase 2 editor and recovery behavior.
- The Resources panel is honestly empty until Phase 4.
- Project navigation does not bypass Phase 2 expected-hash, conflict, or recovery gates.
- No regressions in the Phase 2 Docs workflows.

Verification:

- Unit: integration selectors and empty-state logic.
- Integration: editor open/save from the workbench, missing repository, and backup fallback.
- Filesystem/recovery: rerun the Phase 2 Docs regression matrix; no new direct file mutation without
  Phase 2 recovery coverage.
- Accessibility: panel-to-editor focus transfer and return, file tree, create actions.
- Native: the standard frontend/Rust gates plus the Phase 2 Docs tests.

### P3-M8 — Phase 3 acceptance and closure

Build:

- Corrective fixes only. No new scope.
- Run the complete Phase 3 verification matrix, the Phase 2 Docs regressions, accessibility checks,
  and the Windows 11 build.
- Update `BUILD-STATUS.md`, this plan's status line, `README.md` if commands changed, and
  `docs/DECISIONS.md` for material decisions.
- Record manual acceptance items and hosted CI as pending unless actually verified.

Acceptance:

- Every Phase 3 acceptance statement in `docs/IMPLEMENTATION-PLAN.md` is covered by a passing
  automated check or an explicitly recorded manual item.
- No Phase 2 regression is accepted silently.
- The production build excludes harness and proof surfaces.
- No secrets, document contents, fake activity, or fabricated resource states were introduced.

## 6. Decisions and risks

1. **Terminal actions are not a shell executor.** P3-M6 launches a typed executable with an argument
   array in a new console. Shell/script hosts remain denied, so shell pipelines are not supported.
   This is the conservative reading of `docs/SECURITY.md` §4 and is recorded in D-087.
2. **Standalone todos have a minimal surface.** They appear in a compact section below the Projects
   table, using the same controls and a nullable project association. This avoids a fourth
   navigation destination and keeps Overview for Phase 5. Recorded in D-087.
3. **The Resources panel is honest until Phase 4.** It shows an empty/unavailable state, not zero
   allocated resources, because no allocation source exists yet.
4. **Layout reuse.** The existing `PanelLayout` proof already has the four required panel IDs. P3-M2
   promotes it into the workbench without a second implementation or a new settings key.
5. **Git activity is bounded and explicit.** No continuous polling and no GitHub API. Import happens
   on project open or explicit refresh. A missing Git executable or repository pauses import; it
   never deletes imported events.
6. **Manual acceptance and hosted CI.** Windows 11 manual checks and hosted CI remain pending and are
   never inferred. The automated gates below are required before a milestone is called complete.

## 7. Verification matrix

| Gate | Required evidence |
| --- | --- |
| Format | `pnpm format:check` exits 0 |
| Types | `pnpm typecheck` exits 0 |
| Lint | `pnpm lint` exits 0, including frontend and both Rust targets |
| Frontend | `pnpm test:frontend` exits 0 with new project/todo/milestone/activity/layout tests |
| Rust | `pnpm test:rust` and `pnpm test:rust:harness` exit 0 with migration and command tests |
| Filesystem/recovery | Temporary-repository and Phase 2 Docs regression scenarios pass |
| Security | Launch, URL, path, argument, and activity-metadata tests pass; no shell executor |
| Accessibility | Keyboard/focus/name checks for panels, tables, todos, milestones, and launch actions |
| Windows build | Production build and packaged Windows 11 smoke checks pass, or are explicitly pending |
| Docs | `BUILD-STATUS.md`, this plan, `README.md`, and `docs/DECISIONS.md` match reality |

All native commands run through `powershell -NoProfile -File scripts/native.ps1 <command>`.

## 8. Definition of done

Phase 3 is complete at the automated level when:

- P3-M1 through P3-M8 are implemented, verified, and pushed.
- The Phase 3 acceptance list in `docs/IMPLEMENTATION-PLAN.md` is met.
- The Phase 2 Docs regression matrix still passes.
- The production build excludes harness and proof surfaces.
- `BUILD-STATUS.md` records the exact verification evidence, remaining manual acceptance, and
  unverified hosted CI.

Product-owner acceptance is recorded separately and is never inferred from code existing or from this
plan being executed.

## 9. Acceptance closure evidence (2026-12-01)

P3-M8 closed Phase 3 at the automated level. Every acceptance statement below maps to a passing check
or an explicit pending manual item. Exact commands, counts, and hashes are in `BUILD-STATUS.md` and
D-090.

### 9.1 Phase 3 acceptance (`docs/IMPLEMENTATION-PLAN.md`)

| Acceptance statement | Automated evidence |
| --- | --- |
| Projects can exist without repositories | `projects_db`: `project_without_repository_creates_project_store_and_survives_reopen`, `list_and_detail_reads_survive_an_unavailable_repository`; `ProjectsPage.test.tsx`: `creates and selects a project without a repository` |
| Panel layout persists | `layout_db`: `migration_restart_and_layout_round_trip_are_persistent_and_idempotent`; `settings_db`: layout isolation and repair tests; `ProjectWorkbench.test.tsx`: `keeps the global panel layout across project switches`; Chromium panel-behavior test |
| Todos/milestones survive restart | `todos_db`: `project_and_standalone_todos_round_trip_across_restart`; `milestones_db`: `milestones_round_trip_optional_fields_and_all_statuses_across_restart` |
| Activity is factual and source-labeled | `activity_db`: `todo_milestone_document_archive_and_restore_events_are_factual_and_minimal`, `project_creation_open_and_refresh_never_fabricate_merlin_activity`, `git_refresh_imports_bounded_commits_dedupes_and_stores_no_repository_content`; unit `event_sources_and_types_classify_git_and_merlin_events`; `ActivityPanel.test.tsx` |
| Launch actions are constrained and validated | `launch_validation`: HTTPS, executable, working-directory, argument, and shell-host denial tests; `launch_actions_db`: per-kind CRUD/exclusivity, content-free failures, and zero activity events after application, terminal, URL, and folder launches |

### 9.2 P3-M1 through P3-M8 acceptance statements

| Milestone | Automated evidence |
| --- | --- |
| P3-M1 lifecycle | `projects_db`: lifecycle/archive/restore through reopen, no-repository create/edit, unavailable-repository reads, V13; `ProjectsPage.test.tsx`: archived filter and restore, repository-unavailable access, editing; `activity_db`: creation and open never fabricate activity |
| P3-M2 workbench | `layout_db`: persistence and malformed fallback; `settings_db`: malformed layout never blocks unrelated settings; `ProjectWorkbench.test.tsx`: fixed order, keyboard resize/collapse/restore/reset, focus, proof-layout migration; Chromium panel test; WebView2 layout-restart test |
| P3-M3 todos | `todos_db`: restart, standalone/project scopes, join integrity, missing-link behavior, document-byte immutability, V14; todo unit transitions and link normalization; `TodosPanel.test.tsx`; `ProjectsPage.test.tsx`: standalone section and linked-Doc editor navigation |
| P3-M4 milestones | `milestones_db`: restart, all statuses, next-milestone derivation, Merlin-only events, V15; milestone unit transitions/ordering/optional fields; `MilestonesSection.test.tsx`: visibly distinct states and keyboard controls |
| P3-M5 activity | `activity_db`: V16, ordering, dedupe, bounded Git import without repository content, missing Git/unavailable repository preserve prior events, shallow history honest; unit classification and metadata minimization; `ActivityPanel.test.tsx`: source-labeled list and no polling |
| P3-M6 launch actions | `launch_validation` and `launch_actions_db`: every kind validates, unsafe configuration rejected, shell interpreters denied, terminal is a typed process with an argument array, URL/folder work without a repository while repository-dependent actions report honest unavailability, failures content-free, V17; `LaunchActionsSection.test.tsx`; real launch smoke checks remain manual/pending |
| P3-M7 workbench Docs | Phase 2 Docs regression matrix (74 tests); `ProjectsPage.test.tsx`: Docs workspace, editor open/return/focus, keyboard save, expected-hash editor path, project switch, archived read-only, no duplicated Docs surface in details, Resources honestly empty; real WebView2 registration/Docs/restart test |
| P3-M8 closure | The complete §7 matrix above passes; `verify:build-isolation` proves the production build excludes harness/proof surfaces; the Phase 2 Docs matrix passes with no recovery change; activity, secret, and Resources-honesty tests confirm no fabricated or leaked data was introduced |

### 9.3 Phase 2 Docs regression and production boundary

- The Phase 2 Docs regression command passed: 74 tests across `docs_edit`, `docs_conflicts`,
  `docs_backup`, `docs_trash`, `docs_reconciliation`, `docs_manifest`, and `docs_propagation`.
- No Phase 2 recovery behavior changed. The Phase 2 WebView2 project-registration test was updated
  only to follow the accepted P3-M1 project table rowheader and P3-M7 Docs workspace navigation; its
  Phase 2 protocol assertions are unchanged.
- P3-M8 changed only that test and documentation. No product source, schema, migration, secret
  handling, document-content handling, activity, or resource-state behavior changed.
- `verify:build-isolation` passed 7 checks; the production build excludes harness and proof surfaces.
  `verify:production-boundary` passed 8 gates for the current executable and installer.

### 9.4 Explicitly pending

- Manual Windows 11 acceptance, including a packaged-installer smoke pass, is pending.
- Real application, terminal, folder, and URL launch smoke checks were not performed; automated tests
  use injected fakes and no windows were opened.
- Hosted CI for the pushed tip is unverified because GitHub CLI is unavailable.
- Product-owner acceptance is not claimed.
