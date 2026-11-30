# Merlin Build Status

Last updated: 2026-12-01

## Now

- Phase 3 (Projects) is complete at the automated acceptance level under D-090. P3-M1 through P3-M8 are implemented, verified, committed, and pushed; `docs/PHASE-3-PLAN.md` §9 maps every acceptance statement to its evidence.
- Delivered: project list and lifecycle, the fixed four-panel workbench with persisted global layout, todos/scratchpads, linked Docs, milestones, factual Git and Merlin activity, typed launch actions, the ChatGPT URL action, and workbench Docs/Resources panels.
- P3-M8 corrected one gate failure: the Phase 2 WebView2 project-registration test still targeted the pre-P3 project button list and embedded Docs browser. It now follows the accepted project-table rowheader and Docs workspace navigation with unchanged Phase 2 assertions. No product behavior, recovery protocol, schema, dependency, or feature changed.
- HEAD is the P3-M8 closure commit containing this file and is pushed to `origin/main` by normal fast-forward.

## Next

- Phase 4 planning-only gate: write `docs/PHASE-4-PLAN.md` for Resources under D-086 before any Phase 4 implementation.
- Then the first Phase 4 implementation slice selected from that plan.

## Blocked

- Manual Windows 11 acceptance, including packaged-installer smoke checks and real application/terminal/folder/URL launch checks, is pending and never inferred.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-01 — P3-M8 acceptance and closure.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 42 files, 295 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 221 tests (41 unit + 180 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 224 tests (41 unit + 183 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 69 production source files.
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test docs_edit --test docs_conflicts --test docs_backup --test docs_trash --test docs_reconciliation --test docs_manifest --test docs_propagation` exit 0: 74 Phase 2 Docs regression tests across 7 binaries.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:e2e` exit 0: 8 Chromium tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm build:test-harness` exit 0: optimized harness SHA256 `F099406CF4EB6EC3C0A543D88ABD27B234C25D06F05AFDE987D5D1087A4D0C1E`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:webview2` exit 0: 3 real WebView2 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm verify:build-isolation` exit 0: 7 checks; production excludes harness and proof surfaces.
- `powershell -NoProfile -File scripts/native.ps1 pnpm tauri build --features custom-protocol,production --no-binary-patching` exit 0: executable SHA256 `B438AB4D5D75064007D06E436F20B3D5671C933CF77226664E44A2633FBD7EAD`; NSIS installer SHA256 `DD01531B45C70AA505F32951A1DB033A3F83263B018BA4E07ED8026024E66682`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm verify:production-boundary` exit 0: 8 gates with the executable and installer hashes above.
- `git diff --check` exit 0.
- Pending: manual Windows 11 acceptance, packaged-installer smoke checks, real launch smoke checks, and hosted CI.
