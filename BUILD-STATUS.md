# Merlin Build Status

Last updated: 2026-12-01

## Now

- P3-M6 adds append-only V17 `launch_actions`: project-scoped name, kind (`application` | `terminal` | `url` | `folder`), canonical executable, typed `arguments_json`, optional working directory, HTTPS URL, canonical folder, and timestamps. SQL enforces per-kind field exclusivity and array-shaped arguments; there is no command-string, environment, or secret column.
- Typed arguments are a serialized enum of literal strings or an explicit `repository_path` token. Literals are never interpolated, and a literal that looks like a token stays literal. Literals are bounded, control-free, and rejected when the existing local secret detector matches.
- Applications and terminals launch as direct `std::process::Command` processes with no shell; terminals use `CREATE_NEW_CONSOLE` via `creation_flags`. Denied hosts now also include `wt.exe`, `wsl.exe`, `bash.exe`, `conhost.exe`, and `openconsole.exe`; typed language runtimes such as `node.exe` remain allowed.
- URL and folder actions and the ChatGPT project URL open through an internal `SystemOpener` abstraction. Production Windows uses `ShellExecuteW` with the `open` verb; automated tests use a fake opener and fake process spawner and open nothing.
- Commands are `launch_actions_list`, `launch_action_create`, `launch_action_update`, `launch_action_delete`, `launch_action_execute`, and `project_open_chatgpt_url`. Missing configuration, unavailable repositories/executables/folders, and archived-project rejection are content-free.
- Project details now include a Launch actions section with kind-specific forms, literal/repository-token argument rows, a pre-execution confirmation, delete confirmation, load/empty/error states, repository-unavailable disabling, and archived read-only behavior. The ChatGPT URL form is disabled for archived projects; a stored URL can be opened externally when the project is not archived.
- Launching an application, terminal, URL, folder, or ChatGPT URL records no project activity and creates no fabricated work event.
- HEAD is the P3-M6 slice commit containing this file and is pushed to `origin/main` by normal fast-forward.
- Manual Windows 11 acceptance, real application/folder/URL/terminal launch smoke checks, hosted CI, WebView2 e2e, and packaged Windows build smoke checks remain pending and are never inferred.

## Next

- **P3-M7 — Workbench Docs and Resources integration** (`docs/PHASE-3-PLAN.md` §5).
- **P3-M8 — Phase 3 acceptance and closure** (`docs/PHASE-3-PLAN.md` §5).

## Blocked

- Real Windows application/folder/URL/terminal launch smoke checks are pending manual verification; automated tests use fakes by design.
- Manual Windows 11 acceptance is pending; it does not block implementation.
- Hosted CI for the pushed tip is unverified; GitHub CLI is unavailable.
- The machine-wide pnpm launcher is broken; use `scripts/native.ps1`.

## Last verified

- 2026-12-01 — P3-M6 implementation slice.
- `powershell -NoProfile -File scripts/native.ps1 pnpm format:check` exit 0: Prettier clean, `cargo fmt --check` clean.
- `powershell -NoProfile -File scripts/native.ps1 pnpm typecheck` exit 0.
- `powershell -NoProfile -File scripts/native.ps1 pnpm lint` exit 0: frontend ESLint, Rust Clippy, and harness Clippy with `-D warnings`.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:frontend` exit 0: 40 files, 279 tests, including 10 LaunchActionsSection tests, 2 launch-store tests, and 2 ChatGPT/archived ProjectsPage tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust` exit 0: 221 tests (41 unit + 180 integration), including 9 `launch_actions_db` and 5 `launch_validation` tests.
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:rust:harness` exit 0: 224 tests (41 unit + 183 integration).
- `powershell -NoProfile -File scripts/native.ps1 pnpm test:themes` exit 0: 74 contrast pairings, 1 theme, 63 production source files.
- `git diff --check` exit 0.
- WebView2 e2e, production packaging, real launch smoke checks, hosted CI, and manual Windows 11 acceptance were not run for this slice and remain pending.
