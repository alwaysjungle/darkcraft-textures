# L31: GLB axis mismatch

Area: Pipeline

## Problem
The custom-assets HANDOFF Gotchas records castle GLBs importing with Y/Z swapped because their export used export_yup=False.

## Lesson
An export-axis mismatch corrupts both the preview and any clearance check that reads the exported mesh.

## Fix
Match the working village GLB export convention in ea_castle_kit.py and re-export affected GLBs from the Intact FBX, as done for the 95 local files. Recheck actual mesh orientation.
