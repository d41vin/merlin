# Merlin Build Status

Last updated: 2026-11-30

## Now

- P3-M2 promotes the Phase 0 panel proof into the project workbench: fixed Docs/Todos/Activity/Resources panels use the existing UI SDK resizable primitive and the unchanged `preflight.panel_layout.v1` SQLite key.
- The shared `usePanelLayout` hook now owns validation, load, migration, reset, save ordering, and safe fallback for both the harness proof and the workbench. The default is 35/35/15/15 with matching restore sizes; the exact old 25/25/25/25 proof snapshot migrates once.
- Selecting a project opens a workbench header (name, status, repository state, project-details and restore actions) above the panels. Docs/Todos/Activity/Resources show honest states; the existing Phase 2 Docs browser, editor, backup, conflict, recovery, trash, attachment, and watcher flows remain reachable in project details.
- P3-M1 list, search/filter, edit, archive/restore, URL configuration, repository connection, and Docs-root configuration remain reachable and tested. No new settings key, schema, browser storage, or migration was added.
- HEAD is the P3-M2 slice commit containing this file; it is pushed to `origin/main` with a normal fast-forward.
- Manual Windows 11 acceptance, hosted CI, WebView2 e2e, and packaged Windows build smoke checks remain pending and are not inferred.

## Next

- **P3-M3 — Todos, scratchpads, and linked Docs** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M4 — Milestones** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M5 — Factual Git and Merlin activity** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — P3-M2 implementation slice.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 32 files, 224 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 162 tests, including malformed-layout isolation and layout-key repair coverage.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 165 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 51 production source files.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e` exit 0: 8 Chromium tests.
- `git diff --check` exit 0 (CRLF normalization warning only).
- WebView2 e2e, production packaging, and manual acceptance were not rerun and remain pending for P3-M8 or manual acceptance.
