# L55: Scatter without ground support

Area: Pipeline

## Problem
FIX-V traced floating cliff sky bits to an NT15 scatter grid on a landing box extending 3.5 m beyond the cliff over the lake.

## Lesson
A host-box footprint does not prove that each scattered instance has ground underneath it.

## Fix
Trace the emitted scatter to its producer and check real support. FIX-V dropped the offending landing grid through fixv_scree; FIX-L also skipped spill fans beyond ground edges and placed them on actual ground.
