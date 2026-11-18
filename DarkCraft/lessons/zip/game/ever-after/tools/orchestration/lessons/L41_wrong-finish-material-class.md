# L41: Wrong finish material class

Area: Look

## Problem
REF-3 found sacks/rags skipped by a MOSS_ path, rope receiving roof lichen and banners receiving stone finish; FIX-P added the CLOTH class.

## Lesson
A shared finish must dispatch by material meaning, or unrelated objects inherit the same decay rules.

## Fix
Route cloth and rope through CLOTH: fold AO, dirty hems and faded tops, without stone lichen/moss/warm clamp. FIX-S2 separated canvas, linen, hide and old iron into their own slots.
