# L28: Kit rebuild overwrites notes

Area: Pipeline

## Problem
Rebuilding CA145 overwrote CA_BATCH15.md, losing the B9-3b colour-sample notes.

## Lesson
Generated files are not a place for hand-written notes.

## Fix
Re-add the samples section after any rebuild (noted in HANDOFF); keep hand notes in CHUNKS/HANDOFF instead.
