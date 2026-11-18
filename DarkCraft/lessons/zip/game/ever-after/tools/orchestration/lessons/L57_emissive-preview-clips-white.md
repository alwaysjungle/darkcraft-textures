# L57: Emissive preview clips white

Area: Proofs

## Problem
TB01 records lamp emissive strength 8 clipping to white under the Standard preview transform.

## Lesson
An emissive multiplier’s visible colour depends on the active display transform and exposure.

## Fix
TB01 used preview strength 2.2 while retaining the recorded export emission. Keep preview and export settings explicit and labelled; a preview-specific adjustment is not proof of engine lighting parity.
