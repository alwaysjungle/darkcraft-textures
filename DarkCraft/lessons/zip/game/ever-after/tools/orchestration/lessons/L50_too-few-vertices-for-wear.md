# L50: Too few vertices for wear

Area: Look

## Problem
FIX-B/FIX-O2 noted corner blooms and missing wear on four-vertex plaster panels; fine vertex-colour effects had too few samples.

## Lesson
Vertex colour can only represent detail supported by the mesh’s sampling density.

## Fix
FIX-P changed plaster_infill to at least an 8x8 grid with shallow coat loss. Match sampling to the intended wear scale; use the appropriate texture/mask channel when more geometry is not justified.
