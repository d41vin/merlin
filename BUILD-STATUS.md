# Merlin Build Status

Last updated: 2026-12-02

## Now

- P4-M2 is implemented, verified, committed, and pushed. V19 adds `resource_accounts` and
  `allowances`; account and allowance create/update/status commands, shared/override resolution,
  reset/expiry derivation, readiness derivation core, and the compact account/allowance detail
  surfaces are in place.
- Amounts are nullable canonical decimal text with fixed-point comparison. Unknown is null, never
  zero. Expired is derived from `expires_at`; a passed reset presents the current cycle as Expected.
  No background job mutates allowances.
- The command layer still reports owned resources as `Unknown` readiness because no resource launch
  actions exist until P4-M10. The pure readiness truth table is implemented and tested for P4-M10.
- Shared allowances are displayed once at resource level. Overrides replace only the inheriting
  account view; removing an override restores the shared view. No aggregate total is shown.
- `Verified` and `last_verified_at` remain reserved for P4-M3; M2 stores only Expected, Stale, and
  Unknown base states through its commands.
- The tree is clean and HEAD is the latest commit on `origin/main`.

## Next

Phase 4 P4-M3 — manual usage records, explicit verification timestamps, and display-only
aggregation.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks and real
  application, terminal, folder, and URL launch checks.
- Real resource and Credential Manager launch workflow smoke checks remain pending.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-02 — P4-M2 accounts, allowances, overrides, reset/expiry, and readiness derivation core.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (frontend ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 44 files, 321 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 269 tests, including
  5 `resource_accounts_db` and 6 `resource_allowances_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 272 tests.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance, real launch smoke checks, and hosted CI remain pending and are never
  inferred.
