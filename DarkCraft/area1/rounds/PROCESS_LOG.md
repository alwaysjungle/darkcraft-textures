# Process log

The orchestrator writes this log. The honesty judge audits it against the plan. Every number here comes from a script (`tools/tally.py`, `tools/check.py`, `tools/rulings.py`), never from memory.

## Round 0: style vote and first design

- **Vote:** six fresh agents, one per lane, each given only the bible, its own brief, the style library and six contact sheets of 64 photos (190 pieces). Each ranked three pieces, blind to the others. Borda tally (3/2/1): terrain_06-left 13 points, terrain_08-mid 11, walls_12-right 7, walls_15-mid 3, terrain_06-mid 1, rock_formations_03-mid 1. Winners: terrain_06-left and terrain_08-mid. Ballots: `rounds/round0/vote_S*.json`; tally: `rounds/round0/tally.txt`.
- **Token budget (user request):** the slice cap dropped from 5,500 to 2,500 words while the lanes were working (all six were told by message). The per-slice auditor agents were replaced by an automatic sheet-agreement check in `tools/check.py` (IDs, squares, map characters, route distances).
- **Design:** six fresh lane agents, one per slice. Each could read only the bible, STYLES.md, the two style photos, its own brief and its own slice file. Each ran `tools/check.py --slice` on its own file until it reached 0 FAIL.
- **Render step (user request, every loop):** before judging, each slice's `prompt` block is rendered with Higgsfield Nano Banana 2.1 (`nano_banana_2_1`, 2k, 16:9), with both style photos uploaded once as image references (`tools/higgs.json`). Renders are saved to `renders/roundN/Sx.jpg` and listed in PLAN.md section 0, and every judge views them. The Default environment now allows `upload.higgsfield.ai` and the image CDN host for this step (approved by the user).

## Round 1: first judging of the round 0 design

- **First judging was held back for a user change.** The plan merged and passed the checker (0 FAIL, 79 ok), and its six renders were made (kept in `renders/round0_design/`). Then the user sent their own enemy and boss figures, before any judge was launched. To keep judges from scoring enemies about to be replaced, the round's one focused change became the user's cast (`CAST.md`): fix F1.CAST in every lane (enemy types replaced by cast figures), F1.CAST-S6 (mini-boss matches the cast) and F1.CAST-S4 (main boss becomes the Guano-Belfry Carrion Lord). Fix files: `rounds/round1/fixes_S*.md`. After the lanes finish, the plan is re-checked, re-rendered and re-merged, and only then judged.
- **Fixes applied before this round:** the user's cast change only (no judge fixes yet; this is the first judging).
- **Hard-rule check on the pre-cast design:** `tools/check.py` gave 0 FAIL, 79 ok. Real numbers: PC1 -> PC2 walk 593 (rule >= 150), PC2 -> boss veil 35 (rule <= 45), PC1 -> mini-boss veil with shortcuts 122 (brief <= 130), PC1 -> lift bottom 24, PC2 -> lift top 75, area route length 1013, items 33, enemy types 17, enemy placements 55.
- **Renders of the pre-cast design:** six images, one per slice, from each slice's `prompt` block (Nano Banana 2.1, 2k, 16:9, both style photos as references; jobs in `rounds/round1/render_jobs.json`). The orchestrator removed grid codes and numbers from three prompts (S2 "square J12 at elevation +7", S3 "square R13, elevation +4", S6 "square T8, ground height 24") because an image model cannot draw them. No other words were changed.
- **Judges:** 16 brand-new agents, one per category, each given only the world paragraph and PLAN.md. None is reused. Then one brand-new honesty judge.
