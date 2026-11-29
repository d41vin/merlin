# Merlin Build Status

Last updated: 2026-11-29

## Now

- P2-M1–P2-M8 are implemented and automatically verified. The P2-M8 feature slice is committed with this record; the exact feature SHA and push state are recorded below after the commit.
- P2-M8 adds explicit deletion, tombstones, recoverable Trash, branch-context acknowledgement, and reconnect comparison (D-079). V10 adds metadata-only `deletion_tombstones` and `trash_entries`. A verified trash payload is durable before a tombstone/trash transaction removes the path metadata and the active copies; divergent copies or a changed expected hash are refused. Active tombstones suppress reconciliation/propagation for that path. Restore writes both active copies without overwriting an existing differing file and advances the baseline only after verification; export writes a verified Project Store copy; purge requires explicit confirmation and verifies the payload. Branch context changes still pause propagation and now require explicit acknowledgement without recreating old-branch files. Reconnect comparison shows path, remote, Docs configuration, manifest count, last context, and backup state before opening an existing project. P2-M1–P2-M7 remain in place (D-071–D-078).
- Phase 1 M4 automated closure is complete; M4.2 is product-owner accepted. Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M8 remains pending and is not inferred.
- Branch `main` is synchronized with `origin/main` after the verified P2-M8 feature commit is pushed; the exact push state is recorded in the follow-up status commit. Hosted CI is unverified locally because `gh` is not installed.
- No uncommitted work is expected. Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands.

## Next

- **P2-M9 — Attachments and shared/private assets** (`docs/PHASE-2-PLAN.md` §P2-M9, `docs/DOCS-AND-VAULT.md` §10, `docs/SECURITY.md` §6). The versioned production attachment envelope and DPAPI-unavailable behavior still need a recorded decision before or with the slice; the security contract already forbids plaintext fallback.

## Blocked

- No implementation blocker.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M8 is pending; it does not block implementation.
- Hosted CI for the pushed tip cannot be verified locally because GitHub CLI is not installed; it is unverified and not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`. The temporary process-scoped pnpm shim is recreated under `%TEMP%\opencode` when missing.

## Last verified

- 2026-11-29 — P2-M8 feature slice verified on Windows 11 with the exact commands below. The feature commit is the latest local feature tip; push state is recorded in the follow-up status commit.
- `format:check` exit 0. `typecheck` exit 0. `lint:frontend`, `lint:rust`, and `lint:rust:harness` exit 0 with `--max-warnings=0` / `-D warnings`.
- `test:themes` 74 required/declared pairings, 1 theme, 47 production source files.
- `test:frontend` 27 files, 159 tests. Includes delete confirmation, Trash restore/export/purge confirmations, unavailable-payload disabling, branch-context confirmation, and reconnect comparison.
- `test:e2e` 8 Chromium tests.
- `test:webview2` 3 real WebView2 tests. The project registration test now resolves a conflict, deletes the restored document to Trash, checks both active copies are absent, restores it with no overwrite, verifies both files, runs axe on conflict and Trash surfaces, and sustains the result through restart.
- `test:rust` 120 tests. Includes 12 `docs_trash` integration tests (V9→V10, explicit delete durability, restart, restore, export, purge, divergence/expected-hash/path refusal, missing payload, no-overwrite restore, store-only, deleted repository) and 9 reconciliation tests including branch acknowledgement without old-branch resurrection.
- `test:rust:harness` 123 tests.
- `tauri build --features custom-protocol,production --no-binary-patching` produced the release executable and NSIS installer, 3.57 MiB. Production SHA256 `F197BC0B2757EE59556A19A0DE2B06654B0B053557848801A2846A89352D5E41`; installer SHA256 `57D95436F9B6A0D1D484D67C0B29C7894A00D3AB489F40D15C84DF2EDF5BD4E8` (3,738,394 bytes).
- `build:test-harness` produced SHA256 `455449E8B0724D358D64C55C6E3A558797AC4117C13EFBBF2FD4FED3B3C0413E`.
- `verify:build-isolation` passed 7 checks; `verify:production-boundary` passed 8 gates. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
- Older verification and exact historical evidence: git history through the P2-M7 feature tip and status commits, plus the evidence files above.
