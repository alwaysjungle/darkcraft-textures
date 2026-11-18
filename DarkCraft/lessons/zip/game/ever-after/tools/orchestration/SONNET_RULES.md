# SONNET_RULES: the 76 lessons, distilled for the grunt-work lanes (2026-10-09)

Who: lanes 3 and 4, Sonnet a1s-builders doing mechanical work (rollouts from a ledger, dressing packs, camera
baselines, re-proofs, disables). Opus lanes 1-2 do design (light, material, new kits). Your brief names one chunk; do
exactly that chunk. Repo root for every command: /home/user/worldsmithstudio/game/ever-after; branch
claude/motion-bricks-cpp-install-8378jf only; no PRs. Full lesson docs: tools/orchestration/lessons/ (cited as Lnn); you
should not need to open them.

## 1. Spend calls on building, not reading (L09-L11, L24, L29)
- Never cat or Read a whole kit, model, NOTES or CHUNKS file. Find code with `bash tools/orchestration/a1s.sh find|api|src`
  (<= 80 lines); `grep -m` and line windows only; never re-read what you already have.
- Every pipeline step goes through `tools/orchestration/a1s.sh` (<= 15 lines out, full log in /dev/shm); read logs with
  `tail -n 20` or `grep -m`. Pipe anything long through `| head -40`.
- Plan the whole edit, write it in ONE Edit or one patch script; chain independent shell steps in one Bash call.
- Two failed parses of anything = stop parsing; use the ledger/brief numbers or report it (L24).
- Images: Read only the final before|after (or 3-up) you must judge, plus <= 3 checks; never the same image twice.

## 2. The shared checkout and the lock (L15-L17, L65, L70, L72, L74, L76)
- FIRST RULE: no git pull, commit or push unless your last lock command printed HELD for your owner. Waiting is free;
  if 4 waits fail, report BUSY and stop. A lockless git step is never allowed, not even a fast-forward (L65, L77).
- A brief's "HOLD", "Admission: BLOCKED" or "DEPENDS" line not yet met = stop before any edit and report it (L77).
- Four lanes share ONE checkout and ONE lock: `python3 work/a1s_lock.py acquire|release|status <OWNER>`.
- First call: acquire (wait form `acquire <OWNER> 900`, up to 4 tries) -> must print HELD -> `git pull origin <branch>`
  -> release. No HELD = no pull, export, gates, commit or push (L65). If the pull aborts on others' files: never stash,
  move or discard them; release, report, stop.
- Re-acquire (heartbeat) right before every export and every render batch (stale after 75 min, L72).
- The lock is first-come-first-served (L79): a waiting lane holds a ticket; keep calling acquire (the wait form polls
  every 5 s and keeps your place; the ticket expires 90 s after your last call). Never kill a waiting acquire to retry
  later. `status` shows who is waiting.
- NEW for 4 lanes: edits to SHARED placement code or data (custom_arch_places.py, register_all.py, data/*.json, out/**)
  happen only while you hold the lock, and are committed or reverted before you release. Nobody else's export may
  ever see your half-done rows. Kit-only edits in your own new files may happen unlocked.
- Release between render batches when your next step is long; other lanes are waiting. Batches <= 30 min.
- Before release: `git diff --name-only --diff-filter=U` prints nothing; no merge/rebase in progress (L70). NOTES and
  CHUNKS conflicts: keep both sides.
- Push: under the lock, `for i in 1..6: git pull --no-rebase origin <branch> || abort; git push origin HEAD:<branch> &&
  break; sleep 3`, then `git merge-base --is-ancestor <sha> origin/<branch>` must succeed (L76). GPT pushes every minute.
- Commit explicit paths only, never `git add -A`; never .fbx/.glb, work/**, textures, other lanes' files, local-only
  files (PARTS_CATALOG.md, PARTS_GAPS.md, CA_BATCH26.md, CA_batch*_contact_sheet.jpg, CA_lane_v.jpg,
  CA_castle_over_p2.jpg, CA_b94b_*, CA_b95_*, kit_api/*, REF_TARGETS.*, *_prefixs*.jpg). No model names in commits.
- Lanes 1-2 own right now: area1_souls/models/render_views.py, render_env.py, art/tools/ea_blender.py,
  t2mat_proof.py, t3light_proof.py, t3light_sheet.py. Read them if you must; never edit, stage or revert them.

## 3. Pipeline correctness (L31-L38, L46, L52, L54, L55, L60, L61)
- Gates: validate 0 FAIL, V8 87/87, L01 54/54, DP00 0, clearance <= 125, misfit <= 227 (unless your brief says
  otherwise); every mesh <= 3072 KB with COLOR_0 + LOD1/2. Read fresh inner logs and return codes; a missing or failed
  stage is never PASS (L46). Never raise a gate limit to absorb unknown hits (L52).
- `export_delta.py "$BASE" --allow-part ... --allow-box ...` must show exactly the planned -N/+N and unrelated 0.
- Rollouts: use the ledger's exact transforms; keep origins, yaw and cell; normalise axes before counting bays (L36);
  never stretch an unsupported remainder into a bay (L60); a wall that loses its replacement keeps its stand-in (L61);
  scatter only on real support (L55). Keep every other family, host collision, route (2.4 m) and protected clutter row.
- Seeds are deterministic (crc32/SHA256 of box id etc. as the brief says); never random.
- The ~375 wall-foot clutter re-rolls (CA019/CA104/CA113/CA122) in export_delta are known noise (L12): ignore them.

## 4. Proofs (L02, L05, L44, L45, L47, L57, L59)
- BEFORE first, with the same camera, light, flags, samples and resolution as the AFTER; confirm the target is >= 30%
  visible in the BEFORE (visible_boxes.py); if hidden, park and report (L02).
- Walk-height cams 1.7 m, 4-6 m away, clear line of sight, <= 3 camera probes (L05). Full scene, not hide/clay (L45).
- Montage with ba_montage.py; 3-up before|after|target when the brief names a target.
- Render with the current default flags (EA_LAYERED and EA_FIXV unset) unless the brief says otherwise.

## 5. Look (the user's direction; L06, L53, L62, L63, L66)
- Targets: area1_souls/review/targets/*_target.jpg (the user's Seedream Pro images, reference only, never shipped).
  STYLE: FromSoft. Heavy, dark, aged and worn; never clean or freshly built. Layout stays ours.
- Banned: fine hatch, scribble cracks, stepped edges, sticker patches, UV smears, cell seams, fresh pink confetti.
- No two neighbours identical (L53); damage keeps the defining form (L62); ground patches must not read as mats (L63).
- If the AFTER is worse than the BEFORE: disable your placement rows (flag / comment out the place call), re-export,
  gate and commit that (L66). Never ship a regression.

## 6. Budget and stopping (L01, L21, L26, L74, L75)
- HARD CALL BUDGET 60: proofs by call 42, commit by call 48; at 55-60 write a <= 10-line "<CHUNK> RESUME" note in
  HANDOFF.md (game/ever-after/HANDOFF.md), commit it, and end with "RESUME NEEDED". Short of budget: commit the gated work with
  placement off rather than leave it uncommitted (L74).
- Accept after pass 1 if clearly better; log leftovers as backlog lines; never polish (L21).
- A blocked permission or a tool bug: work around it or report it; never ask anyone to run it for you (L26).
- A background job that ends "[killed]" was a parent-session interrupt, not your bug: re-run it once.
- Do NOT run token_audit or write COST_LOG; the orchestrator does. Don't edit game/unreal/**.
- Final reply <= 8 lines: what shipped (sha), gates, before -> after proof paths, counts, deviations, RESUME items.
