# Merlin Build Status

Last updated: 2026-11-30

## Now

- P2-M1–P2-M10 are implemented, verified, and pushed. P2-M11 is in progress; its corrective purge/contrast slice is `cd41475`.
- The correction makes attachment purge retryable after partial file removal (D-083) and restores WCAG AA contrast on removed attachment rows.
- A real WebView2 flow now imports, quarantines, purges, and axe-checks the attachment surface; the full automated suite passes.
- This status commit is the only commit after `cd41475`. After it is pushed, `HEAD` and `origin/main` match with no commits ahead.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending. Hosted CI is unverified because `gh` is not installed.

## Next

- **P2-M11 — final acceptance record** (`docs/PHASE-2-PLAN.md` §P2-M11): record the completed fault/accessibility/Windows matrix and residual limitations, then close Phase 2 automated acceptance.
- **Phase 3 — Projects and workbench** (`docs/IMPLEMENTATION-PLAN.md` Phase 3), after P2-M11 acceptance.

## Blocked

- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified because GitHub CLI is not installed; it is not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — P2-M11 corrective slice `cd41475` verified locally. Hosted CI is unverified.
- `format:check`, `typecheck`, `lint:frontend`, `lint:rust`, and `lint:rust:harness` exited 0.
- `test:themes`: 74 pairings, 1 theme, 48 production source files.
- `test:frontend`: 28 files, 167 tests. `test:e2e`: 8 Chromium tests.
- `test:webview2`: 3 real WebView2 tests, including attachment import/quarantine/purge with axe and restart persistence.
- `test:rust`: 145 tests; `test:rust:harness`: 148 tests. The new purge test proves partial file removal still finalizes metadata and audit.
- `tauri build --features custom-protocol,production --no-binary-patching`: production SHA256 `B38F6C9A0D35D392275B982656DBDFA86F2219CF4043BC14C20B0761E9215363`; installer SHA256 `FE966F6AF1DD7B01270A287B80B7FC0CEF302F8F3A8FE8F160D91F0CE66F129F` (3,805,227 bytes).
- `build:test-harness`: SHA256 `FA0010D9FADF51FADF65B56AF775B194D1794C07D7AC48B227DB9A4C3874F82A`.
- `verify:build-isolation`: 7 checks passed. `verify:production-boundary`: 8 gates passed. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exited 0. Older verification is in git history through `a783022` and the evidence files.
