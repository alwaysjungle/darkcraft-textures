# L18: Planner reservation collisions

Area: Planning

## Problem
Two GPTs reserved the same CA ids / batch numbers for different briefs at the same time.

## Lesson
Concurrent planners need an explicit claim step, like builders.

## Fix
CLAIM line in NOTES before writing; recheck all prompts for CA/batch use; a collision means park, never guess.
