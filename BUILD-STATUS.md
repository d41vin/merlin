# Merlin Build Status

Last updated: 2026-11-29

## Now

- P2-M1–P2-M8 are implemented, automatically verified, and pushed. The latest verified feature tip is `752de55` (P2-M8); the later `c88c7cb` status commit is also pushed.
- P2-M8 adds explicit deletion, tombstones, recoverable Trash, branch-context acknowledgement, and reconnect comparison (D-079). V10 adds metadata-only `deletion_tombstones` and `trash_entries`. A verified trash payload is durable before a tombstone/trash transaction removes the path metadata and active copies; divergent copies or a changed expected hash are refused. Restore writes both active copies without overwriting a differing file and advances the baseline only after verification; export writes a verified Project Store copy; purge requires explicit confirmation and verifies the payload. Branch changes require explicit acknowledgement and never recreate old-branch files. Reconnect comparison shows path, remote, Docs configuration, manifest count, last context, and backup state before opening an existing project. P2-M1–P2-M7 remain in place (D-071–D-078).
- P2-M9 is in progress. Its required versioned production attachment envelope is implemented and automatically verified (D-080); the feature commit is pending. The envelope is `MLATTCH1` format v1 with context-bound AAD, a per-payload random AES-256 key wrapped by current-user DPAPI, AES-256-GCM ciphertext, no plaintext fallback, and fail-closed DPAPI-unavailable behavior. Attachment storage, references, shared assets, V11, and the UI remain.
- Phase 1 M4 automated closure is complete; M4.2 is product-owner accepted. Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M8 remains pending and is not inferred.
- `origin/main` tip is `c88c7cb`. The M9 envelope feature commit is local until pushed; the push is recorded in the status follow-up. Hosted CI is unverified because `gh` is not installed.
- No uncommitted work is expected beyond the envelope slice being committed. Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands.

## Next

- **P2-M9 — Attachments and shared/private assets** (`docs/PHASE-2-PLAN.md` §P2-M9, `docs/DOCS-AND-VAULT.md` §10, `docs/SECURITY.md` §6). Next: V11 attachment/reference/derivative metadata, confined private import with envelope encryption and hash dedupe, shared `docs/assets/` references, safe preview, export warning, and reference-counted removal.

## Blocked

- No implementation blocker.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M8 is pending; it does not block implementation.
- Hosted CI for the pushed tip cannot be verified locally because GitHub CLI is not installed; it is unverified and not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`. The temporary process-scoped pnpm shim is recreated under `%TEMP%\opencode` when missing.

## Last verified

- 2026-11-29 — P2-M9 envelope slice verified on Windows 11 with the exact commands below. The feature commit is the latest local feature tip; push state is recorded in the follow-up status commit.
- `format:check` exit 0. `typecheck` exit 0. `lint:frontend`, `lint:rust`, and `lint:rust:harness` exit 0 with `--max-warnings=0` / `-D warnings`.
- `test:themes` 74 required/declared pairings, 1 theme, 47 production source files.
- `test:frontend` 27 files, 159 tests.
- `test:e2e` 8 Chromium tests.
- `test:webview2` 3 real WebView2 tests, including conflict resolution, Trash delete/restore, axe checks, and restart persistence.
- `test:rust` 124 tests. The new `attachment_envelope` suite covers round trip, context binding, wrong context, magic/version/length corruption, wrapped-key and ciphertext tampering, invalid contexts, and no plaintext fallback semantics. `docs_trash` contributes 12 tests; `docs_reconciliation` 9.
- `test:rust:harness` 127 tests.
- `tauri build --features custom-protocol,production --no-binary-patching` produced the release executable and NSIS installer, 3.57 MiB. Production SHA256 `21C493977CECF77FCD89D5F7C9F889CCD4F38CA031CB14170A0950F88B0062E1`; installer SHA256 `CAC7DC6EA55A87369271E3A4FF8D469E4E5B77E120E071FC6BB37CC0EABCE000` (3,740,055 bytes).
- `build:test-harness` SHA256 `455449E8B0724D358D64C55C6E3A558797AC4117C13EFBBF2FD4FED3B3C0413E`.
- `verify:build-isolation` passed 7 checks; `verify:production-boundary` passed 8 gates. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exit 0.
- Prior M8 slice verification before the envelope module: `test:rust` 120 tests, `test:rust:harness` 123 tests, production SHA256 `F197BC0B2757EE59556A19A0DE2B06654B0B053557848801A2846A89352D5E41`.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
- Older verification and exact historical evidence: git history through the P2-M8 feature and status commits, plus the evidence files above.
