# Merlin Build Status

## Now

- P4-M9 is implemented and verified. V26 adds encrypted attachment revisions, a 30-day
  encrypted attachment trash, tracked export staging/completion metadata, and a complete
  purge inventory for resource/account attachments. Project attachments keep their Phase 2
  removal behavior and gain no versions or trash.
- Revisions use the D-080 `MLATTCH1` envelope with `attachment-revision:v1:<id>` contexts,
  are content-hash deduplicated per attachment, and retain the latest 30. Replacement and
  revision restore are explicit; autosave creates no revision. No plaintext revision exists.
- Trash keeps the encrypted payload and revisions for 30 days. Restore is refused after the
  window; purge is refused before it and remains explicit. No background polling deletes files.
- Export tracks a same-directory staging file and completed external copies. Failures remove
  plaintext staging, purge removes pending staging only, and completed external exports are
  reported and never modified or recalled.
- Suspected-secret quarantine blocks preview, export, new references, replacement, revision
  restore, and Trash restore. Purge removes active payload, derivatives, revisions, Trash
  entries, and pending export staging before one retry-safe transactional metadata finalization.
- Resource/account purge now uses the same attachment inventory. Shared references held outside
  the purge tree block permanent deletion instead of orphaning another record's payload.

## Next

- Phase 4 P4-M10 — resource launch actions and final readiness/access-route wiring.

## Blocked

- Manual Windows 11 acceptance remains pending: packaged-installer smoke checks and real
  resource/account attachment replace, revision restore, Trash, export, and purge workflows.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the documented shim.

## Last verified

- 2026-12-05 — P4-M9 attachment revisions, trash, export cleanup, and purge integration.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 48 files, 365 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 353 tests (99 unit,
  254 integration), including 10 new `attachment_versions_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 356 tests
  (99 unit, 257 integration).
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test docs_attachments --test attachment_envelope
  --test attachment_sensitive_data --test dpapi_aes_gcm --test credentials` exit 0: 25
  Phase 2 attachment regression tests.
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test docs_edit --test docs_conflicts --test docs_backup
  --test docs_trash --test docs_reconciliation --test docs_manifest --test docs_propagation`
  exit 0: 74 Phase 2 Docs regression tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast
  pairings and 79 token-consuming production sources.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
