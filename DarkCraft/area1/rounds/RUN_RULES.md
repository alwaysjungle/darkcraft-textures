# Run rules: the A1S lessons applied to the DarkCraft loop (from round 6)

These are the user's A1S lessons (L01-L86), cut down to what fits this loop. The lock, Blender/UE pipeline and GPT-queue lessons don't apply here (L12-L20, L31-L65, L70-L79, L82, L86).

## 1. Measure cost by price, not by tokens processed (L22, L30, L84)
- `python3 tools/spend_audit.py [--since <ISO time>]` prices every call: fresh input 1x, cache write 1.25x (5 min) or 2x (1 h), cache read 0.1x, output 5x. These weights compare calls within one model; Haiku costs less per token than the session model.
- After each round, add one row to `rounds/COST_LOG.md` covering the coordinator, the judges and the builders.
- Session to round 6 (price-equivalent, each within its own model): judges, auditors and the early design lanes 78.9M (output 45%); Haiku builders 38.4M (output 56%, mostly max-effort thinking); coordinator 27.8M (73% cache reads).
- My first audit in chat counted tokens processed, which made the coordinator look like the biggest spender. By price it is the smallest of the three (L30).

## 2. Coordinator context (L23, L29, L81, L84)
1. **Compact at about 150k.** The coordinator can't compact itself, so it asks the user for `/compact`. Before asking, it updates `rounds/STATE.md`, so the summary can stay short and the next context starts small.
2. **One call per quiet wake.** When a builder finishes and others are still running, use one Bash call that verifies it (reread_check, check, diff stat) and commits its slice by explicit path, then reply in one line. Write all PROCESS_LOG entries in one call when the last builder lands.
3. **Commit explicit paths only, never `git add -A` while agents edit** (L73, L74). Commit 652129e swept up S2's in-progress edits this way.
4. **Renders:**
   - Submit, do the other setup work (merge, prompts, check), then poll.
   - Poll at most 3 times per batch.
   - Larger batches go to one Haiku render agent with a short brief (submit, poll, fetch, contact sheet).
5. **Short replies.** Output costs 5x, so user replies stay short. Never paste the same long text into both a file and chat.
6. **Bound every inspection** with head, tail, cut or grep (L29).
7. **Dependent steps stay in one success path** (L51). In round 6, `git mv ... || mv ...` half-ran.
8. **Push, then check it landed:** `git merge-base --is-ancestor HEAD origin/<branch>` (L76).
9. **Gate before judging:** after `merge.py`, grep PLAN.md for `renders/roundN/S*_*.jpg` and require 18 frames. The round-6 void came from skipping this.
10. **After a user interrupt, check every live agent first** (L75, L80): read the last timestamp of its transcript and check whether its output file exists. To correct a message while agents run, the user can send a second message instead of pressing stop.

## 3. Builders (L01, L09, L10, L11, L29, L66, L83, L84, L85)
- **Limits:** a call budget of 70, and no tool output over about 8k tokens (both already in the briefs).
- **Lean brief (L11, L83).** The coordinator greps each fix's spot and puts the line numbers in the brief. The builder reads only its slice and the bible sections the fix names; STYLES.md and CAST.md only when the fix touches looks or enemies. No searching.
- **Effort.** At max effort, output is 53-56% of builder cost. Running at high effort needs the user's OK, because it changes ruling 5.
- **Base context (L10).** A lean builder agent type (Read, Edit, Bash and Grep only) would cut the fixed context of every call. This is proposed, not done.
- **Unchanged:** the final full reread (checked by `reread_check.py`), never shipping a regression (L66), and model first (L85).
- **Re-check dependents.** A builder that changes a hazard, enemy or number re-checks every item, secret or tell that depends on it. F4.05 cut S6.H04, which left S6.I02 with nothing to act on.

## 4. Judges (L09, L84)
- **Scoped judge copy.** Judges read only the sheets their open categories need, plus the frames. Fewer open categories means a smaller read. This needs a `merge.py --scope` option, still to be written.
- **The pattern stays:** one blind judge, then one fairness judge per round.

## 5. Planning (L21, L24, L53, L68, L78)
- **Target first (L78).** A restart under ruling 9 begins with the user's new reference images on the branch. Nothing is re-specced before they are there.
- **Two failed passes means a new approach (L21, L24).** A repeat RED gets a concept-change brief, not another tweak. The S5 belfry support has failed five rounds and S6.I02 three.
- **Neighbour repetition (L53).** After swapping a prop or mechanic, grep every slice for the same prop. The S2 and S5 knotted ropes were missed this way.
- **Leverage first (L68).** Route fixes that change a shared rule or many frames before single-slice tweaks.
