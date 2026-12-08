# Merlin Build Status

## Now

- P5-M2 — Overview page foundation, local date, factual summary, and quick-add — is implemented and
  verified at the automated level. The frontend Overview replaces the Phase 1 placeholder with a typed
  `overview_snapshot` read path, the current local date, exact summary counts, a standalone-todo dialog
  through `todo_create`, one-shot project/resource create intents on the typed navigation, honest
  loading/error/retry and browser-unavailable states, and an empty-database start block. No backend
  command, schema migration, provider call, polling timer, browser storage, or new dependency was
  added.
- P5-M1 — Overview read model, canonical snapshot, and attention eligibility — remains verified at the
  automated level. It adds the read-only `overview_snapshot` command, the clock-injected
  `services/overview.rs` derivation, global bounded reads for due todos, upcoming milestones, and
  open-conflict counts, and the `overview_db` integration target. No schema migration, frontend
  change, provider call, watcher, timer, or write command was added.
- Phase 4 remains complete at the automated acceptance level under D-092. Its closure evidence is
  preserved below; no Phase 5 acceptance is claimed.

## Next

- P5-M3 — Conditional attention items, canonical project links, and selected-project navigation
  (`docs/PHASE-5-PLAN.md` §5). It depends on P5-M2 and extends the typed Overview snapshot and
  navigation without recomputing eligibility in the frontend.

## Blocked

- P5-M3 through P5-M7, Phase 5 automated acceptance, manual Overview acceptance, and product-owner
  acceptance have not been completed or claimed.
- Real WebView2 Overview rendering, navigation, quick-add restart persistence, and canonical-record
  linking remain P5-M7 closure work; they are not claimed by the Chromium mocked-IPC test.
- Manual Windows 11 acceptance for Phases 1–4 remains pending: real
  resource/application/terminal/URL/folder launch smoke checks, packaged-installer smoke checks, real
  Credential Manager and attachment workflows, and product-owner acceptance. Automated fakes are not
  manual acceptance.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the documented temporary shim.

## Last verified

- 2026-12-09 — P5-M2 Overview page foundation, local date, factual summary, and quick-add.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier matched all files
  and `cargo fmt --check` passed.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint plus both Rust
  Clippy runs with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 50 files, 386 tests,
  including the new 9-test `OverviewPage.test.tsx` and the updated AppShell/navigation tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e` exit 0: 10 Chromium tests, including
  the updated product-shell honest-state test and a new mocked-IPC Overview foundation test covering
  the local date, exact summary, quick-add via `todo_create`, one-shot project/resource create
  dialogs, axe WCAG 2.0/2.1 A/AA, no browser storage, no external request, and no console error.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings for
  1 bundled theme; 84 production source files consume registered tokens.
- `git diff --check` exit 0.
- P5-M2 uses only the existing `overview_snapshot`, `todo_create`, and navigation surfaces. The
  Overview read path invokes `overview_snapshot` with the local calendar date only; focus/visibility
  date rollover reloads once with no timer or polling; failures show a content-free error and explicit
  Retry; zero counts render as zero and unavailable counts render as an error. No migration, new
  setting key, theme/density behavior, browser storage, generic IPC, or fabricated data was added.
- Manual Windows 11 Overview acceptance, real WebView2 quick-add restart persistence, real
  launch/packaged-installer smoke checks, hosted CI, and product-owner acceptance remain pending and
  are never inferred from these automated results.
- 2026-12-09 — P5-M1 Overview read model, canonical snapshot, and attention eligibility.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier matched all files
  and `cargo fmt --check` passed.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint plus both Rust
  Clippy runs with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 377 tests (107 unit, 270
  integration), including 5 new `services::overview` unit tests and the new `overview_db` target.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 380 tests (107 unit,
  273 integration; the harness feature adds 3 `database_paths` tests).
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test overview_db` exit 0: 5 tests (empty database, populated canonical IDs and
  exact counts/readiness/ordering, unknown-vs-zero preservation, serialization canaries, invalid-date
  rejection).
- `git diff --check` exit 0.
- The `overview_db` tests prove zero counts and no records on an empty database; canonical project and
  resource IDs with exact counts; readiness equality with the accepted resource list; exclusion of
  archived projects/resources, completed/cancelled records, resolved conflicts, non-error incomplete
  sync operations, and unknown dates; and no serialization of filesystem paths, repository URLs,
  document metadata/bodies, attachment metadata/payloads, credential references, API-key metadata,
  activity metadata, or launch configuration. No migration was added; the existing V27 migration tip
  is unchanged and `projects_db` still verifies 27 migrations.
- Manual Windows 11 Overview acceptance, real launch/packaged-installer smoke checks, hosted CI, and
  product-owner acceptance remain pending and are never inferred from these automated results.
- 2026-12-09 — Phase 5 planning gate (documentation only; no product code changed).
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier reported all
  matched files formatted and `cargo fmt --check` passed.
- Node assertion check over `docs/PHASE-5-PLAN.md` (status line, nine sections, P5-M1–P5-M7, seven
  Build/Acceptance/Verification/Dependencies field sets, all three acceptance statements, and the key
  gate commands) exit 0: `PHASE5_PLAN_STRUCTURE_OK`.
- `git diff --check` exit 0.
- No frontend, Rust, theme, browser, WebView2, or production-build gate was run for this
  documentation-only slice; those remain the Phase 5 implementation gates.
- 2026-12-09 — P4-M11 Phase 4 closure (corrective only).
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 49 files, 376 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 367 tests (102 unit, 265
  integration), including the new `final_integrated_purge_removes_every_managed_class` test.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 370 tests (102 unit,
  268 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings for
  1 bundled theme; 80 production source files consume registered tokens.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e` exit 0: 9 Chromium tests, including
  the new populated resource list keyboard/filter/axe test.
- `powershell -NoProfile -File scripts/native.ps1 pnpm build:test-harness` exit 0: optimized harness
  SHA-256 `F6E43521CD0AC96FEE8DCA91552C8E4091F210978AF5303CDAD0BCA49DCA6D16`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:webview2` exit 0: 3 real WebView2 tests,
  including resource create/detail/list through the native IPC boundary.
- Phase 2 Docs regression command exit 0: 74 tests across `docs_edit`, `docs_conflicts`, `docs_backup`,
  `docs_trash`, `docs_reconciliation`, `docs_manifest`, and `docs_propagation`.
- Phase 2 attachment regression command exit 0: 25 tests across `docs_attachments`,
  `attachment_envelope`, `attachment_sensitive_data`, `dpapi_aes_gcm`, and `credentials`.
- Phase 3 project/activity/launch regression exit 0: 64 tests across `projects_db`, `layout_db`,
  `settings_db`, `todos_db`, `milestones_db`, `activity_db`, `launch_actions_db`, and
  `launch_validation`. The plan's original command listed a nonexistent `project_lifecycle` target and
  exited 101; it was corrected to `projects_db`, which carries project lifecycle integration coverage.
  No test was removed or assertion weakened.
- Phase 4 focused suites exit 0: 85 tests across `resources_db`, `resource_accounts_db`,
  `resource_allowances_db`, `resource_usage_db`, `resource_credentials_db`, `resource_models_db`,
  `resource_allocations_db`, `resource_lifecycle_db`, `resource_attachments_db`,
  `attachment_versions_db`, and `resource_launch_actions_db`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm verify:build-isolation` exit 0: 7 checks against
  the final production and optimized-harness executables (the pre-build run skipped the two executable
  checks because the production executable did not yet exist; the final post-build run passed all 7).
- `powershell -NoProfile -File scripts/native.ps1 pnpm tauri build --features
  custom-protocol,production --no-binary-patching` exit 0: production executable
  `D576BC9FC910F338EA3B24384DC9609439601EE4D1284357A6B5984758269991` (16,455,168 bytes); NSIS installer
  `DF81BA24A1E202EEBEF42D151601A9934F7028016F0FE948F56C520470C45756` (4,268,774 bytes).
- `powershell -NoProfile -File scripts/native.ps1 pnpm verify:production-boundary` exit 0: 8 gates,
  production executable and installer hashes above, optimized harness hash above.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance, real resource launch smoke checks, packaged-installer smoke checks,
  hosted CI, and product-owner acceptance remain pending and are never inferred.
