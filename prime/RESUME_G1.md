# RESUME round 3 (G1 app states, G2 launch; builder lane, 2026-11-06) - stopped at the call budget

(Replaces the round 1b note; that history is in NOTES.md "Game-engine round 1b".)

## Done (751e49c on `lane`)
- src/game.rs: game.json manifest (`--game <path>` or game.json next to the exe), Bevy States
  Boot > Title > Loading > InGame{Playing, Paused} + Editor (mirrors runtime::Session), bevy_ui
  title / loading / pause / settings / credits, title_cam orbit, real-readiness progress, fades.
- Game-boot gating: egui panels (`game::engine`), editor input (`game::live_input`),
  `runtime::editing` false, F4/F5/F9 and Enter-resume off, editor helpers always hidden.
- serve.rs: game.state, game.menu, game.wait_state; capture `now`; capture.sheet `files`.
- tools/gate.sh G5: game flow 8/8 calls, rc 0. docs/AGENT_API.md documents all of it.
- Proof sheet: D:/WorldPlanner_bench/r3/flow_sheet.png; script D:/WorldPlanner_bench/r3/proof_flow.sh.

## Gate r3 (D:/WorldPlanner_bench/r3/gate.txt): NOT mergeable until G4 is explained
- PASS G1 (37 warnings), G2 (hashes), G3 (+1.8 % mean, +0.1 % p99, -0.3 % RAM), G5.
- FAIL G4: every arch_* demo shot (arch_court 14.1 dB ... arch_ladder 53.9 dB, floor 60); all
  other shots pass. Same geometry and light counts (viewperf lines) but the foreground pieces are
  in shadow: D:/WorldPlanner_bench/r3/g4_court_vs_base.png (left r3, right g0c).
- Engine-boot code paths are meant to be unchanged (new systems run_if(game_boot); the new run
  conditions are true in an engine boot). Next steps, in order:
  1. `GATE_ONLY=4 tools/gate.sh r3` again: is the drop stable?
  2. Schedule topology: GamePlugin adds init_state, `sync_state.after(runtime::controls)` and a
     chained set in Update; this may flip ambiguous lighting/shadow systems in the arch demo.
     Test: add GamePlugin's Update systems only when `game::is_game()`.
  3. shots.rs drive stores WORLD_READY/NOT_READY before the `!on` return now. Test: keep the
     early return when `!game::is_game()`.
  4. tools/gate_one.sh bisects one shot quickly (NOTES round 1b).

## Pending
- serve.rs: `now` captures skip the serve start barrier (the cold --game-start loading frame was
  taken after loading had finished: sheet cell 6 shows play). Built, not yet proven: rerun
  proof_flow.sh.

## Round 3-fix investigation (builder, 2026-11-06) - G4 NOT fixed, stopped at the call budget
- Repro is exact and stable: `tools/gate_one.sh <tag> all arch_court` = 14.1086 dB on 7 runs (floor 90.1).
- NOT GamePlugin: a WP_BISECT build (init_state/sub_state, sync_state, menu chain, Startup setup and
  title_cam all removed from the schedule) still gives 14.1086. NOT shots.rs: ShotPlan is inserted at
  Startup, so `on` is true from the first Update and the moved early return is a no-op in --shots.
- What differs (log diff vs g0c/shots_fixed.log, timings and entity ids masked): the court's piece
  point lights ([512.8,39,537.2] x7, [547.5,34.8,495.5] ...) get EARLY entity ids in the lane (~589)
  but LATE ids in base (>1426, logged after all other lamps). So in base the arch court pieces were
  despawned and respawned after startup; in the lane they keep their first spawn. Also vista: lane
  ents 4508 vs 4500, meshes 2095 vs 2094 (+8 entities, +1 mesh from frame 1).
- Darkening = the pieces' baked sky term (arch spawn_now -> mesher::sky::shade_arch), not a light or
  shadow: base re-shaded/respawned them, the lane did not.
- Ruled out by test (both reverted, both still 14.1086): (a) dropping scene-build sky edits at
  PostStartup instead of stream_chunks' first-run `sky_seen` Local; (b) shots waiting for
  SkyRefresh/Streamer::sky_arch to drain (no "not ready" warnings: the queue is empty at shot time).
- Next: find WHO respawns the court pieces in base (arch::sky_refresh::refresh, a ruin/settle or
  levelimport path, or a despawn+spawn_now elsewhere): log entity count + respawn calls per frame in
  both builds for the first ~30 frames. The remaining engine-boot deltas are the run conditions
  (live_input reads Session on nav_input/read_wheel/grab_cursor/move_player; cam_follows reads
  State<AppState> on camera_follow) and whatever adds the +8 entities / +1 mesh.
- Not done: proof_flow.sh rerun (loading cell) and the start_map != title_map relaunch test.

## Round 3-fix-2 trace (builder, 2026-11-06) - G4 NOT fixed, stopped at the call budget
- Instrumentation: D:/WorldPlanner_bench/r3/trace_arch_full.patch (WP_TRACE_ARCH=1; Piece on_add/on_remove
  hooks with backtrace caller, sky edit/refresh queue, chunk load/unload near WP_TRACE_AT, CamRig/player per
  frame, dlights/cameras/shadow point lights on each view jump). Apply with `git apply -C1` (base needs -C1).
  Logs: D:/WorldPlanner_bench/r3/trace/{lane,base}_run.log and *_run2.log; arch_court lane 14.1086, base 92.5/88.9.
- RESPAWN HYPOTHESIS DISPROVEN. Both builds: the same 906 arch pieces spawn at f0 via spawn_cmd (same order,
  lane ids +6), ZERO piece despawns, ZERO sky_refresh pushes; the 87 scene-build sky edits are dropped at f0 in
  both. Camera (586.8,70.6,486.0) and player (525.3,38.7,527.1) identical and still for frames 0-120: no
  streaming-ring churn. Chunk-load differences are async jitter only.
- The "late id" lights at [512.8,39,537.2] etc. are hamlet-area lights (fog log order = query order), not the
  court. The chapter house (arch_court) is at (634,34,654).
- At the arch_court view (cam 635,39.2,628.7) both builds have identical lights: sun 130000 lux, shadows +
  contact shadows, cascades [10, 28.0, 78.5, 220]; fill dlight 0 lux; one camera; 4 shadow point lights (none
  visible); same viewperf counts. Lane has +7 entities there (5722 vs 5715), +6 before the arch pieces.
- What is dark: only objects within ~10 m of the camera (gate pillars, banner, fence, fountain); the facade
  beyond is identical (D:/WorldPlanner_bench/r3/trace/court_lane_base.png). That is sun cascade 0 (<10 m) or
  contact shadows, NOT baked sky shading.
- Next: (1) env toggle sun contact_shadows off in both -> does lane match base? (2) at the court view dump
  shadow casters within 30 m (Mesh3d without NotShadowCaster, ViewVisibility, GlobalTransform, component names)
  and diff lane/base; (3) name the +6 early entities (component names of index < 700 at f0). The fix then
  targets that occluder/pass; no sky-refresh change is warranted by the trace.
- Not done: proof_flow.sh rerun, start_map != title_map relaunch test, gate r3.

## Round 3-fix-3 hunk bisect (builder, 2026-11-06) - WIP
- Script: D:/WorldPlanner_bench/r3/hunkbisect.sh LABEL:SET (reverts hunks of `git diff -U0 4b1ef4a 751e49c --
  src/{main,runtime,serve,shots}.rs`, numbered 1-35 in D:/WorldPlanner_bench/r3/hunks/; 1, 15, 19 kept = defs).
  Results: D:/WorldPlanner_bench/r3/hunkbisect.txt. arch_court PSNR vs g0c (floor 90.08; base 88.9-92.5):
  - all (2-14,16-18,20-35) -> 92.70 | main (2-11) -> 87.66 | rest (12-35 minus defs) -> 14.11
- Culprit is in main.rs hunks 2-11. Next: {4,9} (GamePlugin + run_if chain) vs {5,6,7,8} (run_if input/egui).
  - p49 {4,9} -> 87.05 | in5to8 {5-8} -> 14.11 | h9 {9} -> 14.11 | title_cam line only -> 14.11 | camera_follow run_if only -> 14.11
- So hunk 4 (adding game::GamePlugin) is the culprit (9 only rides along: cam_follows needs State<AppState>).
  Next, inside GamePlugin::build (hunks/39-41 patch src/game.rs): gA drop sync_state+setup+chain systems,
  gB drop sync_state only, gC sync_state without .after(runtime::controls).
  - gA (no GamePlugin systems at all) -> 14.11 | gB (no sync_state) -> 14.11 | gC (sync_state w/o .after) -> 14.11
- So no GamePlugin SYSTEM matters; left: init_state::<AppState> + add_sub_state::<Play> + insert_resource(GameRt).
  Next: gD = only GameRt (no states; hunk 9 reverted), gE = plugin only spawns 6 empty entities (id-shift test).
  - gD (plugin inserts only GameRt, hunk 9 reverted) -> 14.11 | gE (plugin only spawns 6 empty entities) -> 14.11
- RESULT: culprit = hunk 4 (src/main.rs:210, `game::GamePlugin` added). Registering ANYTHING in an engine boot
  (states, GameRt alone, even 6 empty entities) shifts the early world ids and darkens objects < ~10 m from the
  arch_court camera; with nothing registered the shot matches base. FIX (src/game.rs): GamePlugin::build returns
  at once unless is_game(); cam_follows/title_cam take Option<Res<State<AppState>>>; game.menu refuses engine boots.
  Verified: arch_court 93.38 (floor 90.08); gate r3 all 5 PASS, 37 warnings; proof_flow rc 0, 35/35 calls, cold
  loading screen shown. OPEN: the renderer is still sensitive to early entity ids (latent; a future early
  entity in engine boots can re-trigger it) - find the id/order-dependent pass (light/shadow selection or an
  EntityHashMap iteration) in a later round.
