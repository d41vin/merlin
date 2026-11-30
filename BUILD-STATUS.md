# Merlin Build Status

Last updated: 2026-12-01

## Now

- P3-M7 integrates the Phase 2 Docs protocol into the workbench. The Docs panel renders the shared Phase 2 tree, folders, recent-document list, and explicit create file/folder actions at the default 35% width with internal scrolling.
- Docs navigation is extracted into shared `DocsNavigation` and `DocsCreateActions` components. `DocsBrowser`, the workbench panel, and the full-size workspace use one tree/recent/create implementation and the existing `DocsStore` commands. No backend Docs command, migration, direct file write, or browser storage was added.
- Selecting a Markdown Doc in the Docs panel opens the existing full-size `DocsEditor` with the `openDocument`/`saveDocument` expected-hash protocol. Back to workbench saves a dirty buffer through the same editor close path and returns focus to the selected tree row.
- The full-size Docs workspace renders the existing `DocsBackupPanel` and `DocsBrowser` (preview/source, reconciliation, conflict review and resolution, recovery, trash, attachments, backup fallback). Workspace Edit uses the same editor; returning from the editor restores focus to the workspace.
- Project details no longer duplicate the Docs browser, backup, or editor. Docs-root configuration, project configuration, milestones, and launch actions remain. The workbench remains the canonical Todos/Activity/Docs surface, and the Project details toggle still works.
- Docs panel states are honest: active, no root, skipped, missing or unavailable root, repository unavailable, archived, loading, empty, and error. Archived projects keep Docs read-only; no data is deleted or fabricated.
- The Resources panel remains honestly empty until Phase 4: no resources, accounts, allocations, usage, balances, or zeros are fabricated.
- HEAD is the P3-M7 slice commit containing this file and is pushed to `origin/main` by normal fast-forward.
- Manual Windows 11 acceptance, hosted CI, WebView2 e2e, real launch smoke checks, and packaged Windows build checks remain pending and are never inferred.

## Next

- **P3-M8 — Phase 3 acceptance and closure** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- WebView2 e2e, packaged Windows build, and real launch smoke checks are pending.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-01 — P3-M7 implementation slice.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 42 files, 295 tests, including new Docs panel state, navigation, workspace, editor-return, create, project-switch, archived, and Resources honesty tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 221 tests (41 unit + 180 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 224 tests (41 unit + 183 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 69 production source files.
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test docs_edit --test docs_conflicts --test docs_backup --test docs_trash --test docs_reconciliation --test docs_manifest --test docs_propagation` exit 0: 74 Phase 2 Docs regression tests across 7 binaries.
- `git diff --check` exit 0.
- WebView2 e2e, packaged Windows build, real launch smoke checks, hosted CI, and manual Windows 11 acceptance were not run for this slice and remain pending.
