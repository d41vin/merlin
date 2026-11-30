---
description: Run the Merlin roadmap autonomously under the overnight supervisor
agent: merlin-orchestrator
---

Start an overnight supervised run from `BUILD-STATUS.md`.

Read `AGENTS.md`, `BUILD-STATUS.md`, `docs/PHASE-3-PLAN.md`, and the active phase contract in `docs/IMPLEMENTATION-PLAN.md`. If `C:/Users/Win8.1/AppData/Local/Temp/opencode/merlin-overnight-handoff.md` exists, read it first and resume from its next slice.

Run one bounded `merlin-worker` at a time. Continue through verified slices and phases until the roadmap is complete or a stop condition in your agent instructions occurs. Do not ask the product owner for routine decisions and do not wait for checkpoint authorization.

Stop and report when a worker returns a blocker, a required input is missing, verification cannot run, Git state is unsafe, or your own context reaches the 60% handoff threshold or any compaction is recorded. In that case write the restart handoff to `C:/Users/Win8.1/AppData/Local/Temp/opencode/merlin-overnight-handoff.md` and stop.

Product-owner instructions for this run:

$ARGUMENTS
