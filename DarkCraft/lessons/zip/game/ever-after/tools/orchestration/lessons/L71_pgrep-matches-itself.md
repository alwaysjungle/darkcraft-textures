# L71: pgrep matches its own shell

Area: Tooling

## Problem
The content-milestone helper waited for other pushes with `while pgrep -f "git push"; do sleep ...; done`. The
pattern also matched the waiting shell's own command line, so the loop never exited and had to be killed.

## Lesson
`pgrep -f <pattern>` searches full command lines, including the shell that runs the check. A wait loop on a
pattern it contains itself waits forever.

## Fix
Bracket the first character (`pgrep -f "[g]it push"`) or match the process name (`pgrep -x git`,
`pgrep -f git-remote-https`). The A1S briefs already use `pgrep -f "[w]ork/..."` for render waits.
