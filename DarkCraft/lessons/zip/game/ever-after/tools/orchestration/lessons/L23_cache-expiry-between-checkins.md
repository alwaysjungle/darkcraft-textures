# L23: Cache expiry between checkins

Area: Cost

## Problem
Long gaps between orchestrator turns let the prompt cache expire, making the next turn pay full price.

## Lesson
Cache reads cost about 0.1x; a warm cache is cheap.

## Fix
30-minute check-ins (one Bash call, re-arm, one-line reply); never more than about 55 min between turns.
