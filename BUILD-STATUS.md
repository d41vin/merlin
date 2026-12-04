# Merlin Build Status

## Now

- P4-M8 is implemented and verified. V25 generalizes the Phase 2 attachment model from
  project-only ownership to explicit `project`, `resource`, and `account` owners without a
  second attachment protocol. Existing project rows, document references, derivatives, and
  security events migrate unchanged.
- Resource and account attachments are private `MLATTCH1` payloads in the confined
  `resource-store/<resource-id>/attachments` store with same-directory staging, atomic
  publication, SHA-256 verification, and no plaintext fallback. Project attachments remain in
  the Project Store.
- `attachment_owner_references` are metadata links. An attachment can be referenced by multiple
  resource/account records without copying the payload; removing one reference leaves the
  payload and other references intact. Removing the last reference is blocked until attachment
  removal arrives in P4-M9. No ordinary attachment removal or trash is offered yet.
- Import requires the explicit redaction confirmation, reuses bounded local secret detection,
  refuses detected full secrets, and records content-free audit categories. Quarantine blocks
  preview, new references, export, and derivative paths; purge removes active managed copies only
  and never modifies external files. Export warns and cleans failed staging/partial output.
- Resource detail and inline account detail show a References/Attachments section with
  import, preview, export, shared-reference add/remove, quarantine, and active-copy purge. Copy
  does not claim attachment versions or attachment trash exist before P4-M9.

## Next

- Phase 4 P4-M9 — encrypted attachment revisions, attachment trash with a 30-day window,
  export cleanup, suspected-secret purge across every managed class, and purge integration.

## Blocked

- Manual Windows 11 acceptance remains pending, including packaged-installer smoke checks and
  real resource/account attachment import, export, quarantine, and purge workflows.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable locally.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1` with the documented
  temporary pnpm shim.

## Last verified

- 2026-12-05 — P4-M8 resource/account attachment storage and shared references.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0 (ESLint and both Clippy runs).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 48 files, 361 tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 341 tests (97 unit, 244
  integration), including 9 new `resource_attachments_db` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 344 tests (97
  unit, 247 integration).
- `powershell -NoProfile -File scripts/native.ps1 cargo test --locked --manifest-path
  src-tauri/Cargo.toml --test docs_attachments --test attachment_envelope
  --test attachment_sensitive_data` exit 0: 21 Phase 2 attachment regression tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings
  and 79 token-consuming production sources.
- `git diff --check` exit 0.
- Manual Windows 11 acceptance and hosted CI remain pending and are never inferred.
