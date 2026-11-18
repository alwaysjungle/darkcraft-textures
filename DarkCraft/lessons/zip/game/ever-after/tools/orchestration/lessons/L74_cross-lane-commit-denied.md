# L74: Cross-lane commit denied

Area: Orchestration

## Problem
B9-16 ran over its call budget and stopped with gated work uncommitted. The orchestrator asked the next builder
(lane 1) to commit lane 2's files. The permission classifier denied the staging ("Modify Shared Resources"): an
orchestrator note is not the user's approval to commit another agent's work. The lane-1 export then also stayed
uncommitted, because it contained output from that uncommitted code.

## Lesson
Each builder must commit its own gated work inside its own run. A commit carried over to another agent needs the
user's explicit OK, and until it lands every later export in the shared tree is tainted.

## Fix
Builder prompts: proofs by call 42, commit by call 48; if the budget runs short, commit the gated work with
placement off rather than leave it uncommitted. Carried-over commits go to the user for approval first.
