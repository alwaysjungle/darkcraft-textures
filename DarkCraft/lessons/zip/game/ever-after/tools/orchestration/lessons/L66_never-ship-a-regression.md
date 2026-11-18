# L66: Never ship a regression

Area: Review

## Problem
B9-13 failed its colour acceptance twice and stopped as told, but its placement rows stayed in the map: 11 tower corners became green striped pillars, worse than before.

## Lesson
Stopping a loop is not the same as backing out; a failed acceptance must leave the map no worse than BEFORE.

## Fix
Builder rule: if the AFTER proof is worse than the BEFORE, disable the chunk placement rows (flag / comment out the place call), re-export, gate and commit that; the kit stays for the fix chunk.
