# L44: View transform fallback

Area: Proofs

## Problem
FIX-P discovered that the “Filmic if in enum_items” check never matched in bpy 5.0, so proofs labelled Filmic had actually used Standard.

## Lesson
Declared colour-management intent is not evidence of the active renderer setting.

## Fix
Set the supported view transform explicitly and verify its active value. FIX-P recorded Standard; keep the verified transform and exposure fixed across BEFORE/AFTER.
