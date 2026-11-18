# L76: Push retries without a pull lose the race to GPT commits

Area: Orchestration

## Problem
Two GPT planners now push docs to the branch every minute or two. The orchestrator's target commit pulled once, then
retried the push 4 times with backoff (2-16 s). Every retry was rejected as non-fast-forward because a GPT commit
landed in between, and the script still exited 0, so the commit sat local-only until a check caught it.

## Lesson
On a busy branch a backoff retry is not enough: the tip moves between tries. A push loop must pull before every try,
and the script must fail loudly when it never pushed.

## Fix
Under the lock: `for i in 1..6: git pull --no-rebase origin <branch> || abort; git push origin HEAD:<branch> && break;
sleep 3`. Then check `git merge-base --is-ancestor <commit> origin/<branch>` and print PUSHED or NOT PUSHED.
Builders do the same at commit time.
