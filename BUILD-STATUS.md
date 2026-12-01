# Merlin Build Status

Last updated: 2026-12-01

## Now

- Phase 3 automated acceptance is complete under D-090; P3-M1 through P3-M8 are implemented, verified, committed, and pushed (`c3e3940`).
- The Phase 4 planning gate is complete under D-091; `docs/PHASE-4-PLAN.md` defines P4-M1 through P4-M11.
- No Phase 4 implementation slice has started.
- The workflow supports `MERLIN_STATUS: SPLIT_REQUIRED`: a milestone that provably cannot fit one
  bounded worker returns a proposed two-part split, and the supervisor runs one plan-amendment worker
  before dispatching the first sub-slice. Scope and verification gates are never reduced to fit.
- HEAD is the latest workflow commit on `origin/main`; the tree is clean and no commits are ahead.

## Next

Phase 4 implementation — start in a fresh session from docs/PHASE-4-PLAN.md

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks and real
  application, terminal, folder, and URL launch checks.
- Real resource and Credential Manager launch workflow smoke checks remain pending.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-01 — artifact-hygiene guidance and oversized-milestone split: documentation and agent
  instructions only; no application code, Rust source, dependency, or migration changed.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier and `cargo fmt --check` clean.
- `git diff --check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 cargo clean --dry-run --manifest-path src-tauri/Cargo.toml` reports 14347 files, 14.3 GiB, and deletes nothing: `cargo clean` is not denied by the repository policy.
- Phase 4 planning gate (`d31a43f`) and the earlier workflow commits are documentation-only; their evidence is in git history.
- Phase 3 P3-M8 remains the last full application verification: 295 frontend, 221 Rust, 224 harness, 8 Chromium,
  and 3 WebView2 tests plus theme, isolation, and boundary gates (D-090, commit `c3e3940`).
- End-of-run wrap on 2026-12-01 reran `format:check` and `git diff --check` (both exit 0) for the documentation-only change.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
