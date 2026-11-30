# Merlin Build Status

Last updated: 2026-12-01

## Now

- Phase 4 planning gate is complete: `docs/PHASE-4-PLAN.md` defines P4-M1 through P4-M11 under D-091.
- No Phase 4 implementation slice has started. Phase 3 remains complete at the automated level under D-090.
- HEAD is the Phase 4 planning commit and is pushed to `origin/main` by normal fast-forward.

## Next

- P4-M1 — Resource identity, fixed categories, ownership, potential resources, listing, and detail
  foundation (`docs/PHASE-4-PLAN.md` §5).
- Then P4-M2 — Accounts, allowances, overrides, reset/expiry, and readiness derivation core.

## Blocked

- Manual Windows 11 acceptance, including packaged-installer smoke checks and real application,
  terminal, folder, and URL launch checks, is pending and never inferred.
- Real resource launch and Credential Manager workflow smoke checks remain pending.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-01 — Phase 4 planning-only gate.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean and
  `cargo fmt --check` clean.
- `git diff --check` exit 0.
- No application code changed. Application test gates were not run for this docs-only slice; the
  Phase 3 P3-M8 evidence remains the last application verification.
- The plan, D-091, and this file are committed as `docs: plan Phase 4 resources milestones` and pushed
  by normal fast-forward.
