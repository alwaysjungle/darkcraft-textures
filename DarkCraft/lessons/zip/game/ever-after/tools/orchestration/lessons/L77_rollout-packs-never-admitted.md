# L77: Rollout packs were planned, never admitted

Area: Planning

## Problem
Two Sonnet rollout runs in a row (R_CA155, R_CA144) stopped at their gate check, correctly. Every remaining R_CA pack
carries an "Admission: BLOCKED until ..." line (an earlier fix chunk's acceptance, an origin measurement, a
face-occlusion check), and the ledgers mark no approved rows. The queue looked like hours of grunt work and held none.
The second run also hit a busy lock, gave up within 3 minutes and ran a lockless `git pull` (a fast-forward, harmless
this time, but a breach of L65).

## Lesson
A rollout pack isn't ready until its admission line is met and its ledger names approved rows. Read the admission
line before counting a pack as work. Waiting on the lock is free; a lockless git step is never allowed.

## Fix
GPT task 33 turns every blocker into a launchable brief (measurement/check = Sonnet, design fix = Opus) and BUILD_QUEUE
shows lane-3 rows only when admitted. SONNET_RULES section 2 now opens with: no git step without a printed HELD, even
after a long wait; if 4 waits fail, report BUSY and stop.
