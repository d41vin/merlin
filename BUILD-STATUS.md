# Merlin Build Status

Last updated: 2026-11-30

## Now

- Phase 2 is complete at the automated acceptance level (D-085). Phase 3 is ready to execute from `docs/PHASE-3-PLAN.md`.
- The overnight workflow is implemented (D-086): `/overnight` supervisor, one bounded `merlin-worker` at a time, 60% context guard, structured `MERLIN_STATUS` handoff, `/wrap-slice` per-slice closeout, and end-of-run `/wrap`.
- `scripts/session-status.mjs` reads authenticated OpenCode API data and fails closed on an unknown model or limit. `merlin-auditor` is removed; `explore` remains.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending. Hosted CI is unverified because `gh` is not installed.

## Next

- **P3-M1 — Project list and lifecycle** (`docs/PHASE-3-PLAN.md` §5): status lifecycle, archive/restore, list/search/filters, project detail.
- **P3-M2 — Four-panel workbench and persisted layout** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M3 — Todos, scratchpads, and linked Docs** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — overnight workflow slice.
- `pnpm format:check` exit 0; `pnpm typecheck` exit 0; `pnpm lint:frontend` exit 0.
- `pnpm test:frontend`: 29 files, 190 tests passed. `pnpm test:themes`: 74 pairings, 1 theme, 48 production source files.
- `pnpm test:rust`: 145 tests passed. `pnpm test:rust:harness`: 148 tests passed on a serial rerun; the first parallel attempt failed with Windows paging-file error 1455 while the native suite compiled, not a test failure.
- `opencode debug agents` lists `merlin`, `merlin-orchestrator`, `merlin-worker`, and `explore`; `merlin-auditor` is absent. The workflow agents report the tokenrouter free model and 800 steps.
- Live `node scripts/session-status.mjs`: 55,289 / 200,000 (27.6%) with a recorded compaction, printed `-> HANDOFF`; fail-closed and compaction handling confirmed.
- `git diff --check` exit 0. E2E, WebView2, and production packaging were not rerun because this slice changed no application code, Rust production source, dependencies, or migrations; the `f316ec0` baseline remains.
- Older verification is in git history through `f316ec0` and the evidence files. Manual acceptance and hosted CI remain pending.
