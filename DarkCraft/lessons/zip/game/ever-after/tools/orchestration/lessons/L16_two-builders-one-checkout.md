# L16: Two builders one checkout

Area: Orchestration

## Problem
Running a second Opus builder risked both editing placement/registry files and overwriting each other's exports and gate runs.

## Lesson
Kit geometry work is independent; placement, export, gates and commit are not.

## Fix
Pipeline lock work/a1s_lock.py: kit phase unlocked; one continuous locked span for shared edits, export, gates, proofs, commit, push; stale after 50 min.
