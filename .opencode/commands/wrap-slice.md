---
description: Close out the current verified slice and continue the run
agent: merlin
---

Close out the current slice only. This is not the end of the run.

## 1. Finish and verify

- Finish the current slice's remaining acceptance work. Do not start the next slice.
- Run the required verification with the real commands in `AGENTS.md`. Report exact commands, exit codes, test counts, and any skipped checks.
- If the slice cannot be completed safely, stop at a clean point and report what is uncommitted. Do not fake or weaken verification.

## 2. BUILD-STATUS.md

- Rewrite it to exactly four sections: `Now`, `Next`, `Blocked`, `Last verified`.
- Keep it under 60 lines. `Now` is current state only; `Next` names the next 1-3 slices; `Blocked` lists only active blockers; `Last verified` covers the slice just completed.
- Keep `HEAD`, remote, and commits-ahead summary accurate.

## 3. Commit and push

- Stage explicit paths only; never use `git add -A`.
- Commit with a conventional message.
- Push to `origin/main` with a normal fast-forward. If the remote advanced or the branch diverged, stop and report; do not rebase or force.
- Record the commit and pushed SHA.

## 4. Context check

Run:

```powershell
node scripts/session-status.mjs
```

Continue only when the printed verdict says `-> CONTINUE`. `-> HANDOFF` or `MERLIN CONTEXT: UNKNOWN` means the 60% threshold, a compaction, or an unknown limit requires a handoff: leave the tree clean, report the context result, and stop. A helper `ERROR` line or unreadable output is an error; stop and report. The shell tool may normalize nonzero exit codes, so use the printed verdict rather than the numeric code alone.

## 5. Report

Report the commit SHA, pushed SHA, verification evidence, context result, and the next slice. Continue working immediately unless the context check or a genuine stop condition requires a handoff.
