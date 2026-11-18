# L46: Masked inner gate results

Area: Pipeline

## Problem
NOTES_ARCHIVE’s preflight found masked gate exits; the B9-2 refresh replaced the obsolete wrapper and required full gate return-code checks.

## Lesson
A wrapper’s exit status alone cannot establish that every validation stage passed.

## Fix
Run the direct a1s.sh steps and inspect fresh inner logs, return codes and counts. Interpret clearance rc 1 with its documented hit count and baseline, as B9-1/B9-2 did; never turn missing or failed stages into PASS.
