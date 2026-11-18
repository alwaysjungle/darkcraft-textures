# L49: Fixing the wrong asset

Area: Review

## Problem
FIX-D traced a supposed curtain-wall defect to a tower stand-in; B8-2d traced chapel orange specks to the shared M01 tile texture.

## Lesson
Identify the emitted part and the channel producing an artifact before choosing the file to edit.

## Fix
Trace the visible instance to its mesh, material and texture. The chapel fix used texpack.py --despeck M01 on the source tile, preserving larger stains and tile seams instead of rebuilding unrelated kit geometry.
