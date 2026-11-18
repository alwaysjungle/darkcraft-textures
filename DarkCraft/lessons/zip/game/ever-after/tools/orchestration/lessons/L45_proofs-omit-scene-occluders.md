# L45: Proofs omit scene occluders

Area: Proofs

## Problem
FIX-Q exposed cameras that had seen through omitted terrain; the old flat proof plane also misrepresented ground levels.

## Lesson
A kit-only render can conceal real occlusion and grounding failures.

## Fix
Draw NT terrain and AC061 floors by default, put the flat plane below the real terrain as a backstop, and load around the scene centre. Treat hide/clay views as diagnostics, not full-scene acceptance.
