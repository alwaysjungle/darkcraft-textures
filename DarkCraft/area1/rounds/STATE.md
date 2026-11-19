# Loop state (for compaction; keep short)

- **Round 6 done** (attempt 2; attempt 1 is void, in `rounds/round6/void_attempt1/`).
  - Retired: 1, 2, 4, 5, 6, 7, 8, 10, 11, 13, 14. Open: 3, 9, 12, 15, 16.
  - Newly retired this round: 4 and 10. That is 2 or fewer, so **ruling 9 triggers: restart with new reference images.**
  - F6.01 (S6 secret reward), F6.02 (S5 belfry support) and F6.03 (S2 glow materials) are in `rounds/round6/fixes_all.json`. They are NOT routed, because the restart supersedes them.
- **Waiting on the user:**
  1. The new reference images (L78: target first).
  2. `/compact`.
  3. Haiku effort, high instead of max.
- **Rules:** `rounds/RUN_RULES.md`. **Cost:** `rounds/COST_LOG.md`. **Log:** `rounds/PROCESS_LOG.md`. **Branch:** `claude/nice-fermat-9rkanq`.
- **Commands:**
  - `merge.py`, `gen.py`, `check.py`, `rulings.py`, `reread_check.py`, `render.py`, `space_plan.py`, `spend_audit.py`, all in `tools/`.
  - Renders use the Higgsfield `nano_banana_2_1` model (16:9, 2k), with the reference media IDs from `render.py requests`.
- **Update (user ruling 13, round 6):** finish the map, no restart. Five Haiku fix agents are running: S2 F6.03, S3 R6.01, S4 F6.03, S5 F6.02 (with R6.02), and S6 F6.01 plus F6.03. When they land:
  - verify each with `reread_check` and `check`, then commit its slice by explicit path;
  - re-render the changed prompts against commit 4463823;
  - merge, then gate on 18 frames;
  - run the round-7 blind judge, then the fairness judge.
