# L13: Human middleman

Area: Orchestration

## Problem
The user had to relay a fresh task prompt to every planner AI that went idle.

## Lesson
A standing queue the planners read themselves removes the relay step.

## Fix
tools/orchestration/GPT_QUEUE.md: take top unclaimed task, CLAIM in NOTES, do it, push, DONE, repeat. One paste line for any free GPT.
