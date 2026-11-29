# Merlin Build Status

Last updated: 2026-11-30

## Now

- Phase 2 is complete at the automated acceptance level (D-085): P2-M1–P2-M11 are implemented, verified, and pushed.
- P2-M11 corrective fixes: purge retryability (D-083), missing-repository recovery snapshot (D-084), and attachment contrast/WebView2 accessibility.
- The final fix commit is `f316ec0`; this acceptance commit follows it. After it is pushed, `HEAD` and `origin/main` match.
- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending. Hosted CI is unverified because `gh` is not installed.

## Next

- **Phase 3 — Projects and workbench** (`docs/IMPLEMENTATION-PLAN.md` Phase 3): project lifecycle, workbench panels, todos, milestones, activity, launch actions.
- Recheck hosted CI when GitHub CLI or another approved status source is available.

## Blocked

- Manual Windows 11 acceptance for M4.3–M4.6 and P2-M1–P2-M10 is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; it is not inferred.
- The machine-wide pnpm launcher is broken (`C:\Program Files\nodejs\node_modules\pnpm\pnpm.exe` missing); use `scripts/native.ps1`.

## Last verified

- 2026-11-30 — Phase 2 automated acceptance after `f316ec0`; hosted CI unverified.
- `format:check`, `typecheck`, `lint:frontend`, `lint:rust`, and `lint:rust:harness` exited 0.
- `test:themes`: 74 pairings, 1 theme, 48 production source files.
- `test:frontend`: 28 files, 167 tests; `test:e2e`: 8 Chromium tests; `test:webview2`: 3 real WebView2 tests.
- `test:rust`: 145 tests; `test:rust:harness`: 148 tests. The missing-file test proves a verified backup snapshot is stored once and deduplicated.
- `tauri build --features custom-protocol,production --no-binary-patching`: production `2EC08AE6FAA371C7DA10C7479FD218B227BA6EF157AB7B1809D9F81C20595A82`; installer `B58EC9D191D02A7EABF04A42D5E1654D69C2B06ACA6AB6AE6A744F514383EA5A` (3,806,516 bytes).
- `build:test-harness`: `E58E6006E07DBC41BC5D51F413D60EF0C6CECB3C1ED4D5E319AEB9D2B328D8E5`. `verify:build-isolation`: 7 checks; `verify:production-boundary`: 8 gates.
- Evidence: `test-results/build-isolation/evidence.json`, `test-results/production-boundary/evidence.json`. `git diff --check` exited 0.
- Older verification is in git history through `f2003d0` and the evidence files. Manual acceptance and hosted CI remain pending.
