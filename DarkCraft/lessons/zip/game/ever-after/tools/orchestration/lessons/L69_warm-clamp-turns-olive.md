# L69: Warm clamp turns tan to olive

Area: Look

## Problem
B9-13 corner quoins rendered green/olive against tan walls. Two passes blamed the detail code. The cause was
ca_stone.clamp_warm (FIX-L): it caps R/B at RB_MAX 1.10 and pushes the lost red into green and blue, so a warm slot
base (0.62,0.43,0.27) comes out olive. Moving to another slot does not help: every slot goes through the same clamp.

## Lesson
When a colour comes out wrong, trace the whole colour chain (slot base x vertex colour x clamp x light) before
editing the asset. A global clamp can rotate hue, not just limit it.

## Fix
Use a near-neutral slot base and let the vertex colour carry warmth inside the cap, then measure the render patch
against the in-frame neighbour (same camera). B9-13 parked (CA_B913=0); B9-13c carries the colour fix.
