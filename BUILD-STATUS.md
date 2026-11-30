# Merlin Build Status

Last updated: 2026-11-30

## Now

- P3-M1 project list and lifecycle is implemented at the automated level: V13 adds archive metadata and the optional ChatGPT project URL to the existing `projects` table; status editing, archive, restore, and URL validation are implemented through typed Tauri commands; the Projects page is a compact, searchable, keyboard-operated table with an editable detail surface.
- HEAD is the P3-M1 slice commit containing this file. The slice is pushed to `origin/main` with a normal fast-forward; the local tree is clean after push.
- Archived projects are excluded from the default view, remain available through the archived filter and search, can be restored to their pre-archive status (Planned fallback for legacy rows), and are never deleted.
- Manual Windows 11 acceptance, hosted CI, and packaged Windows build smoke checks remain pending and are not inferred.

## Next

- **P3-M2 — Four-panel workbench and persisted layout** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M3 — Todos, scratchpads, and linked Docs** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M4 — Milestones** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — P3-M1 implementation slice.
- `pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `pnpm typecheck` exit 0.
- `pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `pnpm test:frontend` exit 0: 30 files, 203 tests passed.
- `pnpm test:rust` exit 0: 160 tests passed, including V13/legacy restore, lifecycle, URL, unavailable-repository, and command-validation coverage.
- `pnpm test:rust:harness` exit 0: 163 tests passed.
- `pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 49 production source files.
- `git diff --check` exit 0.
- E2E, WebView2, and production packaging were not rerun; they remain pending for P3-M8 or manual acceptance. Older verification evidence remains in git history.
