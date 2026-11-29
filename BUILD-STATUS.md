# Merlin Build Status

Last updated: 2026-11-29

## Now

- P2-M1–P2-M8 are complete, verified, committed, and pushed; the P2-M8 feature tip is `752de55`.
- P2-M9 is in progress: the versioned `MLATTCH1` DPAPI/AES-256-GCM attachment envelope is verified and pushed as `24d2b1c` (D-080); storage, references, shared assets, V11, and UI remain.
- Phase 1 M4 automated closure is complete. M4.2 is accepted; manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M8 is pending.
- This wrap commit is the only commit after `24d2b1c`; after it is pushed, `HEAD` and `origin/main` match with no commits ahead. Hosted CI is unverified because `gh` is not installed.
- The working tree is clean after the wrap commit. Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands.

## Next

- **P2-M9 — Attachments and shared/private assets** (`docs/PHASE-2-PLAN.md` §P2-M9, `docs/DOCS-AND-VAULT.md` §10, `docs/SECURITY.md` §6): V11 attachment/reference/derivative metadata, confined private import with envelope encryption and hash dedupe, shared `docs/assets/` references, safe preview, export warning, and reference-counted removal.
- **P2-M10 — Sensitive-data detection, redaction, quarantine, and purge** (`docs/PHASE-2-PLAN.md` §P2-M10, `docs/DOCS-AND-VAULT.md` §10, `docs/SECURITY.md` §6).
- **P2-M11 — Fault injection, restart, accessibility, and Phase 2 acceptance** (`docs/PHASE-2-PLAN.md` §P2-M11).

## Blocked

- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M8 is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified because GitHub CLI is not installed; it is not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-29 — P2-M9 envelope feature `24d2b1c` was pushed to `origin/main`; local gate results before the push follow. Hosted CI is unverified.
- `format:check`, `typecheck`, `lint:frontend`, `lint:rust`, and `lint:rust:harness` exited 0.
- `test:themes`: 74 pairings, 1 theme, 47 production source files.
- `test:frontend`: 27 files, 159 tests. `test:e2e`: 8 Chromium tests. `test:webview2`: 3 real WebView2 tests including conflict resolution, Trash delete/restore, axe checks, and restart persistence.
- `test:rust`: 124 tests, including 4 `attachment_envelope` tests for round trip, context binding, tampering, malformed lengths, and no plaintext fallback.
- `test:rust:harness`: 127 tests.
- `tauri build --features custom-protocol,production --no-binary-patching`: production SHA256 `21C493977CECF77FCD89D5F7C9F889CCD4F38CA031CB14170A0950F88B0062E1`; installer SHA256 `CAC7DC6EA55A87369271E3A4FF8D469E4E5B77E120E071FC6BB37CC0EABCE000` (3,740,055 bytes).
- `build:test-harness`: SHA256 `455449E8B0724D358D64C55C6E3A558797AC4117C13EFBBF2FD4FED3B3C0413E`.
- `verify:build-isolation`: 7 checks passed. `verify:production-boundary`: 8 gates passed. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exited 0. Older M1–M8 verification is recorded in git history through `752de55` and the evidence files.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
