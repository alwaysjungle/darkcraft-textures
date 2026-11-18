# Process log

The orchestrator writes this log. The honesty judge audits it against the plan. Every number here comes from a script (`tools/tally.py`, `tools/check.py`, `tools/rulings.py`), never from memory.

## Round 0: style vote and first design

- **Vote:** six fresh agents, one per lane, each given only the bible, its own brief, the style library and six contact sheets of 64 photos (190 pieces). Each ranked three pieces, blind to the others. Borda tally (3/2/1): terrain_06-left 13 points, terrain_08-mid 11, walls_12-right 7, walls_15-mid 3, terrain_06-mid 1, rock_formations_03-mid 1. Winners: terrain_06-left and terrain_08-mid. Ballots: `rounds/round0/vote_S*.json`; tally: `rounds/round0/tally.txt`.
- **Token budget (user request):** the slice cap dropped from 5,500 to 2,500 words while the lanes were working (all six were told by message). The per-slice auditor agents were replaced by an automatic sheet-agreement check in `tools/check.py` (IDs, squares, map characters, route distances).
- **Design:** six fresh lane agents, one per slice. Each could read only the bible, STYLES.md, the two style photos, its own brief and its own slice file. Each ran `tools/check.py --slice` on its own file until it reached 0 FAIL.
- **Render step (user request, every loop):** before judging, each slice's `prompt` block is rendered with Higgsfield Nano Banana 2.1 (`nano_banana_2_1`, 2k, 16:9), with both style photos uploaded once as image references (`tools/higgs.json`). Renders are saved to `renders/roundN/Sx.jpg` and listed in PLAN.md section 0, and every judge views them. The Default environment now allows `upload.higgsfield.ai` and the image CDN host for this step (approved by the user).
