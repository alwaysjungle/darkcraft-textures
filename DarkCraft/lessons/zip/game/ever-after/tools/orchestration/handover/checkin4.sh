#!/bin/bash
# One-call quiet check-in for the 4-lane setup (replaces the old checkin.sh, which ran `git add -A`: never use that one).
#   bash tools/orchestration/handover/checkin4.sh <agentId> [<agentId> ...]
# TASKS=<dir of this session's background-task .output files> (default: the newest /tmp/claude-0/*/*/tasks).
cd /home/user/worldsmithstudio/game/ever-after || exit 1
B=${BRANCH:-claude/motion-bricks-cpp-install-8378jf}
git fetch -q origin $B && git log --oneline -4 FETCH_HEAD | cut -c1-110
tail -5 tools/orchestration/NOTES.md | cut -c1-200
python3 work/a1s_lock.py status
AV=$(df -m . | awk 'NR==2{print $4}'); echo "disk avail ${AV} MB"
[ "$AV" -le 2000 ] && echo "DISK <= 2 GB: START THE SESSION MOVE (SESSION_HANDOVER.md section 0)"
[ "$AV" -le 600 ] && echo "DISK <= 600 MB: HARD STOP, tell the user"
T=${TASKS:-$(ls -td /tmp/claude-0/*/*/tasks 2>/dev/null | head -1)}
for a in "$@"; do t=$(tail -c 3000 $T/$a.output 2>/dev/null)
  echo "$a $(echo "$t" | grep -o '"timestamp":"[^"]*"' | tail -1) interrupted=$(echo "$t" | grep -c -i interrupted)"; done
pgrep -af '[b]lender|[p]ython3.*(proof|render)' | cut -c1-120
