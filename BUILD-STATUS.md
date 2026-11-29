# Merlin Build Status

Last updated: 2026-11-29

## Now

- P2-M1–P2-M7 are implemented and automatically verified. The P2-M7 feature slice is committed with this record; the exact feature SHA and push state are recorded below after the commit.
- P2-M7 adds the conflict-resolution and recovery surface (D-077) plus the internal-auxiliary scan exclusion (D-078). V9 adds content-free conflict resolution metadata. Typed keep-repository, keep-backup, save-both, and resolved-content actions are expected-hash and HEAD/branch context gated, checkpoint both sides before writes, reuse the persisted sync-operation protocol for validated replacement/creation, and advance the baseline only after verification. Save-both preserves the backup version as a new sibling document without overwriting either original. The recovery surface lists persisted incomplete operations with preserved snapshot/staging indicators, retries safe recovery, and discards only a revalidated unused prepared record. P2-M1–P2-M6 remain in place (D-071–D-076).
- Phase 1 M4 automated closure is complete; M4.2 is product-owner accepted. Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M7 remains pending and is not inferred.
- Branch `main` is synchronized with `origin/main` after the verified P2-M7 feature commit is pushed; the exact push state is recorded in the follow-up status commit. Hosted CI is unverified locally because `gh` is not installed.
- No uncommitted work is expected. Use `powershell -NoProfile -File scripts/native.ps1 <command>` for native and verification commands.

## Next

- **P2-M8 — Deletion, tombstones, trash, branch and reconnect safety** (`docs/PHASE-2-PLAN.md` §P2-M8, `docs/DOCS-AND-VAULT.md` §7/§9). Reuse conflict records, revisions, trash/recovery states, and the persisted operation protocol.

## Blocked

- No implementation blocker.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M7 is pending; it does not block implementation.
- Hosted CI for the pushed tip cannot be verified locally because GitHub CLI is not installed; it is unverified and not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-29 — P2-M7 feature slice verified on Windows 11 with the exact commands below. The feature commit is the latest local feature tip; push state is recorded in the follow-up status commit.
- `format:check` exit 0. `typecheck` exit 0. `lint:frontend`, `lint:rust`, and `lint:rust:harness` exit 0 with `--max-warnings=0` / `-D warnings`.
- `test:themes` 74 required/declared pairings, 1 theme, 46 production source files.
- `test:frontend` 27 files, 154 tests. Includes conflict review, all four action confirmations, stale/unavailable states, recovery panel, and focus restoration.
- `test:e2e` 8 Chromium tests.
- `test:webview2` 3 real WebView2 tests. The project registration test now creates a divergent conflict, reviews both versions, resolves by keeping the backup version, verifies both files and an empty open-conflict list, runs axe on the conflict surface, and sustains the result through restart.
- `test:rust` 107 tests. Includes 12 new `docs_conflicts` integration tests (V8→V9, all four actions, changed-side/stale-hash/context invalidation, missing-side restore, audit rows, recovery list/discard/retry).
- `test:rust:harness` 110 tests. A first run during this slice had three transient `docs_propagation` failures; isolated and full immediate reruns passed, and the recorded result is the passing full run.
- `tauri build --features custom-protocol,production --no-binary-patching` produced the release executable and NSIS installer, 3.53 MiB. Production SHA256 `78C2B4050B014E34DAC7944EF9DB8470C15C5BEA4FA02F9C0EC698D5E13D5EE6`; installer SHA256 `FCAFDB39548BB7BE9060F77D630299DAD6F67D0036FBD3FB114A08AE7BACA251`.
- `build:test-harness` produced SHA256 `17122D8075764DABD536B09C33C7BCB203F448A0F8DAAE3D4DECC2BA91483974`.
- `verify:build-isolation` passed 7 checks; `verify:production-boundary` passed 8 gates. Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending; neither is inferred.
- Older verification and exact historical evidence: git history through the P2-M6 feature tip and wrap documentation, plus the evidence files above.
