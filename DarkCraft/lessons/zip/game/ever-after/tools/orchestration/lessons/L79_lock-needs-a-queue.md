# L79: The lock had no queue, so the busiest lanes starved the rest

Area: Orchestration

## Problem
With four lanes, the pipeline lock (work/a1s_lock.py) let whoever happened to poll first take it. A lane that
released could re-take it at once, inside the 15 s poll window of everyone waiting. T2-MAT and T3-LIGHT traded it
back and forth. W1 (Sonnet lane 4) waited ~2.5 h over 8 acquire rounds and rendered 0 of 35 frames (1.1M tokens
spent). T2-MAT lost ~1 h, then ran out of budget before judging its proofs.

## Lesson
A shared lock with more than two users needs a queue. Losing a race repeatedly looks like normal waiting, so a
lane can starve without any error.

## Fix
work/a1s_lock.py is first-come-first-served (installed ~03:00Z, with the user's OK; old version in the orchestrator's
scratchpad). A waiting lane leaves a ticket with its first-wait time, refreshed every 5 s poll. A free lock goes to
the oldest fresh ticket. A ticket expires 90 s after its owner stops calling. `status` lists who is waiting. Same
commands as before. Builders: keep calling acquire while you wait; killing a waiting acquire and coming back later
loses your place.
