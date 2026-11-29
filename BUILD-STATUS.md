# Merlin Build Status

Last updated: 2026-11-30

## Now

- P2-M1–P2-M10 are implemented, verified, and committed; the P2-M10 feature tip is `a783022`.
- P2-M10 delivers V12 attachment quarantine/purge metadata, content-free security audit, mandatory redaction confirmation, bounded local secret detection, quarantine blocking, and purge of managed payloads and derivatives (D-082). The P2-M9 attachment feature tip is `5a1aa3e` (D-081).
- Phase 1 M4 automated closure is complete. M4.2 is accepted; manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending.
- This status commit is the only commit after `a783022`. Hosted CI is unverified because `gh` is not installed.
- Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands. The temporary pnpm shim at `%TEMP%\opencode\merlin-pnpm-shim\pnpm.exe` is recreated with the documented SHA-256 check when missing.

## Next

- **P2-M11 — Fault injection, restart, accessibility, and Phase 2 acceptance** (`docs/PHASE-2-PLAN.md` §P2-M11): run the full recovery/security/accessibility/Windows matrix, record residual limitations, and fix any defect in separate corrective commits.

## Blocked

- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified because GitHub CLI is not installed; it is not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — P2-M10 redaction/quarantine/purge feature `a783022` verified locally before this status commit. Hosted CI is unverified.
- `format:check`, `typecheck`, `lint:frontend`, `lint:rust`, and `lint:rust:harness` exited 0.
- `test:themes`: 74 pairings, 1 theme, 48 production source files.
- `test:frontend`: 28 files, 167 tests. `test:e2e`: 8 Chromium tests. `test:webview2`: 3 real WebView2 tests including restart persistence.
- `test:rust`: 144 tests, including 7 `attachment_sensitive_data` tests for V12 migration, redaction confirmation, content-free refusal audit, quarantine blocking across restart, purge of shared payloads and derivatives, and no reuse of quarantined payloads.
- `test:rust:harness`: 147 tests.
- `tauri build --features custom-protocol,production --no-binary-patching`: production SHA256 `C023B22B63EEA90736B0239B97BEA3191C4F2EF334BA9D8B5014C82DD3533032`; installer SHA256 `4938036A8E33CA23132B5A772C69AAB79224EEE64F7985896972EF5A9A88CFDB` (3,799,420 bytes).
- `build:test-harness`: SHA256 `3C49B540667087B6F7F948AAA344CAA09F58884E9463BFDE5A91C886D79AC619`.
- `verify:build-isolation`: 7 checks passed. `verify:production-boundary`: 8 gates passed. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exited 0. Older M1–M9 verification is recorded in git history through `5a1aa3e` and the evidence files.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
