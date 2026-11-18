# L72: Lock expired mid-span

Area: Orchestration

## Problem
R_CA157 held the pipeline lock through export, gates and renders. The lock's stale timer counted from acquisition
with no refresh, so after its limit the other lane broke it as stale, took it and re-exported with R_CA157's
uncommitted placement code in the shared tree. R_CA157 then hit its call budget with nothing committed.

## Lesson
A stale timeout without a heartbeat cannot tell a crashed holder from a slow one. Long locked spans (big rollouts,
renders) will outlive any fixed timeout.

## Fix
work/a1s_lock.py: same-owner `acquire` refreshes the lock age (heartbeat) and the stale limit is 75 min. Builder
prompts: call `a1s_lock.py acquire <owner>` before export and before renders. B9-16 was told the ca157 hunk is
accepted work to commit with its own; the orchestrator committed the R_CA157 proofs and ledger lines.
