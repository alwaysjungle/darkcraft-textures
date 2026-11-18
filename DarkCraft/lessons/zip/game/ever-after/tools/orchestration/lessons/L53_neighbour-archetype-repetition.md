# L53: Neighbour archetype repetition

Area: Look

## Problem
FIX-C replaced repeated house recipes; FIX-N separated the twin tower silhouettes into different crowns and heights.

## Lesson
Per-object randomness does not ensure useful variation between neighbouring landmarks.

## Fix
Use deterministic neighbour-aware assignment: FIX-C forbids the same archetype within 14.5 m or directly opposite. Vary structure, storeys, roofs and damage deliberately; assert the adjacency rule.
