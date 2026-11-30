# Merlin Build Status

Last updated: 2026-11-30

## Now

- P3-M3 adds append-only V14 `todos` and `todo_docs`. Todos are project-scoped or standalone, have one scratchpad, an optional date-only due date, `todo` / `in_progress` / `done` status, and `completed_at` only while done.
- Rust commands `todos_list`, `todo_get`, `todo_create`, `todo_update`, `todo_set_status`, `todo_link_doc`, and `todo_unlink_doc` use `ContentFreeString` and content-free errors. Project todos link only their own project Docs; standalone todos use an explicit project reference. Links store project and relative-path metadata only and are validated against the current Docs manifest without reading document bytes.
- The workbench Todos panel is grouped To do / In progress / Done with due-date-then-creation ordering, create/edit/status/complete/reopen actions, and a detail dialog for the scratchpad and linked Docs. Missing links stay visible and removable. Opening an available link reuses the existing project-details `DocsEditor`, switching projects when needed.
- Standalone todos appear in a compact section below the Projects table and never inherit a project. Archived projects show project todos read-only until restore; standalone todos remain editable.
- No activity events, milestones, resources, document content, browser storage, or new dependencies were added.
- HEAD is the P3-M3 slice commit containing this file and is pushed to `origin/main` by normal fast-forward.
- Manual Windows 11 acceptance, hosted CI, WebView2 e2e, and packaged Windows build smoke checks remain pending and are not inferred.

## Next

- **P3-M4 — Milestones** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M5 — Factual Git and Merlin activity** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — P3-M3 implementation slice.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 35 files, 240 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 177 tests, including 8 todo unit tests and 7 todo integration tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 180 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 54 production source files.
- `git diff --check` exit 0.
- WebView2 e2e, production packaging, hosted CI, and manual Windows 11 acceptance were not run for this slice and remain pending.
