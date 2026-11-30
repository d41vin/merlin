# Merlin Build Status

Last updated: 2026-12-01

## Now

- P3-M5 adds append-only V16 `project_activity_events`: source (`git` | `merlin`), event type, bounded summary, occurred time, optional commit identity, bounded metadata JSON, and created time. Structural checks require Git events to carry a commit identity and Merlin events not to; a partial unique index deduplicates `(project_id, source, external_id)`.
- `activity_list` returns newest-first events with the stable `occurred_at DESC, created_at DESC, id DESC` tie-break. `activity_refresh` imports factual Git commits on explicit project open or refresh and returns `available`, `unavailable`, or `no_repository` with a newly imported count and an optional earliest Git commit time. It never deletes prior events on failure.
- Git import reuses the shared fixed-argument bounded process runner with the Phase 2 environment restrictions, `--max-count=200`, hash/timestamp validation, subject sanitization, and no bodies, diffs, file names, author identities, or network access. Shallow history never claims a true first commit.
- Merlin hooks emit `todo_completed` (project todos only, actual done transition), `milestone_status_changed` (actual status change), `document_changed` (successful create or content-changing save), and `project_archived` / `project_restored` after success. `resource_allocated` is allowed for Phase 4 but not emitted. Insertion is best-effort and never changes a primary operation result.
- The workbench Activity panel shows text-labeled Git/Merlin sources, event types, summaries, `<time>` timestamps, short Git hashes, loading/empty/error states, a Refresh action, an earliest/first Git commit line (never project creation), and honest unavailable/no-repository warnings. It refreshes once per non-archived project open with no timers, polling, or listeners; archived projects remain read-only.
- No document content, secret, diff, arbitrary repository file content, browser storage, telemetry, or fabricated project-work event is added.
- HEAD is the P3-M5 slice commit containing this file and is pushed to `origin/main` by normal fast-forward.
- Manual Windows 11 acceptance, hosted CI, WebView2 e2e, and packaged Windows build smoke checks remain pending and are never inferred.

## Next

- **P3-M6 — Typed launch actions and ChatGPT Project URL** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M7 — Workbench Docs and Resources integration** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-01 — P3-M5 implementation slice.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 38 files, 265 tests, including 9 Activity panel tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 206 tests (36 unit + 170 integration), including 10 `activity_db` integration tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 209 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 60 production source files.
- `git diff --check` exit 0.
- WebView2 e2e, production packaging, hosted CI, and manual Windows 11 acceptance were not run for this slice and remain pending.
