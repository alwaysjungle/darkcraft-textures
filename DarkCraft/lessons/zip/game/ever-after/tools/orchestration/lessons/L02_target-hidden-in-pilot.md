# L02: Target hidden in pilot

Area: Proofs

## Problem
B9-4 placed its pilot behind arch frames; the after render looked identical to the before, so the whole run was wasted.

## Lesson
A change nobody can see is not progress; check visibility before building, not after.

## Fix
Confirm the target in the BEFORE render (visible_boxes.py); require >=30% of the target visible; if hidden, park and report.
