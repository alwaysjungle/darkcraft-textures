# L37: Replacement face handedness

Area: Pipeline

## Problem
The root HANDOFF B9-3 correction records CA145 corbels facing into the walk when the legacy stored yaw was reused unchanged.

## Lesson
Matching dimensions and centre does not guarantee that a replacement has the same local exterior face.

## Fix
For CA145 use stored rot_z + 180 degrees, then check exterior corbels, walk and crest in the engine transform. Derive this per family; do not apply the CA145 correction globally.
