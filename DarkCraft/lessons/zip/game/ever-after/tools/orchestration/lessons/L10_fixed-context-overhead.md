# L10: Fixed context overhead

Area: Cost

## Problem
About 40% of each builder run was fixed overhead: a 46k base context loaded before any work.

## Lesson
The agent type you launch decides the floor cost of every call.

## Fix
Dedicated a1s-builder agent type (6k base context, Bash/Read/Edit/Write only): fixed share fell to about 7%.
