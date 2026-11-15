#!/bin/bash
# tools/heavy.sh <command...>: run a HEAVY job (cargo build, tools/gate.sh, bench, worldplanner.exe runs,
# big renders) under ONE PC-wide lock, so only one heavy job runs at a time across every lane and agent.
# This PC crashed (2026-11-06) with two lanes building at once. Light work (editing, git, grep) needs no lock.
# FIFO: each waiter holds a ticket in heavy.queue/ (named by start time); only the oldest live ticket may take
# the lock, so a queued job is never starved by later arrivals. A waiter refreshes its ticket every 10 s; a
# ticket untouched for 2 min (dead waiter) is dropped. Waits up to HEAVY_WAIT_MIN minutes (default 120);
# a lock older than 150 min is stale and is broken.
# Re-entrant: inside a held lock (HEAVY_HELD=1, e.g. gate.sh under heavy.sh) it just runs the command.
# Prints "HEAVY: queued <n> ahead", "HEAVY: run ..." when it starts, and "HEAVY: done rc=N" last.
# AGENTS: start heavy jobs with the Bash tool's run_in_background and END YOUR TURN; you are woken when it exits.
# Never poll the lock or the queue.
LOCK=D:/WorldPlanner_bench/heavy.lock.d
Q=D:/WorldPlanner_bench/heavy.queue
# R1 clean track. `heavy.sh --track <label>` (inside a held job, no lock of its own): tools/track.ps1 samples
# the PC for 10 s (CPU outside this job's process tree, GPU utilisation minus ours, compute apps' GPU memory);
# while it is LOADED (outside CPU > 20 % or GPU > 15 %) it retries every 30 s for TRACK_WAIT_MIN (10) minutes,
# then gives up. One line: "TRACK <label> CLEAN|NOISY ... | culprits: <name>#<pid> cpu N% gpu N% "<cmd>"",
# exit 0 clean, 1 NOISY. It only reads: never stops or touches another process (the user's own Blender
# renders share this PC). HEAVY_TRACK=1 heavy.sh <cmd>: the same wait once the lock is held; WP_TRACK=CLEAN|NOISY
# and WP_TRACK_LINE are exported to <cmd>.
track() {
  local label=$1 t0 line ps1 root=${HEAVY_ROOT:-$(cat /proc/$$/winpid 2>/dev/null || echo 0)}
  ps1=$(cygpath -w "$(cd "$(dirname "$0")" && pwd)/track.ps1"); t0=$(date +%s)
  while :; do
    line=$(powershell -NoProfile -ExecutionPolicy Bypass -File "$ps1" -Root "$root" 2>/dev/null | tr -d '\r' | grep '^TRACK ' | tail -1)
    case $line in
      "TRACK CLEAN"*) echo "TRACK $label CLEAN${line#TRACK CLEAN}"; return 0 ;;
      "") echo "TRACK $label UNKNOWN: track.ps1 printed nothing"; return 0 ;;
    esac
    if [ $(( $(date +%s) - t0 )) -ge $(( ${TRACK_WAIT_MIN:-10} * 60 )) ]; then
      echo "TRACK $label NOISY after $(( ($(date +%s) - t0) / 60 )) min${line#TRACK LOADED}"; return 1
    fi
    sleep 30
  done
}
if [ "${1:-}" = --track ]; then track "${2:-run}"; exit $?; fi
if [ "${HEAVY_HELD:-0}" = 1 ]; then exec "$@"; fi
mkdir -p "$Q"
T="$Q/$(date +%s%N)_$$"
printf '%s | %s | %s\n' "$(date +%H:%M)" "$(pwd)" "$*" > "$T"
trap 'rm -f "$T"' EXIT
max=$(( ${HEAVY_WAIT_MIN:-120} * 6 ))
for i in $(seq 1 "$max"); do
  touch "$T"
  find "$Q" -type f -mmin +2 -delete 2>/dev/null
  head=$(ls "$Q" 2>/dev/null | sort | head -1)
  if [ "$Q/$head" = "$T" ] && mkdir "$LOCK" 2>/dev/null; then
    printf '%s | %s | %s | %s\n' "$$" "$(date +%H:%M)" "$(pwd)" "$*" > "$LOCK/owner"; break
  fi
  if [ -n "$(find "$LOCK" -maxdepth 0 -mmin +150 2>/dev/null)" ]; then
    echo "HEAVY: breaking a stale lock ($(cat "$LOCK/owner" 2>/dev/null))"; rm -rf "$LOCK"; continue
  fi
  [ "$i" = 1 ] && echo "HEAVY: queued, $(ls "$Q" | sort | grep -n "$(basename "$T")" | cut -d: -f1) in line; running: $(cat "$LOCK/owner" 2>/dev/null)"
  sleep 10
done
grep -q "^$$ " "$LOCK/owner" 2>/dev/null || { echo "HEAVY: STOP, no lock after ${HEAVY_WAIT_MIN:-120} min"; exit 3; }
rm -f "$T"
trap 'rm -rf "$LOCK"' EXIT
export HEAVY_HELD=1 HEAVY_ROOT=$(cat /proc/$$/winpid 2>/dev/null || echo 0)
echo "HEAVY: run $(date +%H:%M) $*"
if [ "${HEAVY_TRACK:-0}" = 1 ]; then
  WP_TRACK_LINE=$(track job) && WP_TRACK=CLEAN || WP_TRACK=NOISY
  export WP_TRACK WP_TRACK_LINE; echo "$WP_TRACK_LINE"
fi
"$@"; rc=$?
echo "HEAVY: done rc=$rc $(date +%H:%M)"
exit $rc
