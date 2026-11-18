# L75: An interrupt stops the background builders silently

Area: Orchestration

## Problem
At 22:36Z the user interrupted the orchestrator's turn to say "don't save these yet". The same interrupt stopped both
background builders (T2-MAT and T3-LIGHT) mid-chunk. No completion notice arrives for an interrupted agent, so the
orchestrator kept reporting "both lanes live" for 75 minutes. T2-MAT's lock then went stale, and the agents can't be
resumed: the harness treats an interrupted agent as stopped by the user, and a relaunch needs the user's explicit ask.

## Lesson
"No notification yet" does not mean "still working". Lock age without a heartbeat and no new proof files were the
signs, and they were visible at every check-in.

## Fix
At every check-in, read the last timestamp of each live builder's transcript (tasks/<agentId>.output -> jsonl). If it is
more than 15 min old with no running render (pgrep), the builder is dead: tell the user at once and ask whether to
relaunch it. After the user interrupts a turn, check the builders before anything else.
