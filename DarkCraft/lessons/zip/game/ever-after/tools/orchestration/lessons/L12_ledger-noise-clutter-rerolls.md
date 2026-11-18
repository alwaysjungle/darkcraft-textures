# L12: Ledger noise clutter rerolls

Area: Pipeline

## Problem
Every export showed ~375 clutter placement changes (CA019/CA104/CA113/CA122) that nobody made, hiding real regressions.

## Lesson
Non-deterministic scatter makes every diff noisy.

## Fix
Builders ignore the known re-rolls; a seeded (by box id) scatter patch is prepared for the orchestrator to apply between builders.
