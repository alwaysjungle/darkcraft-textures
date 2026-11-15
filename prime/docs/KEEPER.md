# Engine Keeper ledger

The Engine Keeper is a standing role (user, 2026-11-06): "have an agent always polishing the engine by
optimizing it so it doesnt crash or lag, or use infinite ram like unreal ... it also hunts bugs always".
It works in rounds (K1, K2, ...); the lead reviews and merges each round. Priorities: 1 bugs and crashes,
2 crash safety, 3 memory budgets (RAM must plateau), 4 lag. G2 (golden hashes) and G4 (look) never move.

## Tools
- `tools/keeper_run.sh <tag> <check...>` runs the checks under `tools/heavy.sh`. Output goes to
  `D:/WorldPlanner_bench/<tag>/<check>/`, plus one line per check in `keeper.txt`.
  - `crash`: `WP_TEST_PANIC=90` must write a crash report, and the next launch must notice it.
  - `fuzz[:N]`: N random valid and edge-case API calls on the platform editor. Every call must be
    answered, and nothing may panic.
  - `soak[:MIN]`, `esoak[:MIN]`, `gsoak[:MIN]`: random teleports (play mode on the mountain, the editor
    on the mountain, the game boot). Each samples `engine.status.mem` per step and VRAM every 60 s, and
    records `WP_BENCH` frames for hitches.
  - `KEEPER_CAP_MB` (8192) quits the exe past that working set. `KEEPER_WARM_S` (120) and
    `KEEPER_MAX_GROWTH` (3 %) set the plateau test.
- `tools/keeper_drive.py` is the JSON-RPC driver (soak and fuzz). It talks to `--serve` directly.
- `tools/keeper_hitch.py frames.csv [skip_s]` prints p50, p99, max and the hitches over 33 ms. For the
  hitch frames it gives the mean main-thread timers next to the all-frame mean.
- `engine.status` now holds `mem`: `{pid, ws_mb, peak_ws_mb, private_mb, peak_private_mb, meshes,
  images, std_mats, entities}`. `engine.ping` holds `git`.
- `keeper_run.sh <tag> tport` (real clock: 13 editor-camera jumps on the mountain, `scripts/keeper_teleport.wps`) and
  `bench` (the G3 mountain bench) run with `WP_HITCH` and its probe; `KEEPER_ENV="WP_UPLOAD_KV=0 WP_DESPAWN_N=400"` for A/B.
  `keeper_hitch.py --log exe.log` gives the mean split of the HITCH lines.
- HITCH lines (K3 probe, `bench::HitchProbe`, only with WP_HITCH): `desp` (entities despawned), `main pre/upd/post`
  (First..Update, Update, PostUpdate), `gap` (last log to First: extract + render-thread wait), `extract`, and the
  render thread's `assets` (prepare assets/meshes), `spec`, `queue`, `prep`, `graph`.
- Real-clock knobs (streaming.rs; the capture clock never uses them): `WP_UPLOAD_KV` (120 = 120k chunk vertices
  uploaded a frame, nearest first, `0` off), `WP_DESPAWN_N` (100 unloaded entities a frame; capture clock 400).
- K4: `game[:MIN]` (3) boots `--game games/gym/game.json --serve` on the REAL clock (`WP_SERVE_CLOCK=real`,
  serve.rs/script.rs; unset = the capture clock as before) and drives title > new game > runs, jumps, falls below the
  y -20 kill plane (a life, then the respawn) and a reload (pause > quit_title > new_game) every 45 s: p99, frames over
  33 ms, RAM, VRAM, respawn and load times, census diff of the first and last load (`game_census.txt`). `gvsync` is the
  same with vsync on. `gfuzz[:N]` fuzzes the game boot (menus, pause/resume, player.input, map.load); `fuzz` now also
  follows map.load relaunches. `KEEPER_SEED` seeds the driver.
- K4 soak verdict = **spot return**: the census_a spot (first after warm-up) is visited again at the end; ws and private
  there must grow under 3 %. Same streamed set, so the spot swing cancels (meshes/entities come back identical).
- K4 probe split: `pre` = `first` + `track` (PreUpdate asset tracking: asset drops) + `preu` + `fixed`; render `assets` =
  `ecmd` + `alloc` (mesh allocator) + `rmesh` (prepare_assets::<RenderMesh>) + `pmesh` (to the end of PrepareMeshes).
- `player.input` is lockstep: once a seq is queued the body ticks only on queued frames, until `{"release": true}`.
  The game check releases it before a fall, else the body never falls.
- **G6 keeper** (in `tools/gate.sh`) runs crash + fuzz:150 + a mountain soak-lite of
  `KEEPER_SOAK_MIN` (5) minutes + (K4) the game check of `KEEPER_GAME_MIN` (3) minutes on k* tags. It FAILS on a missing crash report, a dead server or a panic, and on
  working-set or private growth over 3 % after the warm-up.

- K5: `engine.census` maps hold `bytes` (MB: mesh_attr, mesh_idx, mesh_render_only count, images, audio, voxels,
  chunk_occ, gen_occ + gen_occ_n entries, water, gen fields, far_meshes/far_ktris) and `assets` (live count per asset type).
  The SOAK line ends with `bytes moved (MB)`; drive.out keeps the full driver output (SOAK BYTES a/b). Serve checks pass
  `KEEPER_ENV` and set `WP_WINWATCH=1` (keeper.rs `window_watch`: close requests, closing/closed/destroyed, app exits and
  every Window removal with its stack; inert unless set). `mvsync[:MIN]` = gvsync on the mountain (games/keeper_mtn),
  deaths and reloads 900 m from the spawn (`--far`, `--budget-mb 4096`). HITCH `pmesh` = `passets` (rest of
  PrepareAssets) + `collect` (GPU mesh collect) + `pmrest` (motion flags, morphs, prepass specialize).
  Switches (on by default, `=0` off): `WP_OCC_TRIM` (gen_occ trim), `WP_MESH_DROP` (despawned chunk meshes freed on a worker).

## Crash safety (K1)
- **Panic hook** (`src/keeper.rs`, installed first thing in `main`): the first panic of the process
  writes `%LOCALAPPDATA%/WorldPlanner/logs/crash_<utc>.txt`. The report holds the message, location,
  backtrace, version, git sha (`build.rs`), GPU adapter, OS and args. Then the default hook runs.
  `WP_CRASH_DIR` overrides the folder.
- **Next launch:** a report newer than `last_seen.txt` logs one WARN,
  `KEEPER: the last run crashed; report: <path>`. Reports past 40 are pruned, oldest first.
- **Render errors:** a `RenderErrorHandler` writes `render_<utc>.txt`. A lost device is recovered once
  (Bevy's `Recover` path, UNTESTED: no way to lose the device on demand). Validation and out-of-memory
  errors keep Bevy's policy (exit with error), but now leave a report.

## Budgets (measured K1; RAM in MB working set / private, VRAM dedicated MB)
| boot | RSS (working set) | private commit | VRAM | entities / meshes | verdict |
|---|---|---|---|---|---|
| game (games/sample), 4 min teleports | 552 -> 558 MB | 1367 -> 1361 MB | 828 -> 816 MB | 2015 / 50 flat | PLATEAU (+1.1 %) |
| mountain, play, 15 min (k1pre) | 1139 at boot, 2204 -> 3401 MB post warm-up, peak 3719 | 3853 -> 7582 MB | 2575 -> 3738 MB | 4666 -> 11342 / 21227 -> 28479 | LEAK |
| mountain, play, 10 min (k1fix, after L1) | peak 3343 MB | 6927 -> 7490 MB (half-peaks) | 2873 -> 3734 MB | 4664 -> 10264 / 21801 -> 27401 | LEAK (same slope) |
| mountain, editor, 4 min | 2541 -> 2741 MB | 6125 -> 6361 MB | 2842 -> 2924 MB | 6869 -> 8273 | LEAK |
| mountain, play, 5 min (k2/c1, census, before the fix) | 2551 -> 2900 MB (+13.7 %) | 6172 -> 7157 MB (+15.9 %) | 2873 -> 3833 MB | 7874 -> 8816 / 24839 -> 25649 | LEAK (water chunks 1689 -> 4511) |
| mountain, play, 5 min (k2/c2, after K1-L0 fix) | 2420 -> 2605 MB (+7.7 %, swings 1510-2600 with the spot) | 5720 -> 5921 MB (+3.5 %) | 2875 -> 2884 MB | 4861 -> 4709 / 21676 -> 21544 | FLAT entities/meshes/VRAM; RAM metric still over 3 % |
| mountain bench (G3, k1) | 2180 MB peak (base 2149) | - | - | - | mean 6.14 ms, p99 23.0 ms |

- Budgets to hold, from K2: the mountain under 4 GB RSS and under 3 GB VRAM after the leak fix; the game
  boot under 1 GB RSS and 1 GB VRAM. Growth under 3 % after warm-up everywhere (G6).
- Hitches: the serve soaks run on the capture clock, so `WP_BENCH` in serve mode records 16.7 ms
  frames and is NOT usable for hitches. Real frame times come only from the G3 bench (no `--serve`).

## Findings
| id | status | what |
|---|---|---|
| K1-L0 | fixed K2 | Root cause: a chunk that generates as all air over a lake keeps only its water; its key goes to `Streamer::empty`, never to `vw.chunks`, and the unload pass walked `vw.chunks` only, so that water (chunk data, mesh, entity) was never unloaded. The census showed water chunks 1689 -> 4511 while voxel chunks fell 3873 -> 530. Fix (`stream_chunks`, streaming.rs): far water unloads by its own keys, with `active`/`dirty` and its `empty` entry (so coming back regenerates it). Soak before/after: entities +942 -> -152, meshes +810 -> -132, VRAM +960 -> +9 MB, private +15.9 % -> +3.5 %. |
| K2-H1 | fixed K3 (real clock) | Teleport hitches (WP_HITCH, serve soak, real clock): 545 frames over 33 ms in 5 min, mean 116 ms, worst 540 ms. Our streaming timers cover ~11 ms of it (apply 7, snap 3.5); `other` (render extract/prepare, the rest of the schedule) is ~103 ms, and the worst (400-540 ms) have streaming ~0. |
| K3-H1 | fixed | Real clock (game, editor, G3): every finished chunk mesh went up the frame it finished, and a jump's unload despawned 400 entities a frame; the probe put the hitch frames in render `assets` (~38 ms) and main `pre` (~38 ms, mesh asset drops). Fix: upload budget (120k vertices a frame, nearest first, backlog counts against MAX_MESH_TASKS so memory stays bounded, `busy` while any wait) + despawn 100 a frame. tport 13 jumps: frames over 33 ms 14 -> 3, p99 15.6 -> 9.8 ms, max 119 -> 83 ms, settle +3 %. G3: mean 5.81 -> 5.00 ms (-14 %), p99 21.97 -> 11.90 ms (-46 %), RAM -6 %. |
| K3-H2 | OPEN, by design | Serve mode is always on the capture clock: finished meshes are held until the whole batch is done, then ~500 chunks apply in one frame (apply 48 ms, then 120 + 400 ms render frames). Game time is frozen then, so results are exact; only the real-time stall shows (K2's 400-540 ms soak hitches were these). A deterministic per-frame slice would shift entity ids (K1). |
| K4-L1 | fixed K5 (main part); residual ws OPEN | Root cause: `mesher::sky::gen_occ`, the generator occupancy cache (a static HashMap) kept every unloaded neighbour chunk ever meshed against (~3.3 KB owned each), never freed. 15-min soak with the fix off: gen_occ 117.7 -> 447.0 MB (38010 -> 140369 entries), private +584 MB (+12.4 %), ws +32.7 %; every other byte total flat. Fix: the unload pass trims it to keep+4 chunks of the camera (entries are pure, so G2 holds). After: gen_occ_n 1056 -> 1070; private +2.0 / -0.5 / +2.6 % (s1, s2, gate), ws +3.8 / -1.7 / +3.2 %: ws still just over 3 % in 2 of 3 with all totals flat = heap (K6). Old text: Same-spot RAM growth with nothing tracked growing. Spot return (5 min, back at the census_a spot, meshes/entities identical): seed 1 ws +10.7 % private +4.2 %, seed 2 ws +14.6 % private +8.5 %, gate run ws +4.3 % private +1.4 % (70-360 MB private per 3 min). The game boot shows it too: at each reload's ingame ws 566 -> 631 MB (+11.4 %), private 1404 -> 1463 MB (+4.2 %), census first vs last load +1 entity. K3's 15-min data: the per-minute private peak rose 5560 -> 6510 MB. Untracked: chunk/voxel data, caches, or the heap (alloc/free churn). |
| K4-B1 | fixed | `map.load` in a game boot relaunched as an editor boot (`--world`, no `--game`), so the game silently ended. It now refuses with -32602 and points at quit_title / new_game. |
| K4-B2 | OPEN, not reproduced K5 | Game boots exited cleanly mid-run ("No windows are open, exiting", rc 0, no panic) in 2 of 6 runs: gfuzz call 67 (hidden window) and gvsync at 42.8 s during plain player.input (visible window). Ruled out by replay: play.stop paused on Settings, play.stop playing, capture 0x0, capture.frames, edit.undo 50. A user closing the popped-up window is possible for gvsync, not for the hidden gfuzz one. K5: with WP_WINWATCH, gfuzz:1000 (831 s), gvsync and mvsync ran to the end; the only KEEPER line is the final `app exit: Success` (engine.quit). No close request and no Window removal seen. The watch stays on in every serve check, so the next one logs its cause. |
| K3-H3 | partly fixed K5 | `track`: despawned chunk meshes (a handle only that entity holds) now leave Assets<Mesh> in the despawn drain and a worker frees them. tport A/B (WP_MESH_DROP=0 vs on, 3 HITCH lines each): track 35.2 -> 0.6 ms, pre 35.9 -> 0.9, pmesh 30.3 -> 0.5, max 97 -> 67 ms, p99 11.1 -> 10.0 ms, HITCH mean 64.2 -> 56.9 ms, worst 113 -> 88 ms, frames over 33 ms 3 -> 4. `pmesh` split: 30.0 of the 30.3 ms is `passets` (PrepareAssets after prepare_assets::<RenderMesh>), collect 0.2, pmrest 0.2: no PrepareMeshes system. The remaining hitch frames sit in gap 40.5 / extract 26.4 / upd 11.2 / prep 10.6 (K6). Old: K4 split (tport, 1 HITCH line, 99 ms): `pre` 47.9 = `track` 47.5 (Assets<Mesh>::track_assets freeing the despawned chunks' main-world mesh copies), render `assets` 51.2 = ecmd 0.3 + alloc 4.6 + rmesh 10.1 + pmesh 36.2, gap 32.3, extract 16.8, desp 100. RENDER_WORLD-only chunk meshes SKIPPED: overlay.rs `build_shell` takes positions, normals and indices from Assets<Mesh> whenever a chunk's overlay is rebuilt, long after upload; its own copy would hold the same RAM and drop on the same frames, and re-meshing from voxels is not cheap. K3 text: the ~3 remaining real-clock hitches per 13 jumps (80-90 ms) are still `pre` ~37 ms + render `assets` ~39 ms with despawns at 100/frame: a fixed cost, not linear in despawns (candidates: drop of the unloaded chunks' main-world mesh copies, RenderAssetUsages::default; mesh-allocator slab frees). |
| K3-B1 | fixed | `Streamer::reset` (map load) kept `held`; versions restart at 1, so a held mesh of the old map could pass the stale check in the new one. Cleared now. |
| K2-C1 | fixed | game.json: a missing/empty start_map or title_map folder opened an empty world, and a non-finite title_cam reached the camera math. Both now refuse at boot (exit 4 with a GAME line, like an unreadable manifest); the two `manifest().expect` calls are `let-else`. Checked: corrupt json rc=4, missing map rc=4. |
| K1-L1 | fixed, NOT the main leak | A water mesh that finished after streaming unloaded its chunk spawned an orphan entity that no unload pass saw again (`remesh_water`, main.rs). It is now despawned or skipped when `wtr.chunks` lacks the key. The soak slope is unchanged, so L0 has another source. |
| K1-L2 | fixed | `WaterTasks` versions grew one entry per chunk that was ever wet. They are pruned past 4096. |
| K1-B1 | fixed | API coordinates were unchecked. `1e39` became `inf` as f32, and teleports/rays/ground probes at inf, NaN or 1e12 reached the chunk and camera math. `f32_of`/`vec3_of` (serve.rs) now refuse non-finite values and \|v\| > 1e7 with -32602. Fuzz edge values cover it. |

## K1 near-camera shading vs entity ids (probed in E2, OPEN)
Probe (src/main.rs, off by default): `WP_K1_PAD=n` spawns n empty entities first (every later id shifts);
`WP_K1_OFF=ssao,taa,autoexp,contact,shadow` drops one pass. `--shots` boot, PSNR of pad 0 vs pad 6
(D:/WorldPlanner_bench/e2/k1, tools: e2/psnr.py):

| pass dropped | arch_court | lowest shots | verdict |
|---|---|---|---|
| none | 14.1 dB | arch_court 14.1, arch_balus 15.1, arch_statue 15.3 | order-dependent |
| contact shadows | 14.1 dB | same | ruled out |
| SSAO | 14.5 dB | same set | ruled out |
| TAA | 14.1 dB | same | ruled out |
| **sun shadow maps** | **97.5 dB** | village_close 68.8 (the known non-deterministic floor) | **the order-dependent pass** |

- So the sun's cascaded shadow maps change with entity ids. Ruled out by reading bevy_pbr 0.20.1
  render/light.rs: the directional sort key is `(volumetric, shadow_maps_enabled, entity)` (sun has
  shadows, the moon not, so their order is fixed by the flags), and cascade texture layers follow that
  same order in both loops.
- WP_CASCADES=1 (one cascade): still order-dependent (arch_court 15.2 dB), so not the cascade split.
- Next: the moon removed, to see whether a second light is involved; count the cameras in a --shots boot (cascades are built per view, `SortedCameras`
  order is by entity when `order` ties); check which shadow casters reach cascade 0 (visible entities
  per cascade) with and without the pad.

## Rounds

### K1 (2026-11-06, branch keeper)
- Added: the panic hook with crash reports, the render-error handler (reports, one device-lost recovery),
  `build.rs` git sha, `engine.status.mem`, `engine.ping.git`, keeper_run/drive/hitch tools, and G6 in gate.sh.
- Bugs: K1-B1 fixed (unchecked API coordinates) with a regression test. A 300-call fuzz found no
  panics, no ERROR/WARN lines and no dead server: errors were 79x -32602 and 17x -32601, all graceful.
  Savegame, water and terrain-cache decoders were audited: they are bounds-checked already.
- Memory: the game boot plateaus. The mountain LEAKS (K1-L0, open). L1 and L2 were real but small.
- Gate k1: G1-G5 PASS (37 warnings, golden unchanged, perf +0.6 % mean, look lowest 69.3 dB). G6 FAILS
  on the mountain soak-lite (+15 % private): that is the open leak, and G6 is doing its job.

### K2 (2026-11-06, branch keeper)
- Added: `engine.census` (entities by archetype named by components, per-component totals, streaming table
  sizes); `keeper_drive.py soak` saves census_a (after warm-up) / census_b (end) and prints CENSUS diff lines.
  `WP_HITCH=1` (or a ms threshold): HITCH lines with real frame times + timers, outside serve mode and in it.
- Leak K1-L0 found with the census on the first run and fixed (see Findings). G6 soak is still a WARN: RAM
  swings with the spot streamed (+7.7 % ws on 5 min) though entities, meshes and VRAM are flat, so
  KEEPER_SOAK_ENFORCE stays 0 until a soak meets 3 %.
- Gate k2 (on 109d86f): SUMMARY PASS (all 6). G2 golden unchanged, G3 mean 5.74 ms (-3.7 %) p99 22.00 ms (-3.7 %),
  G4 lowest hamlet 66.09 dB, G6 WARN on the soak only: ws +9.3 %, private +4.0 %, entities 4861 -> 4710,
  meshes 21676 -> 21544, VRAM 2875 -> 2884 MB (flat).

### K3 (2026-11-06, branch keeper)
- Added: the HITCH probe (main marks, extract, render sets, despawns), the real-clock upload and despawn budgets,
  `tport`/`bench` keeper checks, `keeper_hitch.py --log`, `scripts/keeper_teleport.wps`; K3-B1 fixed.
- Root cause K2-H1: the serve soak's 400-540 ms frames are the capture clock's batch apply (K3-H2, by design). On the
  real clock (what players get) the hitches were upload bursts + despawn frames (K3-H1, fixed with the budgets).
- Gate k3 (on 8ade078): SUMMARY PASS (all 6). G2 golden unchanged, G3 mean 5.00 ms (-14.0 %) p99 11.90 ms (-45.8 %)
  ram -6.0 %, G4 lowest village_close 67.73 dB, G5 new_game>play 1.45 s, G6 WARN (soak only).
- Soak 15 min (census): ws 2729 -> 3105 MB (+13.8 %), private +7.3 %, meshes 21733 -> 21962, entities 4861 -> 4963,
  VRAM 2873 -> 2900 MB. Not a leak: ws swings 1937-2813 MB with the spot (t=798 s was below the warm-up), so the
  end-vs-warm-up test is noise-bound. KEEPER_SOAK_ENFORCE stays 0.

### K4 (2026-11-06, branch keeper)
- Added: the spot-return soak verdict, the `game`/`gvsync`/`gfuzz` checks (game check in G6 on k* tags),
  `WP_SERVE_CLOCK=real`, map.load churn in `fuzz`, `KEEPER_SEED`, the `pre`/`assets` probe split; K4-B1 fixed.
- Soak: the spot return works as a measure (meshes and entities come back identical) and shows real growth (K4-L1),
  so both 5-min soaks FAIL (seed 1 private +4.2 % ws +10.7 %; seed 2 private +8.5 % ws +14.6 %) and the gate soak
  too (private +1.4 %, ws +4.3 %). KEEPER_SOAK_ENFORCE stays 0 (brief: flip only after two PASSes).
- Game check (gym, real clock, uncapped, visible): GAME PASS, 188 s, 52 runs, 9 falls, respawn 1.58 s after death
  (1.62 max; respawn_s 1.6), 4 loads at 1.36 s; p50 3.2 p99 4.6 max 10 ms, 0 frames over 33 ms; ws 529 -> 631 MB,
  private 1533 -> 1464 MB, VRAM 849 -> 846 MB (under the 1 GB budgets); reload growth ws +11.4 % private +4.2 % (K4-L1).
- Vsync (gvsync, 60 Hz): p50 16.7 p99 19.2 max 21 ms; level load 0.75 s (GAME load_s, ring 16/16) as uncapped. The
  respawn was not timed at vsync: run 1 hit the lockstep fall (driver, fixed), run 2 closed (K4-B2). The gym (16
  chunks) never binds the 120k upload budget, so the mountain play boot is still open.
- Fuzz: editor 1000 calls in 71 s, 723 ok, -32602 x223, -32601 x54, 13 map.load relaunches, no panic, ERROR or WARN.
  Game boot: K4-B1 (fixed), K4-B2 (open). No panics, so no new regression tests.
- Gate k4: G1 PASS (38 warnings), G2 golden unchanged, G3 FAIL on one noisy lane run (mean +5.6 %, a 6.26 ms / p99 22.1 run), rerun PASS (GATE_ONLY=3: mean 5.67 ms +1.0 %, p99 13.75 ms -0.9 %, ram +0.7 %), G4 lowest hamlet 67.07 dB, G5 PASS
  (new_game>play 1.47 s), G6 WARN (soak only; crash, fuzz:150 with 4 relaunches and game PASS).

### K5 (2026-11-06, branch keeper)
- Added: census byte totals and asset counts, gen_occ trim (K4-L1), worker mesh drop (K3-H3), the pmesh split, the
  window watch (K4-B2), `mvsync` + games/keeper_mtn, KEEPER_ENV in serve checks, drive.out.
- K4-L1: found and fixed (gen_occ, see Findings). Soaks after the fix: s1 FAIL (ws +3.8 %, private +2.0 %), s2 PASS
  (ws -1.7 %, private -0.5 %), gate soak FAIL (ws +3.2 %, private +2.6 %). Two PASSes were not reached, so
  KEEPER_SOAK_ENFORCE stays 0. Every byte total is flat after the fix, so the rest is heap.
- K4-B2: not reproduced with the watch on (gfuzz:1000 PASS, 578 ok, no panic/ERROR/WARN; gvsync PASS).
- gvsync (gym): respawn 1.64 s mean, loads 1.41 s, p99 19.0 max 22 ms, 0 frames over 33 ms.
- Mountain vsync (mvsync, 60 Hz, deaths and reloads 900 m out, so the budget binds): respawn after death 1.67 s mean
  (1.67 max), loads first 3.24 s, reloads 3.51 s mean (3.93 max); p50 16.6 p99 20.3 max 154 ms, 32 frames over 33 ms
  (0.22 %); ws 1269 -> 1966 MB, private 3639 -> 5805 MB, VRAM 2367 -> 3536 MB (over the 3 GB mountain budget).
- Gate k5 (keeper on top of 826cc74): SUMMARY PASS (all 6). G1 38 warnings, G2 golden unchanged, G3 mean 5.52 ms (-0.8 %)
  p99 12.09 ms (-4.4 %) ram -1.2 %, G4 lowest village_close 67.74 dB, G5 new_game>play 1.45 s, G6 WARN (soak only).

## K6 TODO (ordered)
1. **K4-L1 residual (heap):** ws +3-4 % at the spot return with every total flat. Try mimalloc (MIT; add it to the
   licence file) and/or a chunk voxel buffer pool, A/B on two 5-min soaks + G3. Flip KEEPER_SOAK_ENFORCE after two PASSes.
2. **Mountain VRAM:** mvsync reached 3536 MB VRAM (budget 3 GB) and 32 frames over 33 ms (max 154 ms) when the spawn
   re-streams at 60 Hz: run mvsync with WP_HITCH, split the long frames, and check what holds VRAM after far deaths.
3. **K3-H3 rest:** tport hitch frames now sit in gap/extract/upd/prep (40/26/11/11 ms): split extract per system.
4. **K4-B2:** keep the watch on; read the KEEPER window lines the next time a boot exits by itself.
5. **K3-H2 (lead call)** and **K1 (shading by entity id), lead only:** as before.
