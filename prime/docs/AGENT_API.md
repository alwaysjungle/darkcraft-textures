# World Planner Agent API (A1, round 2b)

How an agent drives the engine without simulated mouse input. The code is in `src/serve.rs`
(server), `src/bin/wpctl.rs` (CLI) and `src/shots.rs` (capture clock and readiness barrier).

## Transport
- `worldplanner [--world maps/<name>] [--demo] --serve [port]` (default port 47800). It is off
  unless the flag is given. `--demo` builds the demo scene on the starting land (as `--shots` does). It binds 127.0.0.1 only. The window never takes focus (`WP_HIDDEN=1` also puts it
  off-screen and off the taskbar).
- Line-delimited JSON-RPC 2.0: one request object per line, one reply per line, in order.
  `{"jsonrpc":"2.0","id":1,"method":"engine.ping","params":{}}`
- `wpctl [--port N] [--wait S] <method> ['{json params}']` prints the reply on one line. Exit 0 = ok,
  1 = the reply holds an error, 2 = no server (it retries the connection for `--wait` s, default 5).
- One request runs at a time, in arrival order, at a fixed point each frame (PreUpdate, before the
  script tick). `engine.ping` and `engine.status` answer at once, even during a long request.
- **Caps:** a reply is at most 4096 bytes. The `limit` param (bytes, up to 65536) raises it. A
  reply over the cap is error -32001 with a hint, never a dump.
- **Errors:** `{"code", "message", "data": {"hint"}}`. Codes: -32700 parse, -32600 bad request,
  -32601 no method, -32602 bad params, -32001 over cap, -32002 timeout, -32003 capture failed,
  -32004 not possible now (no map, no player, playing).
- **Determinism:** serve mode runs on the capture clock. Game time steps 1/60 s only on frames the
  world is ready, so it never depends on the wall clock. Captures use the readiness barrier and a
  fixed game time per shot name. Replies hold no wall-clock values (only `engine.status.fps`).
- **Cameras:** `cam` = `{pos:[x,y,z], target:[x,y,z]}` or `{pos, yaw, pitch}` in degrees (yaw 0 looks
  along -Z, 90 along +X; pitch up is positive), plus optional `fov` (vertical degrees, default 45).
  A capture with `cam` keeps holding the camera there (script `cam off` frees it); `fov` and the
  window size `w`/`h` stay as set.

## engine
| method | params | reply |
|---|---|---|
| `engine.ping` | - | `{pong, api, version}` |
| `engine.census` | `top` (60) | at once: `{entities, archetypes, top:[{k: archetype by component names, n}], comps:[{k, n}], maps:{chunks, chunk_ents, water_ents, stream:{...}, meshes}}` (keeper leak hunts) |
| `engine.status` | - | `{map, state: editor/playing/paused, frame, fps, ready:{streaming, far, pipelines, assets, water, started, all}, busy, queued}` |
| `engine.wait_ready` | `timeout_s` (600) | `{ready: true, subsystems}`; -32002 names what is still busy |
| `engine.quit` | - | `{quitting: true}`, then the app exits 0 |

`ready.all` = the start barrier (world idle 60 ready frames) passed and streaming, far, pipelines
and assets are idle. `water` is reported, not waited on: its sim runs while game time runs (a
flood never settles); captures freeze game time and wait for it themselves.
```
wpctl --wait 120 engine.ping
wpctl engine.wait_ready '{"timeout_s":240}'
{"jsonrpc":"2.0","id":1,"result":{"ready":true,"subsystems":{"all":true,"assets":true,"far":true,...}}}
```

## script
| method | params | reply |
|---|---|---|
| `script.run` | `ops` (.wps text), `timeout_s` (600) | `{passed, failed, errors:[FAIL lines], log:[lines], truncated}` |

Every `.wps` op works: `view`, `cam`, `cam off`, `shot`, `press`/`release`/`tap`, `pick`, `apply`,
`ruin`, `undo`/`redo`, `player`, `probe`, `let`, `expect`, `wait`... (see `scripts/*.wps` and
`src/script.rs` `parse`). The log is sent up to ~3 KB; the rest is counted in `truncated`.
```
wpctl script.run '{"ops":"pick Pointed Arch\nwait 5\nexpect undo == 0"}'
```

## capture
| method | params | reply |
|---|---|---|
| `capture` | `path` (scripts/out/capture.png), `w`, `h`, `cam`, `subject`, `ui` (false), `now` (false) | `{path, ms, shotcam, warn?}` |
| `capture.sheet` | `shots:[{name, cam}]` (1..64), `cols` (sqrt n), `cell_w` (400), `path`, `w`, `h` | `{path, cols, cell:[w,h], cells:[{i, name, warn?}]}` |
| `capture.sheet` | `files:[png paths]` (1..64), `cols`, `cell_w`, `path` | `{path, cols, size:[w,h], cells}` (composes shots already taken, e.g. one per game state) |
| `capture.frames` | `prefix`, `n` (1..240), `step_s` (1/30), `cam_from`, `cam_to`, `w`, `h` | `{prefix, n, first, last, step_s, ms0, warns:[{i, warn}]}` |

- `ms` is the shot's fixed game time (from the file stem), not a duration. The builder UI is
  hidden in every capture unless `ui: true` (all three capture methods).
- `shotcam` = `{sky_pct, nearclip_pct, in_solid, in_water, eye, fwd, subject, subject_m,
  subject_hit_m, bad}` from 32x18 rays (voxels to 800 m, terrain to 8 km). `warn` is set when
  `bad` is not empty (in solid or water, sky > 85 %, near-clip > 30 %, subject occluded, not ready).
  `subject` names what the view must show; its occlusion is tested against the cam target.
- A sheet keeps its cells as `<dir>/<stem>_cells/NN_<name>.png`; each cell has its index drawn
  top-left; `cells` maps index to name.
- Frames are `<prefix>_000.png`...: frame i is at game time `shot_time(stem) + i*step_s`, its camera
  lerps `cam_from` to `cam_to`. `tools/gif.sh <prefix> [fps] [width]` makes `<prefix>.gif` (ffmpeg).
```
wpctl capture '{"path":"D:/tmp/a.png","w":800,"h":450,"cam":{"pos":[250,40,250],"yaw":45,"pitch":-20}}'
{"jsonrpc":"2.0","id":1,"result":{"path":"D:/tmp/a.png","ms":512345,"shotcam":{"sky_pct":31.2,"nearclip_pct":0.0,"in_solid":false,...}}}
wpctl capture.sheet '{"path":"D:/tmp/s.png","cols":2,"shots":[{"name":"n","cam":{"pos":[0,30,0],"yaw":0,"pitch":-10}},{"name":"e","cam":{"pos":[0,30,0],"yaw":90,"pitch":-10}}]}'
wpctl capture.frames '{"prefix":"D:/tmp/orbit","n":24,"step_s":0.1,"cam_from":{"pos":[0,30,0],"yaw":0},"cam_to":{"pos":[0,30,0],"yaw":90}}'
```

## map
| method | params | reply |
|---|---|---|
| `map.list` | - | `{count, maps:[{name, dir, biome, size, current}]}` |
| `map.load` | `name` (name or dir), `timeout_s` (300) | server: `{relaunch, map, port}`; wpctl then reconnects and prints the new server's `engine.wait_ready` reply |
| `map.save` | - | `{passed, failed, log, map}` (the editor's F5 save; -32004 while playing) |

A map is chosen at launch, so `map.load` starts the exe again on that map and port and quits; the
new server waits up to 15 s for the port. Raw JSON-RPC clients reconnect and call `engine.wait_ready`.

## scene
| method | params | reply |
|---|---|---|
| `scene.ground` | `x`, `z` | `{x, z, height (terrain field), top:{y, mat, family} or null (top solid voxel)}` |
| `scene.ray` | `from`, `dir`, `max` (200) | `{hit, kind: voxel/arch, dist, pos, normal, voxel, mat, family}` or arch `{name, id}` |
| `scene.digest` | `limit` = markers listed (20) | `{map, bounds, player, counts:{arch, props, lights, markers}, arch_top:[[def, n]], markers_by_kind, markers:[{kind, pos}], markers_more}` |

- `scene.ray` tests streamed voxels and arch piece bounding boxes (`note` says so for a piece).
- `scene.digest`'s `limit` is the marker count; its byte cap grows with it (160 bytes a marker).
```
wpctl scene.ground '{"x":100,"z":100}'
{"jsonrpc":"2.0","id":1,"result":{"x":100.0,"z":100.0,"height":12.5,"top":{"y":12.5,"mat":3,"family":"Terrain"}}}
wpctl scene.ray '{"from":[100,40,100],"dir":[0,-1,0]}'
```

## player, play, edit
| method | params | reply |
|---|---|---|
| `player.state` | - | `{pos, vel, mode: Walk/Fly, body_yaw (deg), state, platformer}`; `platformer` is null unless the Platformer Controller is on, else `{move, t, pos, vel, speed, facing_deg, grounded, jump_n, health, lives, iframes, slope_deg, water, surface, ticks, events:[last 12 "name:detail@tick"]}` |
| `player.input` | `frames` (1), `buttons` ([] of jump, crouch, attack, cam_left, cam_right, recentre, zoom), `stick` ([x, y], y forward), `space` ("camera" or "world": x = +X, y = -Z), `cam` ([x, y] orbit), or `seq:[{frames, buttons, stick, space, cam}]`; `hurt` (wedges), `timeout_s` (60); `release: true` hands control back to the devices | the `platformer` state once every frame is used (one per fixed 1/60 s tick) |
| `player.teleport` | `pos`, `walk` (true) | `{pos, mode}` |
| `play.start` / `play.stop` | - | `{requested}` (applies next frame, as F4; `engine.status.state` shows it) |
| `edit.undo` / `edit.redo` | `n` (1) | `{passed, failed, log, undo, redo}` (stack sizes after) |

`build.place` is not exposed yet: placement runs through tool state, not one entry point (the
round 2b report lists the candidates). Use `script.run` with `pick` + `cam` + `apply` meanwhile.
- `now: true` skips the readiness barrier, the serve start barrier and the TAA settle: the frame
  as it is two frames later. Use it for a loading screen (the barrier would wait until loading has finished).

### Platformer Controller (round A1; src/platformer.rs, platformer_cam.rs, craft_hero.rs)
A game manifest with `"controller": "platformer"` (and `"character": "<id>"`, default `explorer`), or
player.json with the same keys, gives the player the Platformer Controller instead of the walk mode;
engine boots are unchanged. Every number is data: `assets/characters/<id>.controller.json` (moves,
health, the `camera` block) and `<id>.hero.json` (the crafted hero's colours, scarf and puffs).
The controller ticks at a fixed 1/60 s: on the capture clock exactly one tick per frame, and none
while a capture settles, so `player.input` then `capture` steps a move frame by frame and every run
is the same. Once a script is queued the controller runs in lockstep: it ticks only on scripted
frames (the camera too), so the gaps between agent calls never run free ticks, until `player.input
{"release": true}`. Keys: WASD stick, Space jump,
Shift/C crouch, F/left mouse attack, Q/E 45-degree camera steps, R recentre, Z or wheel zoom, mouse
orbit; a gamepad maps South/West/triggers/right stick the same way. Moves: run (skid on a hard
reversal), single/double/triple jump, long jump (crouch+jump running), backflip (crouch+jump still),
side flip (jump in a skid), wall kick, ground pound (crouch in the air), dive (attack running or in
the air), punch combo (attack), ledge grab and climb, slope slide and slope jump (terrain over 40
deg), fall damage, wading (TODO swimming). Events (Bevy messages `PfEvent`): jumped, landed{impact},
stomped, hurt, died, ground_pound_impact, wall_kick, footstep{surface}, attack.
Test gym: `--game games/gym/game.json` (maps/gym_platformer, built from its blocks.json);
`tools/platformer_proof.sh` records a GIF per move through this API.
```
wpctl player.input '{"seq":[{"frames":20,"stick":[1,0],"space":"world"},{"frames":3,"buttons":["crouch","jump"],"stick":[1,0],"space":"world"}]}'
wpctl player.state
```

## game (G1 app states, G2 launch; src/game.rs)
A GAME boot is `--game <game.json>` (or a `game.json` next to the exe); anything else boots the
ENGINE (the editor), unchanged. States: `boot`, `title`, `loading`, `playing`, `paused` (InGame),
`editor`. An engine boot reports `editor`, or `playing`/`paused` in F4 play.

| method | params | reply |
|---|---|---|
| `game.state` | - | `{state, game:{title, version, start_map, title_map}, panel, menu:[{id, label, enabled, focus}], settled, progress, step, entities, ui_entities}` |
| `game.menu` | `item` | `{pressed, state}`; applies next frame, as Enter on that item |
| `game.wait_state` | `state` (`ingame` = playing or paused), `timeout_s` (600) | `{state}` once reached and settled (screen built, fade done); error -32002 on timeout |

- Items: `new_game`, `continue`, `settings`, `credits`, `back`, `resume`, `quit_title`,
  `quit_desktop`, plus `pause` (what Escape does in play). An item must be on the current screen
  (`game.state` menu); `continue` stays disabled until saves exist (round 5). A wrong or disabled
  item is error -32602 with the screen's items in the hint.
- Title: Continue, New Game, Settings, Credits, Quit. Pause: Resume, Settings, Quit to Title,
  Quit to Desktop. Settings and Credits are panels with Back. Escape = back (resume on pause).
- `progress` (0..1) and `step` are the loading screen's: the streaming ring (55 %), far tiles,
  pipelines and the character (15 % each), from the readiness bits of `engine.status`.
- `entities` counts every entity, `ui_entities` the game screens' nodes: compare them across a
  round trip to check for leaks. Replies hold no wall-clock times; the log has `GAME
  title_menu_s`, `GAME title_ready_s` and `GAME load_s`.
- `game.json`: `{title, version, title_map, start_map, title_cam:{pos, yaw, pitch,
  orbit_deg_per_s, target?}}`. With `target` the title camera circles it; without, it turns in
  place from `yaw`/`pitch` (degrees). A start map other than the title map relaunches the exe with
  `--game-start` straight into its loading screen. Sample: `games/sample/game.json`.

## audio
Engine audio (src/audio.rs): buses master/music/sfx/ambient/ui; ids come from `assets/audio/sfx.json` (written by `sfxgen`) and `assets/audio/music.json`. Calls queue; the sound starts next frame. Unknown ids or missing files log once and play nothing. Engine boots play nothing unless asked; a game boot plays `title` on the title screen and game.json `music` in game.

| Method | Params (default) | Result |
|---|---|---|
| `audio.play` | `id`, `pos` [x,y,z] (none = 2D), `gain` (1) | `{queued, known, pos}`; spatial when `pos` is given (falloff `ref_dist`..`max_dist`, pan from the camera) |
| `audio.music` | `id`, `fade_s` (1.5) | `{music, fade_s, known}`; equal-power crossfade from the current track; a non-looping id (a stinger) ducks the music for its length |
| `audio.stop_music` | `fade_s` (1.5) | `{stopping, fade_s}` |
| `audio.volume` | `bus` (master/music/sfx/ambient/ui), `value` 0..1 | `{buses}` |
| `audio.stats` | - | `{voices, sounding, by_bus:{bus:{voices, sounding}}, ids, cap, music:{current, duck, tracks:[{id, pos_s, env, successor, stinger}]}, buses, played, stolen, dropped, culled, registry:{sfx, music}, warned, listener}` |
| `audio.footstep` | `pos` (the feet) | `{surface, id}`; plays `step_<surface>` (grass, stone, wood, water, sand, cardboard) from the voxel under `pos` |
| `audio.ambient` | `id` (a `loop` sfx id), `pos`, `radius` (12), `fade_m` (4) | `{emitter, id, known}`; an AmbientEmitter that fades in and out by listener distance |

## look (round B2; src/medium.rs)

| method | params | result |
|---|---|---|
| `look.medium` | `medium` (string, optional: switch live, e.g. `"craft"` / `"semi-real"`), `dof` (bool, optional: depth of field on/off) | `{medium, active, dof, switch_s}`; boot choice: `--medium <name>`, env `WP_MEDIUM`, or game.json `"medium"` (assets/media/<name>.json; none = semi-real). A switch loads the medium's textures, shader defs and kit, and switching back releases them (E2; ~1-3 s, the texture arrays rebuild) |

## craft (craft C1; src/arch/craft/, plan row E7a)
Deterministic craft hero pieces: real geometry for every defining form, `decay` 0..1 as geometry
(holes onto the backing, fibres, broken threads, sag), 4 LODs plus an impostor with normal, AO and
height maps baked from LOD0, springs on hanging parts. Inert unless called: the craft plugin registers
only on a craft boot (`--craft`, WP_CRAFT=1 or `--world maps/craft_studio`); otherwise craft.* answers -32004.
- `craft.kinds {}` -> `{kinds: [{kind, family, about, params}], classes, lod: {details, max_px, px_per_rad}}`.
- `craft.piece {kind, params?, decay? 0, seed? 1, pos? [x,y,z], rot? yaw_deg | [pitch, yaw, roll]}` ->
  spawns it; `{id, kind, tris: [per LOD], lods: [{lod, tris, from_m, to_m, err_mm, bake}], bodies, chains,
  bounds, focus, note, build_ms, cached}`. The same kind + params + seed + decay is bit-exact; bakes cache in
  target/craft_bake (WP_CRAFT_CACHE). Switch distances keep the facet error under 0.5 px (1080 p, 60 deg).
- `craft.sheet {kind, params?, decay?, seed?, rot?, focus? 0, path?, target? png, crop? [x,y,w,h], w?, h?}` ->
  the close-up sheet: the piece in the studio (maps/craft_studio: neutral floor, soft 3-point light), shots at
  0.3, 1 and 5 m from its focus point and a 3/4 view, the target crop, an info cell (tris, switch distances,
  facet error and bake size per LOD) -> `{path, size, cells, info}`. It replaces the previous sheet piece.
  `tools/craft_sheet.py --out DIR --jobs felt,stitch [--vignette]` runs the set (decay 0 and 1 each).
- `craft.clear {studio? false}` -> removes the craft pieces (and the studio rig) -> `{removed, studio_removed}`.
  - Since craft3 merged, `craft.clear` routes to C3's terrain editor; clear craft pieces with `craft.piece.clear` (same params).
  - Builder contract (src/arch/craft/mod.rs `Built`): `err_m: Option<f32>` lets a builder state a level's facet error (m) against its LOD0; the dispatcher switches on the larger of it and the baked measurement. Build `Built` with `..Default::default()`.
- `craft.perf {start: true}` records frame times; `craft.perf {}` stops -> `{frames, fps, mean_ms, p50_ms, p99_ms, max_ms}`.

Kinds: fabric (C1) felt_sheet, seam_stitch; rigid (C2) in src/arch/craft/rigid/. Builder contract:
`build(spec, detail) -> Option<Built>`, `Built {mesh: CMesh, chains, focus, note}`; vertices by
`CMesh::v(pos, nrm, uv_m, &Brush::new(class::FELT, srgb))` (colour alpha = class + ao); detail 1 is the
hero LOD0 (up to ~250k tris), then 0.5, 0.25, 0.125, and the layout never depends on detail. Detail
texture sets: assets/media/craft_textures.json (C2 writes `sets` and `masks`, mat.rs loads them; until
then assets/textures/craft/C00-C09).

## Gate
`tools/gate.sh` G5 launches `--serve` on maps/platform and calls `engine.ping`,
`engine.wait_ready`, `capture` (the file exists, shotcam has its fields), `scene.ground` and
`engine.quit`; each must succeed and the exit code must be 0. Logs: `<bench>/<tag>/serve*.log`.
Then a game boot (`--game games/sample/game.json --serve`): `game.wait_state title`, `game.menu
new_game`, `game.wait_state ingame`, Escape through `script.run`, `game.wait_state paused`,
`game.menu quit_title`, `game.wait_state title`, `game.menu quit_desktop`; all 8 succeed and the
exit code is 0. It reports boot-to-title and new-game-to-play seconds. Logs: `<bench>/<tag>/game*.log`.

## anim (Animation Kit, docs/ANIMATION_KIT.md)
Rigs by roles, beats clips, self-checks with fix hints, contact sheets and GIFs. Every method but `anim.play` is
pure (files in, files out) and also runs headless, with no window: `worldplanner --anim <method> '{json}'` (or
`@params.json`) prints one JSON line. Replies stay under the 4096-byte cap.

| method | params | reply |
|---|---|---|
| `rig.map` | `glb` (assets/characters/mannequin.glb), `name`, `out` (assets/rigs/<name>.rig.json) | writes the rig file; its `rig.describe` plus `path` |
| `rig.load` / `rig.describe` | `rig` (a name in assets/rigs or a path) | `{name, bones, height_m, leg_m, roles: {role: {bone, rest}}, limb_len_m, chains, contacts, sockets, springs, feels, eases, spaces}`. A rig with many bones (kata_m: 68) answers more than the 4096 byte cap: pass `"limit"` |
| `anim.pose` | `rig`, `pose` (assets/anims/poses/<name>), `targets`, `units`, `png` | one solved frame: `{com, balance_out_cm, joints, check, png?}`. The picture: front, side, 3/4, and for a rig with a face (roles `eye.L`, `eye.R`, `head`) a fourth, FACE |
| `anim.clip.save` | `name`, `beats` (the whole clip object), `check` (true), `sheet` (false), `gif` (true), `rig`, `out` | writes assets/anims/<name>.beats.json and bakes it: `{path, check, sheet?}` (the one-call loop) |
| `anim.check` | `clip` (a name or path) or an inline `beats`, `rig` (the clip's) | `{score 0-100, pass, fails, hints, numbers, events}`; each hint names the role, frames, beat and the knob |
| `anim.sheet` | as `anim.check`, plus `out` (scripts/out/anim/<clip>.<rig>), `gif` (true) | `{sheet, gif, key_frame, frames, check}`. A rig with a face gets a row of FACE cells in the sheet and a fourth panel in the GIF |
| `anim.film` | as `anim.check`, plus `out`, `cells` (16, up to 48), `from`, `to` (frames) | a film strip for judging motion over time: `cells` frames seen from the side and from the front by a camera that goes and turns with the figure, and under them curves over the same frames (pelvis height, each sole's height off the floor, speed over the ground, the most any joint turns in a frame, when each foot touches the floor). `{film, frames, cells, numbers: {pelvis_cm, bob_cm, rise_mm, hitch_mm, speed_mps, turn_deg, flight_frames, one_foot_frames, both_feet_frames}, score, pass, fails, hints}`. `hitch_mm` is the largest change of the pelvis's rise from one frame to the next, with its frame: a pop |
| `anim.take` | `name` (a playing figure), `as` (the take's name), `seconds` (up to 60), `fps` (30), `place` (false); `{as}`; `{name, stop: true}`; `{}`; `{as, drop: true}`; `{as, save: true}` | records what the figure REALLY does, frame by frame: its clip with the joint-mods, the steering, the physics body and the hands on top. A finished take is named like a clip: `anim.check`, `anim.sheet`, `anim.film` and `anim.play` take its name as `clip` (on the rig it was recorded on). It starts at the origin facing ahead unless `place`. A foot counts as planted while its whole sole lies on the floor, so a planted foot that creeps shows as a slide; frames in which the body travels are not held to the standing balance rule. `{take: {name, state: "recording" or "done", figure, rig, fps, frames, seconds, moved_m, path_m, turned_deg}}`; `{}` lists `{takes, recording}`; `save` writes assets/anims/takes/<as>.take.json (found again after a restart). A take may not have the name of a clip file. For frames of exactly equal length record on the manual clock (`anim.clock`) |
| `anim.play` | `clip`, `rig`, `name` ("anim"), `pos`, `blend` (6 frames); `{name, stop: true}`; `{events: true}` | spawns, or switches with an inertialized blend, a playing rig: a spawn answers `{entity, name, rig, frames, loop, fps, rebind}`, a switch `{entity, name, switched, frames}`. `rebind: true` says that the player finds its bones again when its scene is rebuilt, so the first character spawned moves like any other (a build whose reply lacks it leaves that one standing still). A changed beats file is re-baked live (hot reload); `events` drains the fired events |

```
worldplanner --anim rig.describe '{"rig":"mannequin"}'
wpctl anim.clip.save '{"name":"hi","sheet":true,"beats":{"rig":"mannequin","units":"leg","beats":[{"t":0,"pose":"idle"},{"t":20,"ease":"overshoot","targets":{"hand.R":{"dir":[-0.55,0.85,0.2],"reach":0.72,"space":"rig:upperarm.R"}}}],"layers":[{"kind":"breathe","amount":0.5}]}}'
wpctl anim.check '{"clip":"walk","rig":"mannequin_stocky"}'
wpctl anim.play '{"clip":"idle","pos":[34,2,54]}'
wpctl anim.play '{"clip":"wave","blend":8}'
```

### KATA (physics body, target inpainting, hands, phase-steered gait, anatomy; src/anim/kata*.rs, engine/ea_kata)
Five solvers on a playing figure, all steered live. They need the running engine (a figure that `anim.play`
started, named by `name`). The exact params and replies, the Lisp words that call them, what is measured and
what is NOT wired yet are in `engine/ea_kata/KATA.md`; how it is built is in `engine/ea_kata/DESIGN.md`.

| method | what it does |
|---|---|
| `anim.phys`, `anim.phys.push` | the figure's physics body on or off (muscles, floor, friction, gravity, a helper capped at a share of its weight), its state, a shove |
| `anim.inpaint` | a bone goes to a place within a frame window, the rest of the body filled in (reach, lean, steps, a lead bone); lock, release, list |
| `anim.phase`, `anim.phase.styles`, `anim.phase.style` | steer a walk or run by pace, turn and style while it plays; `brain: "net"` lets the phase network give the pose |
| `anim.hand`, `anim.prop` | a hand closes on a prop, takes a shape or lets go, on the rig's own finger bones; props are simple surfaces in a hand or in the world |
| `anim.grad`, `anim.muscle`, `anim.mod` with `mode: "muscle"` or `"limit"` | the slope of the tracking error toward muscle settings over the last frames of physics; muscles and joint ranges as joint-mods, for a figure or a whole rig; the muscle table, saved to and loaded from `assets/muscles/<rig>.lisp` |
| `anim.anat`, `anim.anat.joint`, `anim.anat.fit`, `anim.anat.check` | the body's anatomy (stature, mass, segments, joints, ranges, strengths), how the rig's proportions sit against a human, what the anatomy makes of a joint-mod. Every `anim.mod` reply carries that verdict as `anat`, and what joint-mods add is held to the anatomy every frame |

```
wpctl anim.phys '{"name":"hero","on":true}'
wpctl anim.inpaint '{"name":"hero","role":"hand.R","place":{"space":"figure","unit":"cm","at":[-20,125,40]},"window":20}'
wpctl anim.phase '{"name":"hero","pace":0.5,"style":"exhausted","turn":45}'
wpctl anim.prop '{"id":"prop-sword","shape":{"kind":"cylinder","r":0.016,"len":0.26},"in":{"name":"hero","hand":"L"}}'
wpctl anim.hand '{"name":"hero","side":"left","grip":"prop-sword","tension":0.85,"lag":3}'
```

## animator (physics character animator, round AN-A; src/animator)
Intent in, physics out. A move spec (`assets/animator/moves/<name>.move.json`: body, weapon {kind, mass_kg, len_m,
hands}, beats [{name, frames}], targets [{beat, weapon_tip, weapon_dir?, pelvis?, foot_l?, foot_r?}], stance {feet,
plant}, style {exaggeration, commitment}, hitstop?) is solved by physics IK into key poses; a 16-segment mannequin plus
the weapon (XPBD, 120 Hz x 10 substeps, deterministic, no physics crate) chases them with strength-limited joint motors,
an arm "muscle" between chest and weapon and a weak pelvis-only root assist; the result is baked to a 30 fps clip
(`assets/animator/clips/<name>.clip.json`: root + local joint rotations, root motion, events.hit/hitstop) with the
hit-stop inserted on contact, then checked. Pure, no window: `worldplanner --animator <method> '{json}'` (or `@file`)
prints one JSON line and the solve time on stderr; `WP_ANIMATOR_DEBUG=1` adds a target-vs-actual trace.

| method | params | reply |
|---|---|---|
| `animator.solve` | `move` (name or path) or inline `spec`; `clip_out` | writes the clip: `{clip, frames, fps, hit, hitstop, ground_hit, beats, checks, digest}` |
| `animator.check` | `clip` (name or path), or `move` / `spec` (solves, writes nothing) | `{checks: {pass, fails, numbers}}` |
| `animator.preview` | as solve, or `clip`; `out` (scripts/out/animator/<name>) | MP4 (side + front + tip trail, 1x then 0.5x) and a key-frame PNG sheet via ffmpeg: `{mp4, sheet, clip, checks}` |
| `animator.describe` | `move` / `spec` (optional) | segments, joints with stiffness and strength, the timing class |

Checks (FAIL lines): foot slide > 0.3 cm in a plant beat, a joint turning > 25 deg in one frame, the weapon > 1.5 cm
(right) / 3 cm (left) off the hand, the wind-up reached in < 60% of its frames, wind-up tip speed > 45% of the strike's or
a hold drifting > 1.2 m/s, body > 1 cm / weapon > 2.5 cm into the ground, and the timing grammar per weapon class
(FromSoft_RE_Study W3 Table 9: greatweapon wind-up 25-45, strike 3-12, recovery 35-60 frames; sword 15-30, 2-6, 16-40).
```
worldplanner --animator animator.preview '{"move":"gs_overhead_smash"}'
wpctl animator.solve '{"move":"enemy_lunge"}'
```


### animator intent engine (round AN-A2: src/animator/intent.rs)
Enemies are authored as ONE file each; verbs compile to move specs aimed THROUGH a victim, and the whole moveset is
solved, scored and indexed in one call. Nobody edits single clips.

**Enemy file** `assets/animator/enemies/<id>.enemy.json` (or any `.json` path, or an inline object):
```
{ "id": "hollow", "body": "mannequin_h180",
  "body_params": {"height_m": 1.8, "mass_kg": 64, "strength": 1.0, "shoulders": 0.95},
  "weapon": {"kind": "club", "mass_kg": 3.5, "len_m": 0.95, "hands": 1},
  "persona": {"aggression": 0.95, "recklessness": 0.9, "rot": 0.7, "dead_arm": false, "limp": 0.3, "tempo": 0.95},
  "verbs": [ {"verb": "overhead_smash"},
             {"verb": "flail_combo", "swings": 4},
             {"verb": "lunge_grab", "variants": [{"suffix": "slow", "tempo": 1.2}, {"suffix": "far", "reach": 1.2}]},
             {"verb": "delayed_swing", "chain": 1.0} ] }
```
- `body` / `body_params` / `weapon`: as in a move spec. A weapon with mass >= 12 kg or len >= 1.4 m is a "greatweapon"
  (wide stance, the greatweapon timing bands and norms), otherwise "sword" class. `hands` 1 frees the left hand (grabs).
- `persona` (all optional; defaults aggression 0.5, the rest 0, tempo 1):
  - `aggression` 0..1: commitment (0.7 + 0.6 a) and exaggeration (1 + 0.3 a), a longer step-in toward the victim
    ((0.12 + 0.22 a) x height/1.8 m), a shorter weapon window, a bigger stumble;
  - `recklessness` 0..1: joint limits wider (ball x (1 + 0.12 r), hinge x (1 + 0.1 r)), joint strength x (1 + 0.3 r),
    strike drive gain x (1 + 0.25 r), arm force cap x (1 + 0.6 r);
  - `rot` 0..1: the free arm (one-handed weapons) loses stiffness ((1 - 0.75 rot)^2) and strength, and the free arm and the
    neck twitch (a deterministic spiky signal);
  - `dead_arm` true: the free arm hangs (stiffness x 0.03); do not combine with lunge_grab;
  - `limp` 0..1: the left hip, knee and ankle lose up to half their strength;
  - `tempo` 0.5..2: scales the wind-up, hold, stumble and recovery frames (> 1 slower).
- `verbs[]`: `{verb, name?, suffix?, tempo?, reach?, chain?, swings?, variants?}`. `tempo` multiplies the persona tempo;
  `reach` (0.6..1.6) scales the attack range (the victim distance); `chain` (0..2, default 1.5) is the frames between
  kinetic-chain links; `swings` (3..5) is for flail_combo (default 3 + round(2 x aggression)); every entry of `variants`
  overrides fields of its verb and needs a `suffix` (the clip is `<verb>_<suffix>`). Mirror variants are not built yet.

**Verbs** (the attacker stands at the origin facing +Z; the victim, a 1.8 m stand-in with its head at 1.67 m, stands at
(0, 0, range) where range comes from the arm + weapon reach; strike targets are relative to the victim):
- `overhead_smash`: windup (raised over the head through a via control pose) -> hold (still) -> strike through the head
  with a step-in -> follow into the ground at its feet (the blade bites) -> stumble (the rear foot catches) -> recover.
- `flail_combo`: short windup + 2-3 frame hold, then 3-5 chained swings `flail1..N` alternating down-left through the
  head and up-right through the chest, the feet stumbling in, the last one overhead into the ground; gaze is free in the
  flail beats.
- `lunge_grab`: blade drawn back at the hip and the free hand reaching (the telegraph) -> `lunge` (a long step in, the free
  hand on the throat) -> `strike2` (the thrust through the gut while it is held) -> follow -> stumble -> recover.
- `delayed_swing`: a long windup to a cocked pose high over the right shoulder -> `delay` (an 18-frame still, staring
  hold: the FromSoft timing trick) -> a snap strike diagonally through the neck -> follow -> stumble -> recover.

**Move-spec fields the compiler emits** (also usable by hand in any move spec): `victim` [x, y, z] (feet); `chain`
(frames between links); `persona` {...}; target `hand_l` (free-hand IK goal) and `weapon_via` (a control pose the
beat's path bends toward). Beat names with meaning: `windup`, `hold`, `delay` (coil), `strike*`, `flail*`, `lunge`
(strikes: the chain fires), `follow` (carries, no braking), `stumble`, `recover`.

**Physics added in AN-A2:** the head locks on the victim's head in every key (not in flail beats); in a strike each
link (feet, hips, chest, shoulder, elbow, wrist + weapon) starts `chain` frames after the one before it; the root assist
braces the coil (stiff), drives the hips in the strike with almost no damping and lets the follow carry (no braking);
the wind-up decelerates into the hold (a beta(3,4) ease plus a strength-capped acceleration feed-forward); a blade that
touches the ground is pinned where it bit (inelastic) until the recovery lifts it. The hit-stop is playback metadata
(`events.hitstop` = [frame, extra frames held]); clips are never frozen, so there is no post-freeze pop (clip format 2).

**Norms** (every threshold, one table): defaults in `solve::Norms`; pass `{"norms": <path | object>}` to any animator
call to override keys; `animator.norms` returns the table. Keys: foot_slide_m, pop_deg, grip_r_m, grip_l_m,
windup_reach_frac, telegraph_ratio, hold_drift_mps, pen_body_m, pen_weapon_m, miss_m, contact_mps_great,
contact_mps_sword, contact_of_peak, com_push_m, chain_slack_frames, gaze_mean_deg, gaze_max_deg, strike_windup_ratio,
punish_great, punish_sword, and the bands `great|sword`.`windup|hold|strike|recovery|delay`.`lo|hi` (frames).
`solve::score(model, spec, clip, norms)` returns every metric {name, value, limit, max, intent, dist} with the total
distance (0 = meets every norm, what a tuner minimises) and the intent score 0..1; `solve::run_with(spec, norms)` is pure
(~80-130 ms).

**Intent checks** (scored; any miss is a FAIL that reads `fishing: ...`): `intent_miss_cm` (the tip path passes through
the victim's body axis within its 0.24 m radius + miss_m), `intent_contact_mps` (tip speed there, per weapon class),
`intent_contact_of_peak` (contact at >= 60% of that swing's peak), `intent_com_push_m` (the body's centre of mass, weapon
excluded, travels toward the victim over the commit beats), `intent_chain_inversion_frames` (hips, chest-on-hips,
shoulder, elbow and wrist joint speeds peak in order within chain_slack_frames), `intent_gaze_mean_deg` /
`intent_gaze_max_deg` (head forward vs the victim's head, flail beats excluded), `intent_strike_windup_ratio`,
`intent_punish_frames` (frames after the hit).

**Methods**
- `animator.moveset {enemy, out?, clips_out?, repeat? (2), videos? (false), norms?}` -> clips
  (`<out>/clips/<clip>.clip.json`, out defaults to scripts/out/animator/<id>), one index sheet `<out>/<id>_index.png`
  (a row per clip: hold end, contact, follow end, last frame; labelled with the intent score and PASS / FISHING / FAIL;
  the victim drawn in red-brown), one report `<out>/<id>_report.json` (per clip: frames, solve_ms, digest, deterministic,
  pass, fishing, intent_score, checks), and a summary. `videos: true` also writes one review MP4 per clip.
- `animator.verb {enemy, verb, ...entry}` -> the compiled move spec (inspect or hand-edit, then `animator.solve {spec}`).
- `animator.selftest` (CLI: `worldplanner --animator selftest`) -> {pass, tests}: every verb of a reckless built-in persona
  must have killing intent and be deterministic over 2 solves; an arm-only uncommitted poke must be a fishing FAIL;
  motion-check fails are listed as info.
- `animator.norms {norms?}` -> the norms table as JSON (write it out as a stub to start a standard file).

## Craft terrain (round C3: src/mesher/craft, src/target_match.rs)
With a craft medium on (`--medium craft`, `WP_MEDIUM=craft`, `look.medium {medium}`; `WP_CRAFT_TERRAIN=0` turns it off) the voxel
terrain is meshed as cardboard strata under felt: sheets `step` m apart, `boards` corrugated boards per sheet (liners plus a fluted
core at every cut, cavities as geometry within about 7 m of the camera, the same pattern from the shader past that), torn and
staggered edges, one felt piece per painted craft material with real thickness, rolled edges and pillowing, and a decay field that
is geometry (moth holes onto the board, sag, delaminated plies, char and curl, mould and tide lines). Semi-real is untouched.
Map data: `<map>/craft.json`, written at every edit. Every edit is one step on the editor History (`edit.undo` / `edit.redo`).
A shape is `x, z, r` (disc) or `rect: [x0, z0, x1, z1]` or `points: [[x, z], ...], w` (a band along a polyline), in world metres.
- `craft.info`, `craft.palette`: state; the craft materials (felt_moss, felt_olive, felt_orange, felt_rust, felt_ochre, felt_path,
  felt_cream, felt_charcoal, felt_mildew, kraft, chipboard, paper_white, paper_kraft, burlap, felt_red).
- `craft.paint {mat, shape}`: craft material per 0.5 m column (`mat: "none"` erases; unpainted columns follow their voxel material).
- `craft.decay {amount 0..1, mode: max|set|add|sub, soft m, shape}`: the decay field; pieces read it with `mesher::craft::decay_at`.
- `craft.region {rect?, tear, overhang, stagger, boards, board, felt_inset, sag}`: strata look of a rectangle (no rect: map-wide).
- `craft.step {step}`: the strata step (m, map-wide).
- `craft.sculpt {mode: raise|lower|flat|cliff, h, soft?, mat?, shape}`: terrain voxels (flat/cliff set the height h; cliff = steep).
- `craft.place {kind, x, z, params?, yaw?, tilt?, decay?, sink?, align?, s?, seed?, lift?}`, `craft.scatter {kind, n, area, seed?, max_slope?, min_y?, max_y?, spacing?, on?, not_on?, s?, yaw?: [lo, hi], tilt?: [lo, hi], params?}`:
  pieces on real ground (height and normal from the voxels; scatter rejects steep, out-of-band, too-close or excluded-material spots).
  Builder kinds (`craft.kinds`: C1 fabric, C2 rigid such as `cardboard_slab`) spawn at once through C1's dispatcher, seeded, with the
  decay field under them as their `decay` (or the `decay` param), and again whenever the map loads with the craft medium on (they need
  a craft boot: `--craft`). `knight` is the 0.9 m doll-knight scale cue (the AN1 mannequin scaled; `params.h`). `pompom_tree` and
  `cloud` spawn from `<map>/craft_kit.json` at the next load. A wall line, `craft.place {kind, line: [[x, z], ..], panel_w?, overlap?,
  h?: [lo, hi], crenels?: [merlon_w, merlon_h, period], params?}`, stands one seeded panel per `panel_w` along the polyline on the
  lowest ground under it (alternate panels 15 mm in and out) with merlons glued on each top.
- `craft.region {.., face: strata|panel, pitch?, panel_w?, peel?}`: `panel` wraps the region's faces in vertical corrugated panels
  (flutes at `pitch`, glued seams every `panel_w` and wherever the face turns a 16th, peeled liner patches by `peel` plus decay).
- `craft.water {level, shape}`: engine water (resin in the craft medium) filling the terrain up to `level` inside the shape; kept in
  craft.json and filled again on load.
- `craft.clear {what: paint|decay|pieces|regions}`, `craft.save`.
- `look.compare {target, cam: {pos, target | yaw, pitch, fov}, name, out?, shot?}`: renders the camera, writes `<out>/<name>_side.png`
  (target | render over their edge maps) and `<out>/<name>_metrics.json` (SSIM, structure SSIM of the edge maps, edge density,
  value and saturation means and histogram overlaps). Numbers guide; the rubric (tools/target_match/rubric.json) decides.
- Scenes: `python tools/target_match/scene.py A01|B13|all [--shots-only]` builds them with these calls only and saves the calls to
  `maps/<map>/build_calls.json`.

## goal (GOAL, the Lisp inside the engine; engine/ea_goal, manual engine/ea_goal/GOAL.md)
One method runs a Lisp inside the engine. Every method of this API is a function there (`(engine.status)`,
`(anim.check :clip "walk")`), what one call defines the next can use until the engine quits or a call says `reset`,
and processes (`defstate`, `go`, `suspend`) run once per engine frame. Inert until the first call: the Lisp is
started by it, never at startup. The same Lisp runs outside the engine as the `goal` program
(engine/ea_goal/README.md), which reaches the engine through this port as `wpctl` does.

| method | params | reply |
|---|---|---|
| `goal.eval` | `code` (Lisp text; every form in it is evaluated), `steps` (2000000; the step budget of each form), `reset` (true: a fresh Lisp world first; with no `code` it does only that) | `{value}` of the last form, with `printed` when the code printed something; `{reset: true}` for a reset alone |

- Errors: a Lisp error is an ordinary error reply. Its message is `[kind] line L, col C: text` and its hint is the
  Lisp's own; the code is -32602, or the engine's own code when a method called from the Lisp failed. A fault of the
  Lisp itself answers `[internal]`: a fresh Lisp world is started, what was defined is gone, the engine carries on.
- A form runs inside ONE frame, and so do the engine methods it calls. A method that needs several frames is
  refused there with kind `unsupported` (`engine.wait_ready`, `script.run`, `edit.undo`, `edit.redo`, `map.save`,
  `player.input`, `look.compare`, `game.wait_state`, `craft.sheet`, the captures): call those directly. A form
  that does not end stops with `[limit] step budget exceeded`.
- Processes advance once per frame on the capture clock: only on world-ready frames, so the frozen frames of a
  capture never move them. Each may take 200000 steps a frame. One that fails or runs away is stopped, the others
  and the engine carry on, and the reason is in `(process-errors)` and in the engine log as `goal: ...`.
- The reply of `goal.eval` is under the cap like any other (`limit` raises it); what an engine method answers to
  the Lisp is not capped. A value nested deeper than 127 levels is the error `[limit]`, never `null`.

```
wpctl goal.eval '{"code":"(+ 1 2)"}'
{"id":1,"jsonrpc":"2.0","result":{"value":3}}
wpctl goal.eval '{"code":"(defun twice (x) (* 2 x)) (twice 21)"}'
wpctl goal.eval '{"code":"(-> (rig.describe :rig \"mannequin\") bones)"}'
wpctl goal.eval '{"code":"(define n 0) (defstate counting (thing) :code (behavior () (loop (set! n (+ n 1)) (suspend)))) (process-spawn counting) (processes)"}'
wpctl goal.eval '{"reset":true}'
```

## mason (free-form level building; src/mason.rs and src/mason/)
A level is a list of pieces, not voxel cells. Pieces that touch are fused into one solid and skinned with one closed
surface (0.125 m cells), so a wall has no seams and a tower meets a wall with no joint. Cuts carve everything.
The hero stands on it and is stopped by it. Brought over from `D:\FableWorldPlanner` (branch engine) on 2026-11-13 and
extended here. Look: plain clay for now (no materials yet).

Order of work the tools are built for: lay the SHELL first (what a body stands on or is stopped by), then DRESS it
(what is attached to a shell and owns its own hole). Every built kind and every dressing has two types:
`"type": "standard" | "megalithic"` (megalithic = about six times the size, cyclopean joints; stair rises stay human).

- `mason.state {}` -> `{pieces, mode, h, chunks, verts, tris, skin_ms, undo, redo}`. Every mason call answers with it.
- `mason.set {"pieces": [..]}`, `mason.add {"piece"}`, `mason.remove {"index"}`, `mason.replace {"index", "piece"}`,
  `mason.clear {}`, `mason.undo {}` / `mason.redo {}` (exact: the piece list is the document), `mason.load {"path"}` /
  `mason.save {"path"}`, `mason.mode {"voxel": true | "h" | "lod"}`, `mason.focus {pos, lod}`,
  `mason.array {from, count, copies, step | radial}`, `mason.mirror {from, count, axis, at}`.
- A piece: `{"shape", "pos", "size", "rot": [yaw, pitch, roll] (deg), "round", "blend", "cut": true carves, "tint",
  "mat": "masonry" | "timber" | "rock" | "earth", "a", "b", "joint"}`. Shapes: `block`, `drum`, `cone`, `ball`,
  `arch` (`a` = head + opening width fraction, head 0 round / 1 pointed / 2 flat / 3 segmental; `b` = spring height
  fraction), `wedge` (`a` = where the apex is, -1..1), `pyramid` (`a` = ridge fraction, `b` = kept height: a frustum),
  `prism` (`a` = number of sides), `slab` (an outline in `pts`, x and z; `a` >= 1 swells it, see sketch), `lathe` (an
  outline turned round, `pts` = [radius, 0, height]), `opening` (a doorway solid, for cuts), `path` (`pts` = the foot
  line, a curve through the points; `size` = [width, height, 0]; `found` grows a foundation down).
- `mason.kinds {}` lists every kind `mason.make` knows. `mason.make {"kind", "type", ..}` lays a whole piece of level
  as ordinary pieces, one undo step; answers with the state plus `first` and `added`.
  - Level kit (kit.rs): `cave`, `cliff`, `boulders`, `trail`, `road`, `steps`, `wall`, `tower`, `door`, `window`.
  - Megalithic kit (mega.rs): `colonnade`, `bridge`, `gate`, `stairs`, `ziggurat`, `plinth`, `dome`, `vault`, `buttress`.
  - Shells (shell.rs; 70): floors and rooms `floor` (takes `outline`, `hole`), `plaza`, `platform`, `room`, `hall`,
    `keep`, `rotunda`, `apse`, `nave`, `cloister`, `courtyard`, `cells`, `crypt`, `undercroft`, `well`, `pit`; passages
    `corridor`, `gallery`, `sewer`, `canal`; defence `gatehouse`, `bastion`, `turret`, `tower` (`plan`: square |
    octagonal), `bell_tower`, `palisade`; supports and spans `pillar`, `pier`, `flying_buttress`, `lintel`, `arch`,
    `arcade`, `viaduct`, `aqueduct`, `plank_bridge`, `drawbridge`, `causeway`, `quay`; monuments `trilithon`,
    `monolith`, `obelisk`, `stone_circle`, `pyramid`, `tomb`, `altar`, `basin`, `headstone`, `portico`, `temple`,
    `arena`, `torii`, `pagoda`; timber `scaffold`, `stilt_platform`, `shack`; natural `root`, `ledge`, `natural_arch`,
    `cave_pillar`; `roof` (`style`: gable, shed, hip, pyramid, spire, mansard, flat, cone, vault, groin, dome,
    half_dome, onion); ways up `stair`, `grand_stair`, `l_stair`, `wrap_stair`, `switchback`, `spiral`, `ramp`,
    `ladder`, `lift` (ladder, lift and drawbridge are geometry only: nothing climbs or moves yet).
    Placing: `pos` + `yaw`, or `from` + `to` for kinds that span, or `pts` for kinds that run; `arc: {centre, radius,
    from, to}` stands in for `pts`.
  - `sketch {outline: [[x, y], ..], scale, mode: "extrude" | "revolve", depth, pos, yaw, base, swell}`: a side
    silhouette made solid. `extrude` = a slab of `depth`; `swell: true` makes it a body (thin at the outline, thick in
    the middle, full thickness at the ground). `revolve` = turned round its middle. `base` = the outline height that
    sits on `pos` (default: its lowest point).
- `mason.dressings {}` lists the 203 dressing names (each in both types). `mason.dress {name, on: piece index, u: metres
  along | at: [x, y, z], v: metres up, side: 1 | -1, every | count, from_u, to_u, type, scale}` puts one on a host;
  with no host: `{name, pos, yaw, depth}`. A door or window owns its hole: one call cuts the host and frames the cut.
  Megalithic is taken from the host when it is 5 m thick or has joints. A run (course, battlement, blind arcade ..)
  follows the whole host, curves included, and leaves room for a door or window that is ALREADY through the wall;
  a door added after a run still cuts whatever is beside it.
  Names: `window.{round|pointed|flat|segmental|lancet}.{1|2|3}.{plain|sill|frame|hood}`, `window.rose.{6|8|12}`,
  `window.quatrefoil|trefoil|grille|slit|cross|oculus`, `door.{head}.{plain|frame|orders|columns|pediment}.
  {single|double|portal}`, `niche.{head}.{plain|shelf}`, `alcove.{head}`, singles (pilaster, buttress, column, corbel,
  bracket, balcony, bartizan, oriel, machicolation, chimney, statue, sconce, bench, awning, shutters, ..), runs
  (`course.string|cornice|plinth|dentil`, `corbel_table`, `battlement.square|slit|stepped`, `parapet`, `balustrade`,
  `railing`, `arcade.blind.{head}`, `machicolation.run`, `ribs`), ruin (`ruin.broken_top|breach|rubble|overgrown`).
- The brush (brush.rs), in the editor: hold L and move the mouse over the ground: the picked piece is laid along the
  stroke as it is drawn; I = next piece, J = standard / megalithic, U = undo the stroke. `mason.brush {kind, type}`
  picks; its answer lists the 62 pieces a stroke can lay and how a stroke is read (follows the line / its two ends /
  its footprint / a spot and a size).
- The drawing pad (pad.rs), in the editor: F8 opens a window; draw crudely, press "Put it in the map": it lands where
  the middle of the view meets the ground, facing the camera; the size, thickness and turn sliders re-lay it in place.
  A drawing is read from the side (a solid shape, or turned round) or from above (any brush piece).
  `mason.pad {kind: "side" | "turned" | <brush kind>, type, full, pts: [[x, y], ..] (0..1, y down), span (metres across),
  depth, yaw, at: [x, y, z], place: true, clear: true, open}` does the same by command.

```
wpctl mason.make '{"kind":"wall","pts":[[6,2,30],[18,2,24],[30,2,30]],"height":8}'
wpctl mason.dress '{"name":"door.pointed.orders.double","on":0,"u":13}'
wpctl mason.dress '{"name":"battlement.square","on":0}'
wpctl mason.pad '{"kind":"side","pts":[[0.1,0.9],[0.5,0.1],[0.9,0.9]],"span":80,"depth":30,"at":[18,2,-40],"place":true}'
```
