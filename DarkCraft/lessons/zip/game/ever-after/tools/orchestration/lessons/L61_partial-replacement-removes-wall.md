# L61: Partial replacement removes wall

Area: Pipeline

## Problem
INT-1’s V11 pre-check rejected wood-house bays along the o09 route; dropping the whole legacy wall after a partial replacement would leave holes.

## Lesson
Clearance acceptance of some rows does not authorize removing all source geometry in their host.

## Fix
Keep the stand-in for any wall that loses a replacement bay, as INT-1 did. Drop the named legacy family only when the complete replacement row set passes, preserving unrelated parts and the route.
