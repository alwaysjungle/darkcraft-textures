# L48: Finish-added geometry changes bounds

Area: Pipeline

## Problem
NOTES_ARCHIVE records finish-added tufts extending geometry after the bounds returned by finish(), invalidating an exact cell contract.

## Lesson
Pre-finish dimensions do not establish the final exported envelope.

## Fix
The B9-3 and refreshed B9-2 briefs set tufts=0, cleared inherited finish overrides and required post-finish bounds checks. Verify final vertices, anchors and sockets for any strict-fit kit.
