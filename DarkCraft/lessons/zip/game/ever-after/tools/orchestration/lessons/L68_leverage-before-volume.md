# L68: Leverage before volume

Area: Orchestration

## Problem
A day of per-family geometry swaps (B9 chunks) removed copy-paste, but frames still read as tan blocks under flat
light (B9-13 before and after). Light was locked and the shared materials were untouched, so the biggest
contributors to the look never moved.

## Lesson
Rank work by how many pixels it changes. Light and shared material slots change every frame; one kit family changes
a few. Do the high-leverage layers first and prove them on one beauty corner before scaling.

## Fix
LOTF_PLAN.md: lane 1 moves to materials, light and the beauty corner; lane 2 does geometry silhouette-first;
look_gap.py scores every chunk against matched LotF reference sets.
