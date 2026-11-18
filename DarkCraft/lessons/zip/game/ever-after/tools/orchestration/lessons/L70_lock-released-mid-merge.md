# L70: Lock released mid-merge

Area: Orchestration

## Problem
B9-4b's push hit a NOTES.md conflict and the lock was released while the shared checkout still had an unfinished
merge. Lane 2 (B9-13b) found it, had to resolve someone else's merge under its own lock, and lost time.

## Lesson
The lock protects the shared tree, so the tree must be clean before the lock is released. A conflict is still part
of the locked span.

## Fix
Builder prompt rule: before `a1s_lock.py release`, `git diff --name-only --diff-filter=U` must print nothing and
`git status` must show no merge or rebase in progress; resolve NOTES/CHUNKS conflicts by keeping both sides first.
