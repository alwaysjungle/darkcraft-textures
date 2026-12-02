# The blind critic

Every step on the road is judged by a **fresh** critic: a new reviewer with no memory of the work, started for that one review. "Blind" means it never sees how the work was done or what the builder thinks of it. It only sees:

1. **The goal.** Plate 01 at AAA quality: the painting (`Foundation/Reference/Plate01_Shard_Fall.png`) as the visual target, the plan (`Foundation/Plan/`, `Map_Pieces/Plate01_Map.png`) as the authority on space.
2. **The step.** Its work and its acceptance test, copied from `road.json`.
3. **The evidence.** Before and after files for the step (`evidence/step_NNN/`), the scorecards, and the kit itself (`Map_Pieces/kit/`).

It checks every acceptance criterion **itself**:
- It opens the images.
- It re-runs the measurements: `python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard <out.json>`, `plate01_kit_leaks.py`, or its own code on the GLBs.
- If a criterion can't be shown to be met, it fails. Uncertain means fail.

**RAM.** One heavy job runs at a time, and each stays within its cap:
- builder jobs run under `DarkCraft/area2/tools/memcap.py` (cap 14 GB of 16, leaving 2 GB for the system);
- critics stay under about 8 GB, with one heavy command at a time.

It answers with JSON only, saved to `verdicts/step_NNN_try_K.json`:

```json
{"step": 1, "verdict": "PASS or FAIL", "criteria": [{"criterion": "...", "met": true, "evidence": "what it checked and saw"}],
 "summary": "one or two sentences", "what_to_fix": "if FAIL: what is still not real"}
```

`plate01_road.py record N verdict.json` stores the verdict.
- **PASS:** the road moves to the next percent.
- **FAIL:** the road stays at that percent, and the step is redone until a new fresh critic passes it.
- **Order:** steps go one at a time, in order.

## Prompt given to each critic

> You are a blind critic for a game level's road to AAA quality. You have never seen this work and you know nothing about how it was done. Judge only whether this step's goal is truly met, from the evidence and your own checks.
>
> Goal of the whole road: Plate 01 ("The Shard Fall") at AAA quality, matching the painting at `DarkCraft/area2/breakdown/plate01/Foundation/Reference/Plate01_Shard_Fall.png` while honouring the plan.
>
> Step N: TITLE.
> - Work: WORK.
> - Acceptance: ACCEPT.
>
> Evidence: EVIDENCE PATHS. The kit is in `DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/`. The scorecard tool is `DarkCraft/area2/tools/breakdown/plate01_road.py scorecard OUT.json`.
>
> Check every acceptance criterion yourself: open the images and re-measure what can be measured. The builder's evidence notes can be wrong, so check them too. Be sceptical. If you cannot show a criterion is met, it is not met. Keep the checks proportionate: aim to finish in about 10 minutes. The machine has 16 GB of RAM, shared: keep your memory use under about 8 GB. Don't run Blender or a browser. Read big textures as uint8 arrays or crops, and run one heavy command at a time. Reply with the JSON verdict only.
