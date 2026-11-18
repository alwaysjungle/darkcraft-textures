# L07: Pgrep matches itself

Area: Tooling

## Problem
A wait loop using pgrep -f "work/b97/after_chain.sh" matched its own bash -c command line and ran to the 30-min timeout.

## Lesson
pgrep -f searches full command lines, including the one doing the searching.

## Fix
Use the bracket trick: pgrep -f "[w]ork/..." so the pattern never matches itself.
