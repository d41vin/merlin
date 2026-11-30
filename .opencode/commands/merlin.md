---
description: Run Merlin roadmap work as the primary merlin agent
agent: merlin
---

Continue Merlin development from `BUILD-STATUS.md` as the primary `merlin` agent.

Read `AGENTS.md`, `BUILD-STATUS.md`, and the specifications relevant to the next unblocked slice. Work continuously through verified slices until the product owner says "wrap up". After each verified slice, follow `.opencode/commands/wrap-slice.md`, including the context check; then continue with the next slice. Do not run the end-of-run wrap procedure at a slice boundary.

Run `node scripts/session-status.mjs` after the slice closeout. If it reports `HANDOFF` or the context limit is unknown, stop and report rather than starting another slice.

Product-owner instructions for this run:

$ARGUMENTS
