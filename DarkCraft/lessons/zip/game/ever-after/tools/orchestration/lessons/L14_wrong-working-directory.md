# L14: Wrong working directory

Area: Orchestration

## Problem
A GPT could not find GPT_QUEUE.md because it looked from the repo root, not game/ever-after.

## Lesson
Monorepo paths must be absolute or the subdirectory must be stated.

## Fix
Every paste prompt names repo, branch AND dir game/ever-after; give the full repo path when in doubt.
