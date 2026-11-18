# L80: Interrupting the orchestrator stopped every builder

Area: Orchestration

## Problem
2026-10-09 03:38:20Z. The user hit stop on the orchestrator's turn to fix a typo ("2 gm" -> "2 gb"). That stopped all
four background builders at the same second: T3-LIGHT pass 2, the B12 oven kit, U_R_CA151_check and W1. Their
in-flight tool calls were rejected, lane 2's oven render was killed mid glTF import, and the platform refused to
resume any of them ("stopped by the user and won't be resumed"). Left behind: a detached lane-1 batch still queued
for the lock, a lock held by a dead owner (L2-KIT) that blocks the queue until it goes stale (75 min), and
uncommitted WIP from all four lanes in the tree.

## Lesson
One interrupt of the main session is a stop for the whole team. The signs: every agent's tail shows "interrupted" at
the same timestamp, and SendMessage to them fails.

## Fix
- User: to correct a message while lanes run, send a second message; don't hit stop.
- Orchestrator: when the signs show up, tell the user at once. Relaunching needs the user's explicit OK.
- Each relaunch brief names the WIP left in the tree, so the new run resumes from it instead of redoing it, and says
  how to handle the dead owner's lock and any orphan detached jobs.
