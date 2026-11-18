# L08: Container restart kills builder

Area: Orchestration

## Problem
A container restart killed B9-8 mid-run.

## Lesson
Uncommitted files in the tree survive a restart; running processes and agents do not.

## Fix
Resume the stopped builder with SendMessage to its agent id, telling it the WIP survived and to re-run its last step.
