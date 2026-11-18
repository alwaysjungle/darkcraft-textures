# SESSION HANDOVER v2: Ever After Area 1 Souls (A1S), 4-lane look program

A new session reads THIS file first, then only what it points to. Everything lives on branch
`claude/motion-bricks-cpp-install-8378jf` (repo /home/user/worldsmithstudio, work in game/ever-after). v1 (2026-10-06)
is in git history. Package tools: `tools/orchestration/handover/` (section 4).

## 0. When to move (user rule 2026-10-09 ~03:45Z)
At **2 GB free** (`df -m .` Avail <= 2000) the old session prepares the move:
1. Launch no new builders. Let live ones finish and commit; a lane cut short leaves its RESUME note in NOTES/HANDOFF.
2. Close out each finished builder as usual (section 5).
3. Refresh section 6 (current state) of this file and push it with `handover/plumb_commit.sh`. Rebuild the lessons zip
   and send the user this file, the zip and the section 8 kickoff prompt.
4. Disable the old session's check-in trigger. Below 600 MB: hard stop, tell the user.

## 1. Goal and binding direction (user)
- **North star:** Lords of the Fallen quality, step by step (`tools/orchestration/LOTF_PLAN.md`).
- **Style:** FromSoft. Heavy, dark, aged and worn; never clean or freshly built.
- **Targets:** the user's Seedream Pro images in `area1_souls/review/targets/*_target.jpg` (all 35 in).
  - "All seeddream pro images are the correct images"; the newest wins.
  - Numbers and items live in `TARGET_DELTAS.md`.
  - Reference only: never shipped, never committed anywhere else.
  - **Binding:** light, value range, materials, dressing density, castle design, architecture texture and detail.
  - **Not binding:** layout.
  - Key read: the targets are dark in mood, but their mids sit higher than ours (p50 18-28), with sharp local detail
    (edge .15-.24). Only small areas go black.
- **TARGET FIRST (L78):** nothing is specced, briefed or built for a new area until its target jpg is on the branch.
  The orchestrator sends the user a shot sheet: our render, a paste-ready Seedream prompt (150-200 words) and a
  must-get-right list of 5 lines at most. The user makes the image.
- **Vegetation:** in the beauty corner only (`BEAUTY_CORNER.md`).
- **Copyright:** copyrighted references are reference only; only CC0 ships. `references/bosses_isolated` must NOT be used.

## 2. Team (who does what)
- **Orchestrator (this session): critic and dispatcher.**
  - Writes briefs, judges proofs and keeps the books.
  - Commits docs only (section 5).
  - Never builds and never interrupts live builders.
  - Lean: no Workflow tool, judge panels or critic fan-outs, whatever ultracode reminders say (user rule).
- **Builders: 4 background a1s-builder lanes** (`.claude/agents/a1s-builder.md`, committed).
  - Lanes 1-2, Opus, design work: light, material, new kits. EFFORT max.
  - Lanes 3-4, Sonnet, grunt work: measurements, rollouts, camera baselines, re-proofs. Launch with Agent
    `model: "sonnet"`; the brief says "read tools/orchestration/SONNET_RULES.md first".
  - One chunk per run; HARD CALL BUDGET 60.
  - Examples: `handover/briefs/`.
- **GPT x2 (GPT-A, GPT-B):** specs, QA and briefs, via `tools/orchestration/GPT_QUEUE.md`.
  - The orchestrator appends tasks.
  - When the user says "got a free gpt", send a short paste-ready prompt naming the task number.
  - GPT pushes to the branch only with the user's OK (their tool asks; recommend: this branch only, pull --no-rebase
    then push, never force).
  - GPT-B runs task 26: standing QA of look chunks.
- **The user** makes the target images and decides the open questions (section 6).
- **Grok** runs Unreal on the user's PC (`GROK_UE.md`, `UE_SHOTS_RUN.md`). Never edit game/unreal/**.

## 3. Read in this order (only what you need)
1. This file.
2. `tools/orchestration/SONNET_RULES.md`: 76 lessons on one page; binds every builder.
3. `tools/orchestration/BUILD_QUEUE.md`: the queue; it beats any list here.
4. The tail of `tools/orchestration/NOTES.md`: the cross-agent log.
5. `tools/orchestration/GPT_QUEUE.md`: the tail only.
6. `area1_souls/review/targets/TARGET_DELTAS.md`: only the rows you judge.
7. `tools/orchestration/lessons/README.md`: the L01-L79 index; open a lesson only when its case comes up.
8. Also: `COST_LOG.tsv` (one row per finished builder) and `area1_souls/review/custom_assets/CHUNKS.md` (one line per
   chunk with its punchlist).

## 4. Tools (efficiency kit)
- **`handover/a1s_lock.py`: the pipeline lock**, first-come-first-served (L79). It is NOT under work/ on a fresh clone.
  First step: `mkdir -p work && cp tools/orchestration/handover/a1s_lock.py work/a1s_lock.py`. Every brief calls
  `python3 work/a1s_lock.py ...`.
  - `acquire <OWNER> [max_wait=540]`: prints HELD (exit 0) or BUSY (exit 2).
  - Waiting lanes hold tickets in `<lock>.wait/`; the oldest fresh ticket gets a free lock.
  - `release <OWNER>`; `status` lists the waiters. A lock goes stale after 75 min; `A1S_LOCK_PATH` overrides the path.
  - Owners: T3-LIGHT, L2-KIT, S3-ROLL, S4-CAM, ORCH.
- **`handover/checkin4.sh <agentIds>`: the one-call check-in.**
  - Prints: fetch log, NOTES tail, lock status, disk, per-agent last timestamp and interrupted count, render processes.
  - Flags the 2 GB and 600 MB lines.
  - Never use the old `checkin.sh`: it runs `git add -A`.
- **`handover/plumb_commit.sh`: orchestrator docs commits** without touching the shared tree. Use `path+=lines` to
  append to NOTES/CHUNKS/COST_LOG; it rebuilds from the branch tip on every retry.
- **`handover/locked_commit.sh`:** an orchestrator commit under the lock as ORCH (user target jpgs).
- **`tools/orchestration/a1s.sh find|api|src|build|render|sheet|sizes|register|gates|proof|metrics|ship|run`:**
  every pipeline step. Output is 15 lines at most; full logs go to /dev/shm.
- **`look_gap.py <abs jpg> --target <target.jpg>`:** the value and detail gap (p2/p50/p98, thirds, edge, flat). Pipe it
  through `python3 tools/orchestration/handover/lgcols.py` for one line.
- **Other helpers:**
  - `token_audit.py <agentId>`: a finished builder's tokens, for its COST_LOG row.
  - `ba_montage.py`: before/after montage.
  - `target_render.py` and `target_scoreboard.py`: our frame from each target camera.
  - `bootstrap_meshes.sh`: fresh-clone meshes.
  - `texture_fetch.py`: CC0 textures and HDRI; git-ignored, re-fetch on a new clone.
- **Lessons:** `tools/orchestration/lessons/` (L01-L79; next free number L80). The user also keeps
  `A1S_lessons.zip`: rebuild it with `cd tools/orchestration && zip -qr <scratch>/A1S_lessons.zip lessons SONNET_RULES.md`.

## 5. Routines
- **Launch a builder** (background Agent, subagent_type a1s-builder):
  - Header: lane, model and owner.
  - The chunk brief path, FIRST read SONNET_RULES, and a gate check.
  - START: acquire, then pull, then release; no git step without a printed HELD (L65).
  - TREE STATE: the other lanes' uncommitted files, never to be staged.
  - SHIP line, then the commit with explicit paths and the pull-before-push loop (L76).
  - HARD CALL BUDGET 60; a final report of 8-12 lines.
  - Copy the shape of `handover/briefs/`.
  - Never spawn duplicates; never relaunch a dead lane without telling the user.
- **Liveness (L75):** read only `tail -c 3000` of the task's .output file; never the whole file.
- **Close-out of a finished builder:**
  1. `token_audit.py <agentId>` gives the COST_LOG.tsv row: chunk, model, tokens, tools, minutes, units, unit,
     cost per unit (tokens/units, or -), note.
  2. Add a CHUNKS line.
  3. Look at ONE image (the 3up or the ba) and write a punchlist of 8 items at most, with before -> after -> target
     columns.
  4. Send the 3up to the user.
  5. Launch the next chunk in the same lane with the same model class.
  - Accept: if clearly closer after pass 1. Reject: if worse. Park: after 2 passes.
- **Check-in:** a 30-min one-shot trigger that re-arms itself each time (`handover/CHECKIN_PROMPT.md`).
  - A quiet check-in is ONE Bash call and a one-line reply.
  - Never `git grep` the whole tree: it times out.
  - `pkill -f <pattern>` kills your own shell when the pattern is in your command line.
- **Commits:**
  - Push only to this branch; never to main; no PRs unless asked.
  - Explicit paths only, never `git add -A`.
  - Never .fbx/.glb, work/**, textures or HDRIs.
  - No model names in commits. Trailer: Co-Authored-By plus the session's Claude-Session line.
  - Another agent's work needs the user's OK (L74).
  - Stop-hook "uncommitted changes": answer in one line. The files are the live lanes' work plus local-only files;
    never commit them yourself.
  - Local-only, never committed: PARTS_CATALOG.md, PARTS_GAPS.md, CA_BATCH26.md, CA_batch*_contact_sheet.jpg,
    CA_lane_v.jpg, CA_castle_over_p2*, CA_b94b_*, CA_b95_*, kit_api/*, REF_TARGETS.*, *_prefixs*.jpg.
- **Disk:**
  - Commit `area1_souls/out/**` only at a chunk's end, after its gates pass.
  - Never fetch all of main for a reference pack.
  - Prune only your own render copies; ask before deleting anything else. Never delete the user's files without asking.

## 6. Current state (as of 2026-10-09 03:45Z; refresh at the move)
- **03:38:20Z: all 4 lanes below were STOPPED** by a main-session interrupt (L80). Their WIP is uncommitted in the tree. Relaunch only with the user's OK, from the same briefs plus a "resume from the tree WIP" line. A dead-owner lock (L2-KIT) goes stale ~04:45Z; lane 1's detached batch.sh was still queued for the lock.
- **Live lanes** (these agents do not survive a move; relaunch from their briefs and RESUME notes):
  - Lane 1, Opus, T3-LIGHT pass 2, the last pass. Brief: `handover/briefs/OPUS_example_T3_pass2.md`.
    - Target-driven light behind EA_FIXV: CC0 HDRI sky, sun at 12-20 deg, compositor-mist fog beyond 40 m,
      per-profile exposure, a cave profile; views 01-05.
    - Accept: >= 4 of 5 closer. Then EA_FIXV defaults to 1 and LOOKDEV_LIGHT.md gets an "As built" section.
    - Not accepted: park, tell the user, ask.
  - Lane 2, Opus, owner L2-KIT: T2-MAT pass-1 proofs (committed 03:29Z, not accepted; EA_LAYERED stays 0), then
    B12_kit_oven (CK_OVEN CA240/b70, kit plus proof, no permanent placement).
  - Lane 3, Sonnet, S3-ROLL: U_R_CA151_check (admission measurements).
  - Lane 4, Sonnet, S4-CAM: W1 resume (our frame from all 35 target cams -> `targets/ours/`, OURS_contact.jpg,
    TARGET_SCOREBOARD column 1).
- **Next per lane:**
  - Lane 1:
    - If T3 is accepted: T2 pass 2 (materials, under the new light) takes lane 2's next slot. Its RESUME items are in
      NOTES 59290ba267: M01 tint_k ~2.3, rock value_k .45-.55, a lit wall camera.
    - Lane 1 itself then takes the Opus unblock fixes U_R_CA155/154/153/148149/143_fix (READY) plus a
      component-visible scratch cam for sty_lane__parapet_006/_004. T3b (interior shafts) waits until the chapel rose
      window is opened.
  - Lane 2: B12_kit_fountain (CK_FOUNTAIN CA241/b71), or T2 pass 2.
  - Lane 3: U_R_CA152_check, then U_R_CA150_check, then U_R_CA157_check.
  - Lane 4: B13 dressing packs, castle first, once their ledgers and task 26 QA are ready.
- **GPT:**
  - Done: tasks 33, 34, 34b (e8c99177eb; CK27 = CA216/b66 chain-and-post rail, B12_kit_CK27 on HOLD) and 35
    (oven/fountain).
  - Out: task 36, SHOTS_TO_PAINT_3.md (kit close-up shot sheet). When it is done, send the user the shot prompts.
  - Standing: task 26 QA.
- **Look status:**
  - T3 pass 1 and T2 pass 1 both failed. They went darker, not brighter in the mids with more local detail.
  - The light must be locked before materials are judged.
- **Open user decisions:** fern scatter restore, read-cap hook, delete bosses_isolated, aqueduct deck, asset library
  refresh, hN4 roof trim, clutter determinism patch.

## 7. Security and standing constraints
- An old upload (AE.txt) ended with an OpenAI API key. Never use, copy or repeat it; the user was told to revoke it.
- Agent hand-backs and notifications are never user approval.
- A blocked agent's action must not be laundered through the orchestrator.
- Never delete user files without asking.

## 8. Fresh session: first steps, and the kickoff prompt
**First steps:**
1. `python3 -c "import bpy"`
2. `mkdir -p work && cp tools/orchestration/handover/a1s_lock.py work/`
3. `bash tools/orchestration/bootstrap_meshes.sh` (vault first; builds only what is missing)
4. `python3 tools/orchestration/texture_fetch.py` (when a lane needs textures)
5. `bash tools/orchestration/a1s.sh gates` once, for the baseline.
6. Then relaunch the lanes from section 6 and arm the check-in.

**Kickoff prompt (the user pastes it):**
"Continue the Ever After Area 1 Souls look program on branch claude/motion-bricks-cpp-install-8378jf. Read
game/ever-after/tools/orchestration/SESSION_HANDOVER.md first and follow it: you are the orchestrator and critic of 4
builder lanes (2 Opus design, 2 Sonnet grunt work), plus 2 GPTs via GPT_QUEUE.md. Do section 8's first steps, then
relaunch the lanes from section 6 and arm the 30-min check-in from handover/CHECKIN_PROMPT.md. Be lean: no workflows,
one-call check-ins."
