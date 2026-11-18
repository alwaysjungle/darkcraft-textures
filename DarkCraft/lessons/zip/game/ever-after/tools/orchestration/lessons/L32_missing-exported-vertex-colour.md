# L32: Missing exported vertex colour

Area: Pipeline

## Problem
FIX-D2 traced near-black castle stone to missing COLOR_0: build_one had not selected the active/render colour attribute. Preview also expects the layer name Color.

## Lesson
A colour layer existing in Blender does not prove that it reached the GLB or the material that reads it.

## Fix
Set the active and render colour attribute before export_vertex_color=ACTIVE, keep the Color layer name consistent, rebuild affected assets and inspect the GLB for COLOR_0 before adjusting albedo.
