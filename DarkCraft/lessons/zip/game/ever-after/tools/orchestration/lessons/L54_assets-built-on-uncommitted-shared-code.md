# L54: Assets built on uncommitted shared code

Area: Pipeline

## Problem
B7-2 and FIX-S1 built Lane-B assets against Lane-A’s uncommitted finish/stone code, leaving generated meshes tied to a moving dependency.

## Lesson
Updating shared source does not retroactively update already exported meshes.

## Fix
Rebuild dependent batches after the shared commit lands, then register and prove those artifacts. INT-1 rebuilt the Lane-B families on the final shared code before integration.
