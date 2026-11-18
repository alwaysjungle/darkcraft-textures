# L33: Export attributes break size cap

Area: Pipeline

## Problem
FIX-D2 restored COLOR_0 but pushed CA052_A to 3268 KB, above the 3072 KB mesh cap.

## Lesson
Required export attributes count against the file budget even when geometry is unchanged.

## Fix
The castle build_one fallback re-exported this flat-shaded GLB without normals, letting the importer rebuild them; size fell to 2573 KB. Preserve COLOR_0 and verify shading and every mesh file after the size fallback.
