# Merlin Build Status

Last updated: 2026-12-04

## Now

- P4-M6 is implemented and verified. V23 adds `resource_project_allocations` as a unique
  resource/project join with allocated time and optional notes. Re-allocating the same pair is
  idempotent; removal deletes only the join.
- Commands: `resource_allocation_allocate`, `resource_allocation_remove`,
  `project_resource_allocations_list`, and `resource_project_allocations_list`. Only owned,
  non-archived resources may be newly allocated to an active project; potential, archived, and
  archived-project cases return content-free errors.
- Allocation is not consumption. It never changes allowance balances, usage records, readiness,
  credentials, attachments, or project data. Removal records `resource_unallocated` in resource
  history and never deletes the resource, account, allowance, attachment, or project.
- A new allocation inserts exactly one existing `resource_allocated` Merlin event into
  `project_activity_events`, with constant content-free summary text and only `resourceId` and
  `category` metadata. Removal inserts no project activity.
- The workbench Resources panel shows real allocations and their accounts with allocation/removal
  controls, keyboard operation, announcements, and an honest empty/error state. Selecting a resource
  opens its canonical detail through the existing typed in-memory navigation with an optional
  selected resource ID; no router, URL, hash, deep link, or browser storage exists.
- The project list shows the `resourcesAllocated` join count, never a usage total.
- Migration-count assertions advanced from V22 to V23 across the Rust integration suites.

## Next

Phase 4 P4-M7 — Resource archive, 30-day trash, retention, and resource history.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks, real resource
  allocation/removal, and real application, terminal, folder, URL, credential, model, and
  launch-workflow checks.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the documented temporary
  pnpm shim.

## Last verified

- 2026-12-04 — P4-M6 resource-project allocation and project activity.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 47 files, 346 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 314 tests (91 unit, 223
  integration), including 7 `resource_allocations_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 317 tests (91 unit,
  226 integration).
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test activity_db` exit 0: 10 tests.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
