# L25: Stale index and templates

Area: Tooling

## Problem
a1s.sh find missed the newest kits (CA154/155) and scaffold.py broke on the newest kit template.

## Lesson
Helper tools drift as soon as new families land.

## Fix
find auto-rebuilds its index from ea_*_kit.py; tools are re-tested against the newest kit; tool fixes go to a planner.
