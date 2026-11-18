# L65: Lock wait fallthrough

Area: Orchestration

## Problem
B9-9b start-up lock loop would have run git pull WITHOUT the lock once its retries ran out; the builder had to kill it by hand.

## Lesson
A wait loop must never fall through to the protected action; running out of retries is a stop condition, not a go.

## Fix
Builder prompts: if acquire still exits 2 after 4 tries, report BUSY and stop that step; only run shared steps after an acquire that printed HELD.
