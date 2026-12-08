# Merlin Build Status

## Now

- P4-M10 is implemented and verified. V27 generalizes `launch_actions` from
  project-only ownership to explicit typed `owner_type`/`owner_id` (`project` or
  `resource`) with an `enabled` flag. Existing Phase 3 project rows migrate
  unchanged, keep their repository-path token behavior, and no second
  launch-action table or shell executor exists.
- Resource actions use the existing typed `application`, `terminal`, `url`, and
  `folder` kinds. Executables take a structured literal argument array; resource
  actions reject the repository-path token, shell/script hosts, and secret-like
  labels, arguments, URLs, executables, and directories with content-free errors.
- Resource detail exposes create/edit/enable/disable/delete plus an explicit
  executable-and-arguments preview before execution. Launching a resource uses
  the existing system opener/process boundaries and injected fakes in tests; it
  creates no project activity, usage, consumption, balance change, verification
  timestamp, or readiness change.
- Readiness is now fully wired: enabled resource launch actions supply the
  access-route input to the existing P4-M2 derivation. The transitional
  `NotEvaluated` state is removed. No route or Unknown/Stale data stays Unknown;
  disabled routes, expiry, archived/blocked states, and potential ownership stay
  Unavailable; an enabled route with no allowance requirement or known
  Verified/Expected shared or Active-account capacity is Available. The truth
  table drives list, detail, filters, and summaries.
- Resource purge inventory now includes the resource's launch actions in the same
  transactional metadata finalization as attachments.

## Next

- Phase 4 P4-M11 — Phase 4 acceptance, regression, accessibility, and Windows
  closure (corrective only).

## Blocked

- Manual Windows 11 acceptance remains pending: real resource launch smoke checks,
  packaged-installer smoke checks, and the real Credential Manager/attachment
  workflows. Automated tests use injected fakes and are not manual acceptance.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the
  documented temporary shim.

## Last verified

- 2026-12-08 — P4-M10 resource launch actions and final readiness wiring (V27).
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 49 files,
  376 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 366 tests
  (102 unit, 264 integration), including 8 new `resource_launch_actions_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 369
  tests (102 unit, 267 integration).
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test launch_actions_db --test launch_validation` exit 0: 14
  Phase 3 launch regression tests.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance, real resource launch smoke checks, packaged-installer
  smoke checks, and hosted CI remain pending and are never inferred.
