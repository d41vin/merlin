# Merlin Build Status

Last updated: 2026-11-29

## Now

- P2-M1–P2-M6 are implemented, automatically verified, and pushed. The latest verified feature tip is `a6dfc2d` (P2-M6).
- P2-M6 extends the persisted sync-operation protocol for three-way repository/backup propagation, atomic new-file sync, transactional baseline finalization, restart recovery, and read-only conflict records (D-076). P2-M1–P2-M5 remain in place (D-071–D-075).
- Phase 1 M4 automated closure is complete; M4.2 is product-owner accepted. Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M6 remains pending and is not inferred.
- Branch `main` is synchronized with `origin/main` after this wrap commit; no commits ahead. Hosted CI is unverified locally because `gh` is not installed.
- No uncommitted work is expected. Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands.

## Next

- **P2-M7 — Conflict resolution and recovery surface** (`docs/PHASE-2-PLAN.md` §P2-M7, `docs/DOCS-AND-VAULT.md` §6/§8, `docs/SECURITY.md` §6). Reuse conflict records, revisions, and persisted recovery states.
- **P2-M8 — Deletion, tombstones, trash, branch and reconnect safety** (`docs/PHASE-2-PLAN.md` §P2-M8, `docs/DOCS-AND-VAULT.md` §7/§9).

## Blocked

- No implementation blocker.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M6 is pending; it does not block implementation.
- Hosted CI for the pushed tip cannot be verified locally because GitHub CLI is not installed; it is unverified and not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-29 — P2-M6 feature `a6dfc2d` and the wrap documentation were pushed to `origin/main`; local `main` is synchronized with `origin/main` and has no commits ahead. Hosted CI is unverified.
- `format:check`; `typecheck`; `lint:frontend`; `lint:rust`; `lint:rust:harness`; `git diff --check` all exit 0.
- `test:themes` 74 pairings, 1 theme, 44 production source files; `test:frontend` 26 files, 145 tests.
- `test:e2e` 8 Chromium tests; `test:webview2` 3 real WebView2 tests, including Git-backed propagation, backup finalization, and restart persistence.
- `test:rust` 97 tests; `test:rust:harness` 100 tests; includes 11 propagation integration tests and the existing sync/recovery suites.
- `tauri build` produced the release executable and NSIS installer, 3.51 MiB, production SHA256 `D10FF80327185E030C1A81B52C6EE9E72D3708BDBC1F9A336A54EFB35E0BE551`.
- `build:test-harness` produced SHA256 `FA711411F5BB7912ACF3DACB71E5C6A7235BE0AECF484FEBF9CE93E7BA6709D1`.
- `verify:build-isolation` passed 7 checks; `verify:production-boundary` passed 8 gates. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
- Older verification and exact historical evidence: git history through the P2-M6 feature tip and wrap documentation, plus the evidence files above.
