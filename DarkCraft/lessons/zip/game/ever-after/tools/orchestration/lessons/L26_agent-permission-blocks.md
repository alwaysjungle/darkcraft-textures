# L26: Agent permission blocks

Area: Safety

## Problem
A builder's edit to a shared tool was blocked by a permission check.

## Lesson
A blocked agent must not route the same action through another agent.

## Fix
The builder reverts and works around it; the fix goes to a planner task or the user, never laundered through the orchestrator.
