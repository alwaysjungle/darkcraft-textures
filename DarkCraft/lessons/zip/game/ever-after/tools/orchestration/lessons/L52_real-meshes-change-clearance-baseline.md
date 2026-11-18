# L52: Real meshes change clearance baseline

Area: Pipeline

## Problem
FIX-L RESUME found 78 apparent new V11 hits when 394 box-only parts gained real meshes; the hits were existing non-CA debt.

## Lesson
Changing collision fidelity can expose old intersections without a new placement regression.

## Fix
Reconcile the exact hit keys against the old scene. FIX-L recorded the verified 68 keys once in kit_clearance_debt.json with the agreed baseline change; do not automatically raise a gate limit to absorb unknown hits.
