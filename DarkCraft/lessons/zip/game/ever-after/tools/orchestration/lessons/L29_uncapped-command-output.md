# L29: Uncapped command output

Area: Cost

## Problem
TOKEN_LESSONS records a single inspection printing 28k tokens; quiet build commands did not stop other commands from flooding the context.

## Lesson
Every printed line remains part of later calls, so output limits must apply to inspections as well as builds.

## Fix
Use a1s.sh for pipeline steps; send full logs to work/ or /dev/shm and print a bounded tail. Bound ad hoc inspection output at the source too.
