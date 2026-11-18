# L64: Duplicate helper shadows old API

Area: Tooling

## Problem
FIX-L found two incompatible hullbox definitions in ea_castle_kit.py; the later batch-8 function shadowed the castle helper and broke CA042-CA079 builds.

## Lesson
A module-level helper name is shared by every builder importing that module, including older batches.

## Fix
Rename the batch-specific helper and update its callers. The committed kit now has hullbox8 for batch 8 alongside the original hullbox signature; check both caller groups when adding shared helpers.
