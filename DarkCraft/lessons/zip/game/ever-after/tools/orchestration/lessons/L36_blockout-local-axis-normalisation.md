# L36: Blockout local-axis normalisation

Area: Pipeline

## Problem
FIX-N recorded CA056 rows at sx=0.33 until N-S blockout boxes stored as [thickness,length] at yaw0 were normalised.

## Lesson
Stored dimensions and yaw must be interpreted together; world X/Y extents are not always the local run and thickness.

## Fix
Normalise the wall/run axes before counting bays or calculating scale, following wall_stack. Keep rotated LINEAR boxes in their own local frame and verify the resulting world endpoints.
