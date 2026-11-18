# L01: Builder call overshoot

Area: Builders

## Problem
B8-2d ran to 102 tool calls (2.22M) chasing polish; every extra call re-reads the whole context.

## Lesson
Cost grows with calls x context, so an unbounded agent is the most expensive thing in the system.

## Fix
HARD CALL BUDGET 55 in every builder prompt: proofs before call 50, RESUME note in HANDOFF at 55, then stop.
