# L17: Stale local tools

Area: Orchestration

## Problem
Lane-2 builder B9-11 lacked proof_pair.py because the shared tree lagged the remote, so it wrote its own proof script.

## Lesson
Tools landed by planners are useless until the builder's tree has them.

## Fix
Builders pull under the lock as their first call (acquire, pull, release), so new tools and briefs are local.
