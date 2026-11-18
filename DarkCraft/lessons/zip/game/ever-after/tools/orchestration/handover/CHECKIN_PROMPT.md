# Check-in trigger prompt (template)

Arm it as a one-shot trigger into this session (create_trigger with run_once_at = now + 30 min). Each check-in re-arms
the next one: update_trigger with run_once_at and enabled true. Fill the <...> fields and refresh the LIVE and NEXT
lines whenever a lane changes.

---
A1S check-in. FOUR a1s-builder lanes share ONE checkout and the FIFO pipeline lock work/a1s_lock.py (L79).
- LIVE: lane 1 Opus = <chunk> (agent <id>, owner <OWNER>); lane 2 Opus = <...>; lane 3 Sonnet = <...>; lane 4 Sonnet = <...>.
- NEXT per lane: <from SESSION_HANDOVER section 6 / BUILD_QUEUE.md; BUILD_QUEUE beats this list>.
- GPT: <tasks out / standing>. When a shot-sheet task is DONE, send the user the paste-ready prompts.

QUIET CHECK-IN = ONE Bash call: `bash tools/orchestration/handover/checkin4.sh <4 agent ids>`. Then re-arm +30 min and
reply in one line.
- Never read whole .output files.
- Never `git grep` the whole tree.
- Dead lane: tell the user at once and ask before relaunching.

DISK (user rule): at <= 2000 MB avail, start the move (SESSION_HANDOVER section 0): no new launches, finish and close
out, refresh section 6, plumb-commit, send the user the handover, the lessons zip and the kickoff prompt. At <= 600 MB:
hard stop.

BUILDER FINISHED:
1. token_audit.py <id> -> COST_LOG row, plus a CHUNKS line (via handover/plumb_commit.sh, `path+=`).
2. View ONE image and write a punchlist of 8 items at most.
3. Accept if clearly closer, reject if worse, park after 2 passes.
4. Send the 3up to the user and launch the next chunk in the same lane with the same model class.

RULES:
- TARGET FIRST (L78).
- FromSoft: heavy, dark, aged and worn.
- Targets: binding = light, values, materials, dressing density, castle design, architecture detail; layout is NOT
  binding; reference only; vegetation in the beauty corner only.
- Never interrupt live agents; never spawn duplicates.
- The orchestrator commits docs only (L73), pulls before every push (L76), and needs the user's OK for another agent's
  work (L74).
- No workflows.
- Next lesson number: L80.

OPEN USER DECISIONS: <list>.
