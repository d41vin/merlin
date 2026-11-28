# Merlin Build Status

Last updated: 2026-11-29

## Now

- **Phase 2 P2-M3 — Backup enrollment and baseline** is committed as `1bfe64f` (`feat: add docs backup and baseline`). Automated gates pass. Manual Windows 11 acceptance and hosted CI remain pending.
- P2-M3 adds the append-only V5 metadata-only `docs_backup_state`, `docs_backup_files`, and `docs_baselines` schema; explicit enrollment; same-directory staged copies with staged/source hash verification and atomic publication; baselines only after both sides verify; preserved divergent, unreadable, and missing-source copies; explicit store-only and unavailable/deferred paths; and a backup status/review/refresh surface. Policy is recorded in D-073. Repository HEAD/branch context acquisition remains with P2-M5.
- **Phase 2 P2-M2 — Docs manifest and read-only source browser** remains committed as `8125497` (`feat: add read-only docs manifest and browser`). Manual Windows 11 acceptance and hosted CI remain pending.
- **Phase 2 P2-M1 — project identity, registration, and Project Store foundation** remains committed as `0dc77bc` (`feat: add project and docs registration foundation`). Manual Windows 11 acceptance and hosted CI remain pending.
- **Phase 1 M4 automated closure** is committed (`7b62f61`). M4.2 is product-owner accepted; M4.3–M4.6 automated gates pass but manual Windows 11 acceptance remains pending and is not inferred.
- Branch `main`; `origin/main` contains the verified P2-M3 history through `903773f`, including the focus-timing test fix. Hosted CI for this new tip cannot be queried locally because GitHub CLI is not installed; it is unverified and not inferred. The history through `c40e9a9` previously passed both hosted jobs.
- **Agent workflow:** `.opencode/agents/merlin.md` uses `steps: 400` and an explicit continuous-execution rule. A `/merlin` command at `.opencode/commands/merlin.md` runs the next roadmap work as the `merlin` agent; use `/merlin <instructions>` or select `merlin` in the agent picker. Verify the active agent before relying on these instructions.
- Workflow: one primary agent (`merlin`), optional read-only support, local commits and verified-slice pushes, `/wrap` for session handoff.

## Next

- Begin **Phase 2, P2-M4 — Editor, autosave, revisions, and offline active-copy editing** (`docs/PHASE-2-PLAN.md` §P2-M4, `docs/DOCS-AND-VAULT.md`, `docs/SECURITY.md`). Preserve P2-M1–P2-M3 records and all earlier gates. P2-M4 depends on the stable P2-M3 backup and baseline model.
- Continue autonomous implementation under D-069. Select the next unblocked slice; commit each verified slice locally.
- Complete M4.3–M4.6, P2-M1, P2-M2, and P2-M3 manual Windows 11 acceptance when the product owner is available; confirm hosted CI for the pushed history. Record separately; never infer.
- Push verified slices to `origin/main`; never force-push, rewrite history, delete remote branches, push tags, or publish packages.
- Update the pinned GitHub Actions that emit Node 20 deprecation warnings when convenient; maintenance, not a blocker.
- A native folder picker remains deferred (D-071).
- Resolve the read-only Git HEAD/branch acquisition choice from `docs/PHASE-2-PLAN.md` §6 before P2-M5; P2-M3 records no branch identity.

## Blocked

- No implementation blocker.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing). Use `powershell -NoProfile -File scripts/native.ps1 <command>`. No machine-wide changes without authorization.
- Manual Windows 11 acceptance is pending; it does not block implementation. Hosted CI for `c40e9a9` passed; the pushed P2-M3 tip is a new hosted run that cannot be queried locally because `gh` is not installed.
- Escalate only for the conditions in `AGENTS.md`: product direction, security/privacy/data integrity, destructive operations, money/publishing, gates that cannot run, repeated blockers, or unresolved consequential tradeoffs.

## Last verified

- 2026-11-29 — P2-M3 history pushed to `origin/main` (`c261410..903773f`) after the full local gate suite passed. Hosted CI for this new tip is unverified locally because `gh` is not installed.
- 2026-11-29 — P2-M3 gates, all through `scripts/native.ps1` and all exit 0: `format:check` (Prettier all files; rustfmt check); `typecheck` (three TypeScript projects); `lint:frontend`; `lint:rust`; `lint:rust:harness`; `test:themes` (74 required/declared pairings, 1 theme, 43 production source files); `test:frontend` (25 files, 130 tests); `test:e2e` (8 Chromium); `test:webview2` (3 real WebView2 tests, including backup enrollment and restart persistence); `test:rust` (60 tests, including 11 backup integration tests); `test:rust:harness` (63 tests); `tauri build` (release executable plus NSIS installer, 3.25 MiB, production SHA256 `8B63063E851635FEDE459E036C7B2482830B1C8264BFD911026E0C9DC551D596`); `build:test-harness` (harness SHA256 `37D6E6C89EEF1FAC29D3F03ABEFF7DD589EC6FE3352857A4D70988434178A1BA`); `verify:build-isolation` (7 checks); `verify:production-boundary` (8 gates, evidence in `test-results/production-boundary/evidence.json`); `git diff --check`.
- 2026-11-29 — `test: wait for dialog focus trap to settle` (`6cbc119`): the Chromium controls test now waits for Base UI's inert focus guard to return focus inside the modal instead of sampling the transient guard focus. Full Chromium suite passed 8/8.
- 2026-11-29 — `/merlin` command added at `.opencode/commands/merlin.md` with `agent: merlin`; it starts the next verified-slice run and accepts `$ARGUMENTS`. Prettier check passed. The existing `/wrap` command remains the only intentional stop-and-clean procedure.
- 2026-11-29 — `merlin.md` continuous-execution update: `steps` increased from 200 to 400; added explicit “a verified slice is not a session boundary” and “report only when stopping” rules; Prettier check passed; `opencode debug agents` reports the `merlin` agent with `steps: 400`; commit `f687953` pushed to `origin/main`.
- 2026-11-28 — P2-M2 history pushed to `origin/main` (`c40e9a9..f6977e2`) after the full local gate suite passed. Hosted CI for the new tip is unverified locally because `gh` is not installed.
- 2026-11-28 — P2-M2 gates, all through `scripts/native.ps1` and all exit 0: `format:check`; `typecheck`; `lint:frontend`; `lint:rust`; `lint:rust:harness`; `test:themes` (74 pairings, 1 theme, 42 production source files); `test:frontend` (24 files, 124 tests); `test:e2e` (8 Chromium); `test:webview2` (3 real WebView2 tests); `test:rust` (49 tests); `test:rust:harness` (50 tests); `tauri build`; `build:test-harness`; `verify:build-isolation`; `verify:production-boundary`; `git diff --check`.
- 2026-11-28 — P2-M1 gates, all through `scripts/native.ps1` and all exit 0: `format:check`; `typecheck`; `lint:frontend`; `lint:rust`; `lint:rust:harness`; `test:themes` (74 pairings, 39 source files); `test:frontend` (22 files, 114 tests); `test:e2e` (8 Chromium); `test:webview2` (3 real, including registration across restart); `test:rust` (42); `test:rust:harness` (43); `tauri build` (installer generated); `build:test-harness`; `verify:build-isolation`; `verify:production-boundary` (all eight gates); `git diff --check`.
- 2026-11-28 — M4.2–M4.6 and earlier workflow verification: see git history and `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`. No earlier failures remain open.
- 2026-11-28 — history through `c40e9a9` pushed to `origin/main`; hosted CI passed both jobs (114 Vitest tests; Node 20 action-deprecation warnings only). Manual Windows 11 acceptance remains pending.

## Durable state

- Decisions: D-061–D-066 (M4), D-068 (simplified workflow), D-069 (autonomous mandate), D-070 (controls harness), D-071 (P2-M1 registration/reconnect), D-072 (P2-M2 manifest and file policy), D-073 (P2-M3 explicit verified backup and baseline).
- Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- Session wrap-up: `.opencode/commands/wrap.md`. Continuous execution: `.opencode/agents/merlin.md` (`steps: 400`). Start sessions with the `merlin` agent.
- Read `AGENTS.md` before resuming.
