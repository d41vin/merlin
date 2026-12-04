# Merlin Build Status

Last updated: 2026-12-04

## Now

- P4-M5 is implemented and verified. V22 adds `resource_models` (manually curated name,
  description, descriptive pricing note, active flag, timestamps) and
  `resource_model_project_associations` (descriptive model/project rows with uses/prefers and
  notes). No live catalogue, scraping, provider sync, background refresh, or harness measurement
  entity exists.
- Commands: `resource_model_create`, `resource_model_update`, `resource_model_active`,
  `resource_model_association_add`, `resource_model_association_update`, and
  `resource_model_association_remove`. Associations dedupe by model/project, reject inactive models
  and archived projects, and append content-free history events.
- Associations never change readiness, allowance status or balances, usage records, or project
  activity. Models and associations survive restart and remain manually editable. Non-credit
  resources remain usable without model, allowance, or usage fields.
- Resource detail shows an optional model list only when models exist, with Active/Inactive state,
  explicit "descriptive" association labels, and keyboard-operable create/edit/toggle/association
  dialogs. Pricing notes are labeled descriptive and never become balances.
- Hackathon/promotional rewards continue to use the same resource, allowance, reference, notes, and
  expiry fields; claiming preserves one source balance and creates no reward ledger or duplicate
  accounting. Migration-count assertions advanced from V21 to V22.

## Next

Phase 4 P4-M6 — Resource-project allocation and project activity.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks, real
  application, terminal, folder, URL, credential, model, and launch-workflow checks.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the documented temporary
  pnpm shim.

## Last verified

- 2026-12-04 — P4-M5 models and descriptive associations.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 46 files, 337 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 304 tests (88 unit, 216
  integration), including 6 `resource_models_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 307 tests
  (88 unit, 219 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0 (extra): Merlin Dark
  contrast, generated CSS, and 76 token-consuming source files validated.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
