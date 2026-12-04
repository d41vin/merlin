# Merlin Build Status

Last updated: 2026-12-05

## Now

- P4-M7 is implemented and verified. V24 adds resource-account archive metadata, allowance trash
  metadata, a 30-day retention window, override-resolution guards, a resource purge guard, and
  lifecycle history event types.
- Resource archive is reversible and stores prior ownership, reason, and timestamp. Restore uses the
  stored status with a deterministic fallback. Archived resources leave the default active view but
  remain available through the Archived filter and Trash.
- Account archive/restore uses the existing `archived` account status plus archived-at and prior
  status metadata. Archived accounts do not establish readiness or accept new API keys.
- Allowances move to Trash without a new status enum and keep all source values and usage records.
  A shared allowance with dependent overrides cannot be trashed until the override is resolved.
- Permanent purge requires the archived/trashed state, explicit confirmation, a 30-day elapsed
  window, and no project allocation. Resource purge deletes Credential Manager entries before the
  atomic metadata deletion, treats an already-missing credential as success, and leaves projects and
  project activity intact. No timer or background deletion exists.
- Resource history includes allocation, archive, restore, trash, and restore events with fixed,
  content-free summaries. The UI shows a Merlin source label and the Trash/retention view with
  restore, disabled-purge reasons, confirmation, focus return, and announced results.
- Migration-count assertions advanced from V23 to V24 across the Rust integration suites.

## Next

Phase 4 P4-M8 — Resource/account attachment storage and shared references.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks and real
  resource archive/trash/purge and Credential Manager checks.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the documented temporary
  pnpm shim.

## Last verified

- 2026-12-05 — P4-M7 resource archive, 30-day trash/retention, purge, and history.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 47 files, 350 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 330 tests (95 unit, 235
  integration), including 12 `resource_lifecycle_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 333 tests (95
  unit, 238 integration).
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test credentials` exit 0: 2 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings and
  78 token-consuming production sources.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
