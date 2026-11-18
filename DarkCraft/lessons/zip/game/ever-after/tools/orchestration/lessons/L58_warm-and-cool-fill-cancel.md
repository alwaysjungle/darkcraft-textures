# L58: Warm and cool fill cancel

Area: Look

## Problem
FIX-T traced grey shadows to cool sky fill mixing with warm lower-hemisphere bounce; more stone palette tuning did not resolve the lighting mixture.

## Lesson
If the light sources cancel each other’s colour, albedo changes alone will not restore the intended shadow family.

## Fix
FIX-U used one cool fill family for sky and ground bounce, then checked full and fill-only renders. Diagnose the light contribution before changing the asset palette.
