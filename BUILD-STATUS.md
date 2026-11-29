# Merlin Build Status

Last updated: 2026-11-29

## Now

- P2-M1–P2-M9 are implemented, verified, and committed; the P2-M9 feature tip is `5a1aa3e`.
- P2-M9 delivers V11 attachment metadata, shared `assets/` registration, deduplicated `MLATTCH1`-encrypted private payloads with reference-counted removal, safe preview, export warning, and the attachments UI (D-081). The earlier versioned envelope tip is `24d2b1c` (D-080).
- Phase 1 M4 automated closure is complete. M4.2 is accepted; manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M9 is pending.
- This status commit is the only commit after `5a1aa3e`. Hosted CI is unverified because `gh` is not installed.
- Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands. The temporary pnpm shim at `%TEMP%\opencode\merlin-pnpm-shim\pnpm.exe` was recreated with the documented SHA-256 check during this session.

## Next

- **P2-M10 — Sensitive-data detection, redaction, quarantine, and purge** (`docs/PHASE-2-PLAN.md` §P2-M10, `docs/DOCS-AND-VAULT.md` §10, `docs/SECURITY.md` §6).
- **P2-M11 — Fault injection, restart, accessibility, and Phase 2 acceptance** (`docs/PHASE-2-PLAN.md` §P2-M11).

## Blocked

- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M9 is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified because GitHub CLI is not installed; it is not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-29 — P2-M9 attachment storage and UI feature `5a1aa3e` verified locally before this status commit. Hosted CI is unverified.
- `format:check`, `typecheck`, `lint:frontend`, `lint:rust`, and `lint:rust:harness` exited 0.
- `test:themes`: 74 pairings, 1 theme, 48 production source files.
- `test:frontend`: 28 files, 165 tests. `test:e2e`: 8 Chromium tests. `test:webview2`: 3 real WebView2 tests including restart persistence.
- `test:rust`: 133 tests, including 9 `docs_attachments` tests for V11 migration, encrypted import, dedupe, reference counting, tamper rejection, shared-asset confinement, export cleanup, derivative encryption, and invalid sources.
- `test:rust:harness`: 140 tests.
- `tauri build --features custom-protocol,production --no-binary-patching`: production SHA256 `9C21CE8336AB219345271E86ED236111767E2ADE32F5E32D4ECEAB000FA6F02B`; installer SHA256 `EFE74416D5B89013A4E30DB565FFD0A744395EBEFE58EA0467649ABC4E419242` (3,788,704 bytes).
- `build:test-harness`: SHA256 `FE464CF67BBFBF36F9682B1E47BC1C13C638650560BD9F5A15DAF4DBC86ADEB8`.
- `verify:build-isolation`: 7 checks passed. `verify:production-boundary`: 8 gates passed. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exited 0. Older M1–M8 verification is recorded in git history through `752de55` and the evidence files.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
