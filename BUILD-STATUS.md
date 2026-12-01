# Merlin Build Status

Last updated: 2026-12-02

## Now

- P4-M1 is implemented, verified, committed, and pushed. V18 adds `resources`,
  `resource_references`, and append-only `resource_history_events`; typed resource commands and the
  compact expandable Resources list/detail replace the Phase 3 placeholder.
- Readiness is derived only. Potential and archived resources are `Unavailable`; owned resources are
  `Unknown` until P4-M2/P4-M10 add route, account, and allowance inputs. No resource is presented as
  `Available`.
- Accounts, allowances, credentials, models, allocations, attachments, archive/trash, and resource
  launch actions do not exist yet. Their detail sections show honest not-yet-available states.
- The tree is clean and HEAD is the latest commit on `origin/main`.

## Next

Phase 4 P4-M2 — accounts, shared/account-specific allowances, overrides, reset/expiry, and the
readiness derivation core.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks and real
  application, terminal, folder, and URL launch checks.
- Real resource and Credential Manager launch workflow smoke checks remain pending.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-02 — P4-M1 resource identity, categories, ownership, potential claim, list, and detail.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (frontend ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 44 files, 314 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 235 tests, including 9
  `resources_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 238 tests.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance, real launch smoke checks, and hosted CI remain pending and are never
  inferred.
