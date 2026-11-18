#!/bin/bash
# Orchestrator commit UNDER THE LOCK as owner ORCH: for binaries the orchestrator adds itself (the user's target jpgs) and
# for files that already sit in the shared tree. Waits in the FIFO queue (L79), commits explicit paths only, runs the
# pull-before-push loop (L76), checks the commit is on the branch, releases only with no conflict left (L70).
#
#   bash tools/orchestration/handover/locked_commit.sh /abs/msg.txt path1 path2 ...   (paths relative to game/ever-after)
# msg.txt = subject, blank line, body, blank line, the session's trailer lines.
set -u
cd /home/user/worldsmithstudio/game/ever-after || exit 1
B=${BRANCH:-claude/motion-bricks-cpp-install-8378jf}; MSG=$1; shift
for t in $(seq 1 16); do python3 work/a1s_lock.py acquire ORCH 900 && break; done
python3 work/a1s_lock.py status | grep -q "HELD by ORCH" || { echo "NO LOCK"; exit 2; }
git add -- "$@" || { python3 work/a1s_lock.py release ORCH; echo "ADD FAILED"; exit 3; }
git commit -q -F "$MSG" -- "$@" || { python3 work/a1s_lock.py release ORCH; echo "COMMIT FAILED"; exit 4; }
C=$(git rev-parse HEAD); echo "commit ${C:0:10}"; git show --stat --format= HEAD | tail -4
for i in 1 2 3 4 5 6; do
  git pull -q --no-rebase origin $B || { echo "PULL FAILED"; git diff --name-only --diff-filter=U; git merge --abort 2>/dev/null; break; }
  git push -q origin HEAD:$B && break
  sleep 3
done
git fetch -q origin $B; git merge-base --is-ancestor $C FETCH_HEAD && echo "ON-BRANCH" || echo "NOT PUSHED"
[ -z "$(git diff --name-only --diff-filter=U)" ] && python3 work/a1s_lock.py release ORCH && echo released
