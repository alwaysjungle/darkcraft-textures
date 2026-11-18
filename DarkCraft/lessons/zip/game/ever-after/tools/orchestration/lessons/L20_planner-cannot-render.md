# L20: Planner cannot render

Area: Planning

## Problem
GPT checkouts have no meshes (.glb is git-ignored, bootstrap takes hours), so planners cannot test render tools.

## Lesson
Do not make a planner rebuild the world to test one tool.

## Fix
Planner tools ship with --dry-run and unit tests, marked render-unverified; the next builder runs them for real first and fixes them in place.
