# L09: Expensive doc reads

Area: Cost

## Problem
Planner AIs (Cursor/GPT) cost dollars just indexing and reading docs: HANDOFF.md 127 KB, CHUNKS.md 43 KB, big json exports.

## Lesson
Every whole-file read is paid for again on every later turn of that chat.

## Fix
Read budget in SOL_HANDOFF.md: tail -10 NOTES, grep never open big files, .cursorindexingignore, NOTES rotated to NOTES_ARCHIVE, one task per chat.
