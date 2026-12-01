---
description: End-of-run wrap — finish the current slice, tighten docs, clean reproducible artifacts, and stop
agent: merlin
---

Run the end-of-run wrap. This is the last slice for this session or overnight run. Do not use this procedure at an ordinary slice boundary; use `.opencode/commands/wrap-slice.md` instead.

## 1. Current work

- Finish and verify the current slice only. Commit it with the planned conventional message.
- Push the verified slice to `origin/main` with a normal fast-forward. If the remote advanced or the branch diverged, stop and report. Record the pushed SHA; report hosted CI as pending unless its result is known.
- If the slice cannot be completed safely, stop at a clean point, report exactly what is uncommitted, and do not fake verification.
- Do not start the next slice or any later slice.

If `BUILD-STATUS.md` `Now` names an in-progress milestone, "current slice" means finishing that milestone's remaining acceptance and verification work. Do not wrap with a milestone left halfway unless a genuine blocker prevents it. If blocked, state the exact remaining work and leave the milestone explicitly in progress.

"Next slice" means the next milestone after the current one, not the next task inside the current milestone.

## 2. BUILD-STATUS.md

- Rewrite it to exactly four sections: `Now`, `Next`, `Blocked`, `Last verified`.
- Keep it under 60 lines.
- `Now`: current state only, at most 5 bullets. Collapse completed slices to one line each; do not repeat their full scope.
- `Next`: the next 1-3 slices with exact plan references.
- `Blocked`: only active blockers.
- `Last verified`: only the most recent slice, at most 12 bullets. Collapse older verification to one line and point to git history and evidence files.
- Do not append a new historical log; replace the previous one.
- Keep the `HEAD`, remote, and commits-ahead summary accurate.
- Confirm every milestone status line and `BUILD-STATUS.md` section matches reality. Do not mark a milestone complete while any acceptance criterion is unverified or undocumented.

## 3. Operational docs consistency

- Check `README.md` only if setup or commands changed.
- Update plan status lines in `docs/PHASE-*.md` and `docs/IMPLEMENTATION-PLAN.md` only where stale; do not rewrite scope.
- Add material decisions to `docs/DECISIONS.md` as new rows; mark superseded decisions; do not rewrite history.
- Do not modify `PRD.md`, `UX-SPEC.md`, `ARCHITECTURE.md`, `DATA-MODEL.md`, `DOCS-AND-VAULT.md`, `SECURITY.md`, `UI-STACK.md`, `DESIGN-SYSTEM.md`, or `design-tokens.md` unless a verified contradiction requires it. Report before changing any of them.
- Do not add new process documents.

## 4. Artifact cleanup

- Measure free space and the size of `src-tauri/target`, `dist`, `dist-harness`, `playwright-report`, `coverage`, and `test-results`.
- Recursive delete commands are denied by repository policy. Use `cargo clean -n` to preview and `cargo clean --profile <profile>` or `cargo clean -p <package>` to remove Rust artifacts when space is needed and a rebuild is acceptable.
- `dist/`, `dist-harness/`, `playwright-report/`, and `coverage/` are small. Delete them only with an allowed command; otherwise report their size and leave them in place.
- Preserve source, fixtures, SQLite databases, user data, `test-results/**/evidence.json`, `.tools` Cargo registry/cache, and acceptance evidence.
- Never use `git clean`, `git reset`, or delete untracked source.
- Report what was deleted and how much space was freed.

## 5. Report

Report the commit SHA, pending manual checks, the next slice, and the disk result. Then stop.
