# Merlin Build Status

Last updated: 2026-11-30

## Now

- P3-M4 adds append-only V15 `milestones` scoped to an existing project: optional empty-string title, optional description, canonical date-only target date, `upcoming` / `completed` / `cancelled` status, and timestamps. No Gantt data, dependencies, nesting, ordering, or deletion.
- Rust commands `milestones_list`, `milestone_create`, `milestone_update`, and `milestone_set_status` use `ContentFreeString` and content-free `InvalidMilestone` errors. Any status transition persists; archived projects keep milestones read-only until restore; milestones work without a repository.
- Todo and milestone date validation now share `services::date::normalize_date_only`, so the same date passes or fails identically in both features.
- `ProjectSummary` carries a derived `nextMilestone` (id, title, target date). Only upcoming milestones are eligible; dated milestones win by earliest target date, ties use created-at then id, and undated milestones fall back to earliest created. The bounded query plus pure `next_upcoming_milestone` rule is unit-tested.
- Project details include a Milestones section with create/edit/status actions, optional title and target date, description, text-labeled status badges, archived read-only behavior, and honest loading/empty/error states. The project list adds a Next milestone column showing the title (`Untitled milestone` when empty), the target date when present, or `None upcoming`.
- No activity table, activity event, Git import, browser storage, telemetry, fabricated data, deletion, or new dependency was added. Milestone changes only persist the milestone row and markers.
- HEAD is the P3-M4 slice commit containing this file and is pushed to `origin/main` by normal fast-forward.
- Manual Windows 11 acceptance, hosted CI, WebView2 e2e, and packaged Windows build smoke checks remain pending and are never inferred.

## Next

- **P3-M5 — Factual Git and Merlin activity** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M6 — Typed launch actions and ChatGPT Project URL** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — P3-M4 implementation slice.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 37 files, 254 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 191 tests (31 unit + 160 integration), including 9 milestone/date unit tests (including every status transition) and 5 milestone integration tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 194 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 57 production source files.
- `git diff --check` exit 0.
- WebView2 e2e, production packaging, hosted CI, and manual Windows 11 acceptance were not run for this slice and remain pending.
