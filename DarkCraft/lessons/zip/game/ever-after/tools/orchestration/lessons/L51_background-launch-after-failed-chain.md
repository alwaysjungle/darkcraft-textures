# L51: Background launch after failed chain

Area: Tooling

## Problem
FIX-T records a run_slot batch starting after a failed ls ... && chain because a semicolon still executed the launch.

## Lesson
A semicolon does not carry an earlier command’s success condition to the next launch.

## Fix
Keep dependent launches inside the success path. If a batch has already started, identify and stop that process by PID before relaunching, as the HANDOFF directs.
