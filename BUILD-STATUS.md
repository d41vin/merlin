# Merlin Build Status

Last updated: 2026-12-02

## Now

- P4-M3 is implemented, verified, committed, and pushed. V20 adds `usage_records` and the explicit
  `allowances.verification_source` metadata. Manual usage records are append-only, store amount, unit,
  recorded time, source, notes, and an optional user-stated remaining balance.
- Only the explicit verification action sets `Verified`, advances `last_verified_at`, and records the
  user-supplied timestamp and balance values. Manual usage never verifies an allowance; a stated
  balance is shown as Expected with manual provenance.
- Reset and expiry presentation are re-derived on read after usage and verification. No background
  writer or provider request exists.
- Aggregation is a display calculation per resource only. It requires matching resource, scope or
  account, unit, basis, and known non-expired balances; overrides are excluded with the shared
  allowance they replace. Unknown, Stale, Expired, mixed, and cross-resource members are listed as
  exclusions instead of producing a definitive total. No merged balance is persisted.
- Resource detail shows usage history, verification timestamps and source, manual/expected labels,
  aggregate unit/scope/basis/provenance, and excluded members for incomplete totals.
- P4-M1/P4-M2 behavior is preserved; migration-count assertions were advanced from V19 to V20.

## Next

Phase 4 P4-M4 — API-key metadata and Windows Credential Manager integration.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks and real
  application, terminal, folder, and URL launch checks.
- Real resource and Credential Manager launch workflow smoke checks remain pending.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-02 — P4-M3 manual usage, explicit verification, and display-only aggregation.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (frontend ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 44 files, 324 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 285 tests (79 unit, 206
  integration), including 6 `resource_usage_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 288 tests.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance, real launch smoke checks, and hosted CI remain pending and are never
  inferred.
