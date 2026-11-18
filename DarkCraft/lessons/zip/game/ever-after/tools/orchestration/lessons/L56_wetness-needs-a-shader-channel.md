# L56: Wetness needs a shader channel

Area: Look

## Problem
REF-3 notes that wet/ooze reads needed roughness while EA_MASK export was off; colour-only treatment could not carry that response.

## Lesson
A wet colour swatch and a wet material response are different signals.

## Fix
FIX-P encoded wetness in COLOR_0 alpha and used ground_wet/TS06 to drive roughness, albedo and normal strength. Verify the intended channel survives export and reaches the material; do not assume an unexported mask exists.
