# Merlin Build Status

Last updated: 2026-12-02

## Now

- P4-M4 is implemented and verified. V21 adds `api_keys` metadata: account, label, validated
  non-secret `merlin:credential:` reference, optional user-provided masked hint, created/updated,
  last-used, and archived timestamps. Raw keys never enter SQLite.
- `security/credentials.rs` now supports a production namespace alongside the unchanged preflight
  namespace. Strict canonical-v4 parsing, keyring/zeroize reads, and content-free error mapping are
  reused; no plaintext fallback exists.
- Commands: `api_key_create`, `api_key_update_label`, `api_key_archive`, `api_key_list`,
  `api_key_reveal`, `api_key_hide`, and `api_key_copy`. Lists/details never include secret material;
  copy uses the native clipboard and returns only success/failure; reveal memory is zeroized natively
  and cleared in the UI on hide, navigation, or unmount.
- Account detail shows multiple masked keys, archived state, labels, explicit reveal/hide, copy, and
  archive confirmation. Archived accounts hide active key actions without deleting metadata or
  Credential Manager entries. `last_used_at` stays unknown because Phase 4 has no reliable use signal.
- Synthetic-secret tests scan SQLite, WAL, history, error strings, and Markdown; a real Windows
  Credential Manager round trip uses synthetic values and cleans up. No provider check, automatic key
  test, login, or deletion path was added; permanent deletion remains P4-M7.
- P4-M1–P4-M3 behavior is preserved and migration-count assertions were advanced from V20 to V21.

## Next

Phase 4 P4-M5 — Models and descriptive associations.

## Blocked

- Manual Windows 11 acceptance is pending, including packaged-installer smoke checks, real application,
  terminal, folder, URL, credential, and launch-workflow checks.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-02 — P4-M4 API-key metadata and Windows Credential Manager integration.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (frontend ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 45 files, 331 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 295 tests (85 unit, 210
  integration), including 4 `resource_credentials_db` and 2 `credentials` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 298 tests.
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path src-tauri/Cargo.toml --test credentials` exit 0: 2 tests, including the real Windows Credential Manager round trip.
- `git diff --check` exit 0.
- The first harness run hit native `LNK1318` PDB errors with a 26.3 GiB artifact tree on a 5.6 GiB-free
  disk; `cargo clean` removed only reproducible artifacts and the rerun passed with no source change.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
