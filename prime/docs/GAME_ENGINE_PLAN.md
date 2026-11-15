# World Planner -> launchable game engine (plan, 2026-11-05)

Goal: double-click a desktop icon, get our own title screen, load a map, play it, with settings that stick.
The editor stays one key or flag away. Speed and looks may never regress: every round passes the gates below.

## What exists (survey 2026-11-05)
- 58k lines of Rust on Bevy 0.20.1. The editor/builder is mature: voxels, streaming, far tiles, sky, fog, water, fire, grass,
  architecture kit, prefabs.
- Play mode already exists (`runtime.rs`, `character.rs`, `persistence.rs`, `play_game.bat`):
  - `--play`, F4 toggle, Escape to pause;
  - a skinned mannequin with 8 clips;
  - atomic level snapshots.
- Missing:
  - app states, a title screen, a loading screen and a settings menu;
  - release profile, packaging, app icon, a release build without a console window, panic logs;
  - gamepad support and an action map;
  - audio;
  - a game framework (checkpoints, interactables, triggers, level travel, save games);
  - shader warm-up (to prevent first-frame hitches).
- Hardware: 16 threads and an RTX 4090. A Bevy build fills every core, so only ONE build lane runs at a time.

## Decisions (user, 2026-11-05)
- **Local git:** baseline `976bff9` on master. The builder works in the `D:/WorldPlanner_lane` worktree (branch `lane`) and the
  lead merges it into master. Nothing is pushed.
- **Default start is a simple platform:** a flat grid platform with one cube, sky and sun (like a new Unreal level). It needs no
  terrain gen, no 200 MB cache and no far tiles, so boot is fast. The current mountain world stays untouched as the backup map
  "Starting Land (backup)" (`maps/b_mountain`), and the gates keep benchmarking it.

- **UI style = UDK 3 (UE3 editor), co-opted.** The user loves it. Reference: the running UDK (`D:/UDK/Custom/Binaries/Win64/UDK.exe`).
  Grab it any time with `powershell -File tools/udk_ref.ps1 -Name <tag> [-Front]`, which writes `docs/ui_ref/udk_<tag>_<n>.png`.
  Copy the layout and feel; draw our own icons and logo (never Epic's bitmaps or the Unreal logo).
  - **Main frame:** menu bar (File Edit View Build Play Tools Preferences Help); one row of small 16 px icon buttons (new/open/save,
    undo/redo, move/rotate/scale, World/Local, build, a green Play arrow = F4); a viewport toolbar row (view mode lit/unlit/wire, show flags).
  - **Left Modes toolbox:** a 2-column grid of square icon buttons under small section headers (our 9 modes and their tools).
  - **Content Browser:** charcoal panels with tabs; a left column (All Assets, collections, Packages tree with a filter box); a top
    filter strip (status, object-type checklist); a grid of big thumbnails with a type-coloured frame and the name below, and an
    orange selection border; a bottom strip (view mode, zoom %, tile size, sort by). Packages = our arch kit, rock kit,
    structures and prefabs.
  - **Status bar:** current map/level, selection info (tris/verts), and grid/rotation/scale snap values with toggles (VCB lives here).
  - Title/menus/loading screens use the same charcoal theme, so game and editor read as one product.

## Gates (run by `tools/gate.sh` at the end of every round; any FAIL blocks the merge)
1. **Build:** `cargo build --release` is clean (no new warnings in touched files).
2. **Bit-exact:** the six `golden_chunks` hashes are unchanged (voxels, water, meshes, grass, far tiles).
3. **Perf:** the bench on the mountain (`WP_NO_DEMO=1`) shows mean and p99 frame time within +3% of the G0 baseline, and RAM
   within +5%. Cold start and warm start times are logged.
4. **Look:** `--shots` from the fixed cameras plus one play-camera shot have PSNR at or above the G0 noise floor against the
   baseline images.
5. **Smoke:**
   - the release exe boots to the title screen;
   - New Game reaches play;
   - Escape > Quit exits with code 0;
   - nothing new in `logs/`.

## Objective 1: the Final Exam (user 2026-11-05: "make a game on the engine and do an official release ... that means making sure the engine is done ... think of it as a final exam")
**Engine 1.0 = everything a shipped game needs. The exam proves it: one simple game, built ONLY with the engine, released as v1.0.0.**

**Game 1 = "Course 1"** (user 2026-11-06: "build a mario 64 1-1 inspired level with enemies and a character that plays similar to mario, extra points for better than n64 graphics ... must be the same size as mario 64, with little collecting games and everything, music, sfx, the works"; then "style and aura get max points").

**SCORING: style and aura come first.** Art direction, mood, light, VFX, animation feel and music are judged ahead of feature count. Every round ends with a look check, and a feature that looks cheap is not done.

**Original, not a copy** (a hard rule): no Nintendo names, characters, art, music, sounds or level layout. We take the genre (3D collect-a-thon platformer) and the course's scale and density, nothing else.

**Scale:** the course matches a first SM64 course in proportion to the hero, about 85 hero-heights across. That is a playable area of about 150 x 150 m, a summit about 40 m up, and a hero 1.7 m tall.

**ART DIRECTION: the Craft medium** (user 2026-11-06: the first key art "looks very mobile app"; "be very intentional on design style ... tripleA nintendo vibe like a 3d yoshi world game"; "we are building an engine to counter unreals generic feel").
- **The world:** a handcrafted tabletop diorama brought to full scale. Felt meadows with stitched paths, corrugated cardboard cliffs with fluted edges, papier-mache hills, yarn-wrapped trees with pom-pom leaves, button flowers, glossy resin water, a crepe-paper waterfall, cotton-wool clouds hung on strings, and painted wooden props.
- **The camera:** soft warm studio daylight with bounce, gentle tilt-shift depth of field, and macro craft detail: stitches, cut edges, glue seams.
- **Palette:** buttercup, leaf green, sky blue, tomato-red accents and cream.
- **An engine feature, not a texture pack.** The Craft medium includes:
  - felt and wool shading (sheen, fuzz rim, fibre normals);
  - cardboard (fluting, cut-edge layers, paper grain);
  - papier-mache (painted newsprint);
  - yarn (strand normals);
  - resin water (glossy, with bubbles);
  - string-hung props;
  - a tilt-shift DOF post-process.

  Materials are data and generic, so any later game can use the medium.
- **Targets** in docs/targets/course1/craft/:
  - ingame.png: THE look target for the third-person view;
  - keyart.png: the layout;
  - hero.png: the turnaround;
  - enemies.png;
  - materials.png: the swatch board.

  The first targets in docs/targets/course1/*.png are SUPERSEDED.

**Course: "Sleeping Giant Meadow".** A huge friendly papier-mache and patchwork-felt giant sleeps on his back across a sunny valley:
- **his arm** is the bridge over the resin river;
- **his tipped-over knitted nightcap** is a cave;
- **his head** is the summit, with a flag;
- **his belly** is a grassy button-flower hill.

Around him: cardboard plateaus with a crepe-paper waterfall, floating button-and-spool isles tied to the sky, fenced felt paths and golden paper coins.

**Hero** (hero.png): a small explorer with a copper papier-mache lantern helmet (amber visor slit, felt sprout), a chunky knitted orange scarf with tassels, a teal felt coat with buttons and a satchel, felt mittens, and stitched felt boots with cardboard soles. The animation is procedural, with scarf secondary motion. The moveset is data-driven (the engine's Platformer Controller):
- momentum run with skid and turn;
- jump, a double/triple jump chain, long jump, backflip, side flip, wall kick, ground pound and dive;
- ledge grab, punch, sliding on steep slopes;
- a health ring of 8 wedges, and lives.

**Camera:** an auto-follow orbit with collision avoidance, manual orbit and zoom, recentre, and look-ahead.

**Collecting games:**
- gold paper coins (1), blue coins (5, from a switch) and 8 red coins;
- 7 **Suns**, each its own mission, picked on a mission-select screen:
  1. wake the boss on the giant's head;
  2. a race with an NPC;
  3. 8 red coins on the floating button isles;
  4. 100 coins;
  5. the secret inside the nightcap;
  6. the launch flower to the sky isle;
  7. free the caged friend.

**Enemies** (enemies.png):
- **Pinecone charger:** stomp it.
- **Cellophane jelly:** hops.
- **Yarn roller:** rolls down the paths.
- **Pom-pom puff turret:** shoots fluff seeds.
- **Boss, Box Warden:** cardboard boxes with a teapot head. Ground-pound its cracked lid 3 times.

**Audio:**
- SFX come from the engine's own synth, so they are first-party.
- Music is generated with ElevenLabs Music v2.5 through the user's Higgsfield account: about 17.4 credits per 2-minute track, at most 100 credits in total. That covers course, title, boss, cave and fanfare. Each track gets a row in the ledger.

**Exam rule:** the course is data (map, game.json and behaviour data). The genre systems (controller, camera, behaviours, pickups, objectives, HUD, audio) are generic ENGINE features. Any course-specific code in `src/` fails the exam.

**Two build lanes** (from 2026-11-06), with one gate at a time through the gate.sh lock:
- **Lane A** (D:/WorldPlanner_lane), the gameplay core: R3 fix, then A1 Platformer Controller and camera (with a test gym), then A2 enemies and the behaviour kit, then A3 pickups, objectives, HUD, mission select and saves, then A4 game feel.
- **Lane B** (D:/WorldPlanner_lane2), support: B1 audio engine, SFX synth and music, then B2 package, AppData, crash report, icon and version, then B3 building Course 1 through the API, then B4 the RC and the exam.

**Exam rubric** (all 12 must pass on the release build):
1. **Launch:** double-click the exe and get the title in <= 5 s, in game <= 15 s cold / <= 5 s warm. A loading screen shows real progress. No console window, our own icon.
2. **Menus:** New Game, Continue, Settings, Credits and Quit, plus a pause menu. All of them work with a gamepad.
3. **Play:** start to finish with no dev keys. Save and Continue survive a restart; death and respawn work; the win screen appears.
4. **Settings:** resolution, window mode, vsync, fps cap, quality presets, volumes, sensitivity and rebinding, saved in `%APPDATA%`.
5. **Input:** keyboard and mouse, Xbox pad and DualSense.
6. **Audio:** music, ambience, footsteps by material, fire/water loops and UI sounds.
7. **Performance** (dev PC, 1440p High, play bench):
   - p99 frame <= 16.7 ms;
   - no hitch over 50 ms after loading;
   - RAM within budget;
   - a 30-minute soak with no crash and memory growth under 5%.
8. **Robustness:** a panic writes a crash log to `%LOCALAPPDATA%`. Alt-tab, minimize, a resolution change and a monitor change are all survived.
9. **Package:** the v1.0.0 zip runs from any folder and in Windows Sandbox (a clean machine), uses no repo paths and works from a read-only install folder.
10. **Legal:** THIRD_PARTY_LICENSES, an asset ledger that is 100% sourced (no Epic/UDK/NC content), a credits screen and a readme.
11. **Release:** git tag `v1.0.0`, release notes and SHA-256 checksums.
12. **Sign-off:** the user plays it start to finish and says pass.

**Later decisions** (only the user can make them):
- **Where to publish:** a zip, itch.io or Steam. Steam means a fee and Steamworks.
- **Code signing:** it is paid.
- **Off-machine backup.**

Publishing happens only with the user's OK.

## Engine focus (user 2026-11-06 ~09:20: "STOP BUILDING THE GAME FOR NOW" / "FOCUS ON ENGINE DEV FOR NEXT 8 HOURS")
Course 1 is paused. A2 (enemy roster plus behaviour kit) is parked on tag `a2-parked`, unmerged. Engine rounds run
in two lanes plus the Keeper, one heavy job at a time (tools/heavy.sh). Briefs live in D:/WorldPlanner_bench/briefs/.

| Round | Lane | Work |
|---|---|---|
| E1 | A | **World Build API:** build.place/remove/move/list/catalog, build.shape (SDF primitives, also in blocks.json `sdf`), build.path, build.water, terrain.sculpt/paint, build.ruin, build.hash; one undo step per call; deterministic; save and reload exact |
| E2 | B | **Medium system at zero cost when off** (lazy assets, shader def), then merge the Craft medium; try the real K1 fix |
| E3 | B | **G3 packager:** tools/package.ps1 to dist/, writable data in AppData, icon and version, licences and ledger enforced, a dist smoke test in the gate |
| E4 | A | **G4 settings + G6 input:** settings.json, quality presets applied live, action map, gamepads, rebinding |
| E5 | A/B | **G7 game framework, generic:** triggers, interactables, checkpoints, save games, level travel; take A2's generic behaviour kit (not its roster) |
| E6 | B | **Sky Builder v1** (lean) |
| AN1-AN4 | A/B | **Animation Kit** (docs/ANIMATION_KIT.md): rig format, solver, beats clips, checks and sheets (AN1); auto-rig (AN2); locomotion generators, state machine, retarget (AN3); physics and hit reactions (AN4). No generative AI |
| E7 | B | **Craft medium family** (user 2026-11-06: "lots of craft styles and have some that have that demonsouls decay on it so we can make some edgy versions"). Style targets in D:/WorldPlanner_bench/style/craft/: A = bright craft looks (felt, paper-cut, knit, patchwork, origami, clay, wooden toy, cardboard, burlap...), B = Craft Decay looks (moth-eaten felt showing its backing, water-stained warped cardboard, charred paper, mould, unravelled yarn, rust, spilled stuffing; the ruins of an ambitious fallen kingdom). Each look is a medium preset (data file plus shared shader classes), plus a decay layer that works on any craft look. Model first, then materials, then the grade. One target at a time, gated by a side-by-side with the target. **Mesh bar (user: "make sure we have super high quality meshes ... dont cheap out"):** see E7a |
| E7a | B | **Craft mesh kit, hero quality** (before any E7 look). Real geometry for every defining form, never a flat card with a texture: felt sheets with real thickness and soft rolled edges; stitches as real thread (twisted swept tubes through the cloth); cardboard as plies (two liners plus a fluted core, visible at every cut and tear); yarn as multi-ply helical strands and knit as real stitch loops over a designed mass; paper with real folds and creases; pom-poms as strand shells; buttons, pins, needles, wax drips, stuffing as volumes. Decay is geometry too: holes cut through with the backing modelled behind, fraying as real fibres, char as curled thinned edges, water damage as warp and sag, stuffing spilling out. Builders are deterministic Rust (the src/arch pattern), one unique mass per piece (no copy-paste walls). Detail is baked from the high mesh into normal, AO and height maps so far LODs keep it. LOD: extend src/arch/lod.rs from 2 levels to N (LOD0 hero up to ~250k tris, then 3 to 4 levels plus an impostor), crossfaded, with on-screen facet error under 0.5 px. Hanging threads, banners and torn cloth move with springs (src/anim/spring). Gate per piece: close-ups at 0.3, 1 and 5 m (no visible facets on curves, stitches read raised, flutes read at edges) beside a crop of its target, and G3 holds with a full dressed scene |
| K4+ | Keeper | Stability, memory and perf, permanent |

## Execution order (rounds; one builder lane; this list wins over the milestone numbering). Re-ordered 2026-11-05 for the Final Exam.
| Step | Work | Exam checks it serves |
|---|---|---|
| 1 | Rounds 1 and 1b (done): G0 profiles and gates, platform start level | - |
| 2 | A1a (running): deterministic capture, interleaved A/B perf gate, camera sanity | gates for every round |
| 2b | A1 Agent API: `--serve` JSON-RPC, `wpctl`, capture modes, contact sheets, GIFs (how I build Game 1). A0 World Sight is PARKED ("ignore sight for now") | 3, 9 |
| 3 | G1 app states and G2 launch: title, loading with progress, pause, no console, panic log, icon | 1, 2, 8 |
| 4 | G3 package plus `%APPDATA%`/`%LOCALAPPDATA%` data: **first desktop build**. A dist smoke test is added to the gate from here on | 9 |
| 5 | G7 game framework, data-driven: spawn, rest points, interactables (doors, levers, lifts), triggers, hazards (fall, water, cold), death and respawn, pickups, win screen, save games | 3 |
| 6 | G6 input (action map, gamepads) and G4 settings | 4, 5 |
| 7 | G8 audio: buses, settings, footsteps, loops, UI; sources generated or the user's, with credits confirmed first | 6 |
| 8 | Sky Builder v1 (lean): Game 1's sky is built with it | look |
| 9 | **Game 1 build:** map plus game.json through the engine only, in playtest loops (my captures, then the user's runs) | 3, 12 |
| 10 | G5 smooth runtime plus guardrails: warm-up, budgets, hitch detector, soak test, quality presets | 7 |
| 11 | G9 polish and G10 ship: play look pass, licences, asset ledger, credits, Windows Sandbox clean-machine test, v1.0.0 RC | 9, 10, 11 |
| 12 | **Final exam run:** all 12 checks, then the user's sign-off, then publishing with the user's OK | all |
| after | Exam 2 (combat), A2-A6, G3b UDK 3 editor UI, Sky Builder v2, Wizard Spells, Styles/Mediums | Engine 1.x |
| any | Off-machine backup (needs the user's OK) | 11 |

## Known issues
- **K1 (found in round 3, 2026-11-06): near-camera shading depends on early entity ids.**
  - In an engine `--shots` boot, registering anything early (a resource, the states, or 6 empty entities) shifts entity ids, and objects within about 10 m of the camera render darker. arch_court drops to 14.1 dB.
  - The exact pass is unknown; suspects are light/shadow selection order and EntityHashMap iteration.
  - Round 3 works around it: GamePlugin is inert in engine boots.
  - The real fix lands in the Craft-medium lighting round (B2): find the order dependence and make it deterministic. A GAME boot can show the same randomness.
  - E2 probe: it is the sun's cascaded shadow maps (dropping them makes pad 0 vs pad 6 identical, 97.5 dB; SSAO, TAA and contact shadows ruled out). Details and next steps: docs/KEEPER.md "K1 near-camera shading".

## AI-native toolkit (user 2026-11-05: "an ai driven game making engine ... should not be human centric but designed optimally for ai to build the best quality work it can")
Design rule: every capability is a **command first** (scriptable, deterministic, reported as compact JSON), and a human UI second. The AI's
loop is propose > build > capture > score > refine. Each tool exists to make one step of that loop exact and cheap in tokens.
- **A0 World Sight: whole-project awareness**, PARKED 2026-11-05 ("ignore sight for now"); do not build until the user un-parks it (user 2026-11-05: the AI "only gets a small piece of the project and misses 60% of
  it or more and makes improvements based on flawed camera shots"). The AI must never judge the project through a keyhole.
  1. **Atlas:** an orthographic top-down render of the WHOLE world at a fixed m/px with a grid (A1..Z26, 64 m cells). It has
     layers for lit, height, material-id, object-id and area-id, so one image is the whole map and "K14" names a place exactly.
     Zoom levels work like map tiles: world > region > area > room.
  2. **Project index (text):** a fixed-size hierarchical digest of everything: areas (bounds, purpose tag, piece counts, budgets,
     last-changed sha, check results), structures, lights, markers, paths, prefabs, materials. It drills down on request and is
     always complete at the summary level, so nothing is "off camera".
  3. **Coverage, not snapshots:**
     - Views are generated systematically. Player-eye cameras go along the navmesh and at every entrance, landmark and
       sightline; overhead obliques cover every cell.
     - A **coverage map** records which surfaces were seen at adequate texel density.
     - A review is not complete below 95% coverage of the touched cells, and uncovered cells are listed by grid name.
  4. **Camera sanity** (no flawed shots): every capture carries metadata (pose, FOV, visible object ids, % sky, % occluded,
     near-clip hits, subject screen share). Shots are rejected automatically when the camera is inside geometry or water,
     the subject covers less than 30% of the frame, the shot is mostly sky or wall, or the subject is occluded.
  5. **Review ledger:** every cell and view has a status (last reviewed sha, scores, open issues). Work queues come from the
     stale or unreviewed cells, so the AI cannot silently skip 60% of the map. "Done" means every cell is reviewed at the
     current version.
  6. **Change blast radius:** each edit records the cells and views it affects. Only those are re-captured and re-checked,
     which keeps the token cost small while the picture stays complete.
  7. **Issue heat layers:** every A2 check is rasterised onto the atlas (floating pieces, darkness, repetition, texel density,
     budget, unreachable). One picture shows where all the problems are.
  8. **Numbers over pictures:** the AI decides on measured facts (door widths in area X, path slope profile, sightline
     spawn > boss gate, light levels per room). Pictures confirm the facts; they don't replace them.
- **A1 Agent API and observability:**
  - **Interface:** `worldplanner --serve` (JSON-RPC on localhost) plus a `wpctl` CLI; `.wps` scripts become a thin layer over it.
  - **Namespaces:** `scene.* build.* terrain.* arch.* model.* anim.* sky.* render.* check.* ref.* asset.*`.
  - **Transactions:** checkpoints, undo and redo.
  - **Structured errors:** with fix hints.
  - **Token caps:** output is capped (counts and top-N, never dumps).
  - **Determinism:** fixed timestep, seeded RNG everywhere, pinned system order (the round 1 G4 lesson), headless or hidden window that never steals focus.
  - **Captures:**
    - any camera;
    - modes: lit / albedo / normal / depth / material-id / object-id / wireframe / overdraw / light-only;
    - region zoom;
    - contact sheets and GIF/strip recording at a chosen size.
  - **Queries:** `scene.digest` (a text summary of what is where), raycast, bounds, "what is at pixel (x, y)", visible-set from a camera.
- **A2 Checks and scores** (all JSON):
  - **Map Check:** navmesh walkability and reachability between marked points; scale sanity (doors, steps, rails); floating or penetrating pieces; z-fighting; texel-density spread; tiling/repetition detector; light-level histogram (too dark / blown); budgets.
  - **Image vs target:** SSIM, edge and silhouette IoU, palette distance, composition (horizon line, mass balance).
  - **Experiment runner:** parameter sweeps into scored contact sheets, A/B, auto-bisect of regressions.
- **A3 Maps as recipes:**
  - A map is a chain of stage files, each a deterministic recipe: area graph > layout > landform > paths > structures (arch kit and structure generators with parameters) > dressing > light.
  - Any stage can be regenerated without touching the ones above it.
  - Recipes are diffable text, and the voxel edits on top of them are kept as layers.
- **A4 Models as recipes:**
  - An in-engine modelling DSL: SDF/CSG, lathe, sweep, extrude, bevel, voxel sculpt, kit composition.
  - Automatic UV, LOD, collision and material slots.
  - Multi-view silhouette and shading scores against reference images.
  - A clean-up pipeline for generated meshes (remesh, decimate, delight textures) and texture checks (seams, tiling, PBR value ranges).
- **A5 Animation as data:**
  - Rigs with key-pose tracks and Biped-style key types (planted / sliding / free), IK and a contact solver, TCB in-betweening, retarget.
  - Metrics: foot slide, jerk, floor penetration, balance (COM over support), weapon-hand grip.
  - Reference pose matching against sprite or video silhouettes.
  - Headless GIF/strip renders with fixed cameras.
- **A6 Provenance:**
  - Every asset records its recipe, seed, tool versions, references, scores and the licence of its inputs (feeds the G10 asset ledger).
  - Rebuild-from-recipe is tested in CI.

## Milestones (in order; each is one or more worker rounds)
| # | Milestone | Done when |
|---|---|---|
| G0 | Baseline + safety | Release profile (thin LTO, codegen-units 1, unwind kept so panics can be logged, debug symbols split). Baseline bench, hashes and shots are recorded under `D:/WorldPlanner_bench/g0/`. `tools/gate.sh` prints PASS/FAIL per gate. |
| G1 | App states | `AppState` = Boot > Loading > Title > InGame{Playing, Paused} plus Editor. Systems are gated by state, so editor systems never run in a game session. The exe defaults to the game; `--editor` (or F4 from a dev build) opens the editor. |
| G2 | Launch experience | Title screen (our own art: a live mountain vista behind it), Continue / New Game / Load Map / Settings / Quit. A loading screen with real progress (terrain cache, streaming ring, pipeline warm-up). Release build has no console window (`windows_subsystem`); logs and panics go to `logs/`; app icon; window title and version. |
| G3 | Package | `tools/package.ps1` writes `dist/WorldPlanner_<ver>/` with the release exe, the assets actually used and the chosen maps, plus a desktop shortcut. It is tested from the dist folder (cold start time, no repo paths used). **First launchable build for the user.** |
| G3b | UDK 3 editor UI | A `ui_theme.rs` egui theme (charcoal panels, UDK spacing and fonts) used everywhere. Editor relayout: menu bar plus icon toolbar with Play, left Modes toolbox, a dockable Content Browser for every catalogue, status bar with snaps. Same tools and hotkeys, nothing lost. Side-by-side shots against `docs/ui_ref`. |
| G3c | Sky Builder | Sky Studio (K) grows into a sky BUILDER: no fixed skies, the user builds them. Everything is procedural or painted, our own, and animated live at ≤ 0.2 ms.<br>**Layer stack (UDK-style panel):**<br>- gradient (zenith, horizon, ground, sun-side warmth);<br>- sun and moon bodies: size, colour, halo, corona, moon phase; click-drag them on the sky;<br>- stars: density, brightness, colour spread, twinkle; paint a galaxy band with a brush;<br>- cloud layers: each with a type (cumulus, stratus, cirrus, storm cell, fog bank), altitude, painted coverage, density, softness, silver-lining light and self-shadow, and its own wind (drift and billow);<br>- weather cells: painted rain, snow and lightning flashes;<br>- haze (exists).<br>**Tools:**<br>- coverage brush (exists, extended);<br>- **Cloud Stamps** (cumulus tower, anvil, wisps, bank; rotate and scale like build stamps);<br>- **Flow brush** (paint the wind so clouds stream around peaks);<br>- smudge, erase, eyedropper.<br>**My Skies:** a library of named skies, blendable per level or area.<br>v2 adds time-of-day keys on every parameter and the 24 h cycle. |
| G3c-old | (superseded) UDK-style day-cycle sky | Four keyframes (Morning, MidDay, Afternoon, Night) matched to UDK 3's template skies: zenith-to-horizon gradient, soft lit cumulus dome, sun disc and glow, horizon haze, matching fog, sun and ambient colours; the night key adds a moon and stars. Blends continuously over a 24 h cycle with time-of-day in settings and the editor, and keeps the hand-painted Sky Studio. Our own cloud art. Side-by-side with `docs/ui_ref/sky_*.png`; sky cost ≤ 0.2 ms. |
| G4 | Settings | Graphics (resolution, window mode, vsync, fps cap, render scale, shadows, view distance, grass density, AA) and quality presets, audio volumes, controls (sensitivity, invert, rebinding). Stored in `%APPDATA%/WorldPlanner/settings.json` and applied live. The "High" preset equals today's look exactly (gate 4). |
| G5 | Smooth runtime | Pipeline/shader warm-up behind the loading screen; no first-visit hitches while streaming (p99 gate in play); frame pacing at the fps cap; play-camera perf bench added to the gate. |
| G6 | Input | Action map (keyboard/mouse plus gamepad, DualSense and Xbox via gilrs); menus navigable by pad; rebinding UI. |
| G7 | Game framework | Spawn points from markers, checkpoints (rest-and-save), interactables (doors, levers, lifts), trigger volumes, level travel between maps. Save games (player plus world flags) kept separate from authored levels (reusing the `persistence.rs` snapshot code). Hooks only; game design stays the user's. |
| G8 | Audio | Bus mixer (master/music/sfx/ambient) tied to settings; footsteps by material, wind by altitude, water and fire loops, UI sounds. Sound sources are the user's or generated, with credits confirmed first. |
| G9 | Ship polish | Play-camera look pass (tonemap, exposure, AO and bloom matched to the editor's best shots); credits/about; versioned zips; a crash-report text file. |

## Performance guardrails (the engine forces optimized games; grows G5, lands before G7)
1. **Budgets as data:** `budgets.json` per target tier (Min / Deck / Recommended / High): frame ms, GPU ms, draw calls, triangles,
   shadow-casting lights per area, VRAM, RAM, streaming upload ms per frame, props/particles/voices per chunk.
2. **Live budget HUD** (UDK `stat unit` style): Frame / Game / Render / GPU ms, plus a green/amber/red bar per budget, in the editor
   and as an in-game console toggle.
3. **Map Check** (UDK style): a panel listing errors and warnings with click-to-focus. Examples: over-budget areas, overlapping
   shadow lights, prop density per chunk, oversized textures, unreferenced assets, missing far-tile/LOD data, unbounded prefabs.
   Placement tools warn at the moment a cap is crossed.
4. **Package refuses to ship errors:** `package.ps1` runs Map Check plus a scripted fly-through per map at the Min tier. Any error,
   or p99 over budget, fails the package.
5. **Cook step:** nothing raw ships. Textures become BC7/BC5 with mips (KTX2); 8k+ loose PNGs are packed into a few archives (Windows
   file-open and Defender cost); terrain/far-tile caches are prebuilt; shader/pipeline warm-up lists are recorded per map.
6. **Time-sliced runtime:** streaming, meshing and simulation get per-frame ms slices from a scheduler and are deferred when over.
   No I/O on the main thread. A hitch detector logs any frame over 2x budget with its top systems (Tracy build for detail).
7. **Min-spec preview in the editor:** "Preview as: Min / Deck" applies that tier's render settings and VRAM cap, so a 4090 can't
   hide problems.
8. **Auto quality on first launch** (GPU, VRAM and a 5 s probe pick the preset), plus optional dynamic resolution to hold the fps target.
9. **Windows specifics:**
   - Discrete GPU on hybrid laptops: export `NvOptimusEnablement` and `AmdPowerXpressRequestHighPerformance`.
   - High-resolution waitable timer for an accurate fps cap.
   - DXGI flip-model present (VRR, low latency), borderless by default.
   - Per-monitor-v2 DPI manifest.
   - mimalloc global allocator (bench it).
   - Task pools sized to physical cores.
   - Shipping builds with validation, hot-reload and file watchers off.
   - Pipeline cache on disk where the backend supports it.

## Styles: our identity (user 2026-11-05: "the opposite route" from the Unreal look)
> **Engine aim (user note): this engine aims to turn ALL game styles into souls-likes.** Any look, pixel, paper, sketch, yarn or
> semi-real, carries FromSoft-style worlds, weight and atmosphere. (Brainstorm notes below; nothing is approved to build yet.)
- **The problem:** Unreal games converge on one look. It comes from:
  - the same scanned assets (Megascans) and the same GI;
  - the ACES filmic curve and auto exposure;
  - soft TAA/TSR smear;
  - the same post stack (bloom, lens flare, chromatic aberration, lens dirt, grain);
  - orange-teal grading and shallow DOF.
- **Our answer:** a style system. The current **Semi-Real** look is the default. Next to it sit curated **artistic styles that are not corny**: grounded in painting and print traditions, applied *on surfaces in world space* (so strokes and hatching stick to the stone and never swim like a screen filter), subtle by default, never gimmicks (no thick black outlines, no Instagram-filter blur, no fake pixelation).
- **A style is a data file** (`styles/<name>.json`), blendable per map, area or time of day. It sets:
  1. **Tone and colour:** its own tone curve (no stock ACES), split toning, saturation per luminance band, an optional curated palette (OKLab LUT, soft).
  2. **Light response:** wrap and terminator softness, optional soft banding, *coloured* shadows and ambient, rim and specular shape.
  3. **Surface medium:** world-space brush, hatching or wash driven by light and curvature (tonal art maps), edge darkening, pigment granulation.
  4. **Lines (optional):** thin, shadow-coloured, only at silhouettes and creases, fading with distance.
  5. **Atmosphere:** matte-painting depth bands (aerial perspective in layers), fog colour per band, a sky treatment.
  6. **Image:** crisp by default (sharpened TAA or SMAA). No chromatic aberration or lens dirt unless a style asks for it. Temporally stable grain, paper or canvas.
  7. **FX and UI:** particles and menus restyled to match.
- **Mediums** (user's direction, 2026-11-05: "paper mache games, or sketched style, or yarn arts and crafts, and especially pixel art"). A medium means the world is *made of* the material, not filtered to look like it. Each one is a shader set, a geometry treatment, an FX set and optional prop variants, mapped per voxel and kit material (stone becomes grey paper, grey felt or pixel stone):
  - **Pixel (first):**
    - low internal resolution with integer upscale and nearest filtering;
    - camera snapped to the pixel grid, with sub-pixel compensation so pixels stay stable while moving;
    - a palette LUT, with optional ordered dither;
    - 1 px outlines in a darker shade of each surface, from depth and normal edges;
    - crisp banded light;
    - point-sampled pixel textures (PixelLab), a pixel-scale UI.

    Voxels and pixels pair naturally, and it renders *cheaper* than Semi-Real.
  - **Papercraft / papier-mache:**
    - faceted surfaces, paper fibre, folded crease light, cut edges with real thickness;
    - layered card cut-outs for foliage, clouds and water;
    - backlit paper translucency, deep contact AO;
    - papier-mache lumps with newsprint strips and glue sheen;
    - an optional stop-motion step (animate on twos).
  - **Sketch:** world-space graphite hatching (tonal art maps), paper grain, wobbling pencil silhouettes and crease lines that stay stable, eraser highlights, sepia or white paper with sparse coloured-pencil accents.
  - **Yarn / felt / crafts:**
    - knit and felt surfaces with fibre fuzz (shells or fins, budgeted), stitched seams as outlines;
    - buttons and beads, crochet water, felt flames and smoke;
    - soft craft-table light.
  - **Later:** clay (stop-motion fingerprints), woodcut/linocut, stained glass, carved wood, origami.
- **Painterly launch candidates** (each needs an approved *style frame*, a target image of the same scene, before any code; "target first"):
  - Semi-Real (today);
  - Oil Chiaroscuro (Baroque light, deep warm/cool shadow);
  - Engraving (Doré-like hatching in the shadows, limited ink palette);
  - Fresco (matte mineral pigments, chalky soft light);
  - Moonlit Wash (watercolour granulation in shadow, ink edges);
  - Ashen (near-monochrome, one accent hue, high tonal drama).
- **Gates:**
  - Semi-Real stays pixel-equal to the baseline (gate 4).
  - Each style's full post and surface cost is ≤ 1.0 ms at 1440p on the Recommended tier.
  - A/B shots against its style frame.

## Wizard Spells (the look toolbox; user: "these men of early gaming were wizards")
Cheap depth and detail from the UE3-era bag of tricks. Each spell ships with a budget line and A/B shots.

**In the editor:** a **Wizard Spells** menu on the UDK-style menu bar, plus a **Spellbook** panel styled like the Content Browser. It
has one tile per spell showing the spell's live cost (ms / MB, from the budget HUD). Each spell can be toggled and tuned per
material, area or map, and Map Check flags a spell that runs over budget.

**Spell names** (working names; the technical name stays as the subtitle):

| # | Spell | Technique |
|---|---|---|
| L1 | Thrift of Mips | Texture streaming plus BC compression |
| L2 | Stone Illusion | Parallax occlusion mapping |
| L3 | Thousand Faces | Detail textures plus anti-tiling |
| L4 | Mark of Ages | Decals |
| L5 | Nature's Reclaim | World-aligned and height blends |
| L6 | Dwellers' Glow | Interior mapping |
| L7 | Far Sight | Impostors and HLOD |
| L8 | Living Flow | Flow maps and flipbooks |
| L9 | Veil and Shaft | Light shafts and fog |
| L10 | Borrowed Light | Cached shadows and probes |
| L11 | Puppet Wind | Vertex animation textures and wind |
| L12 | Painter's Eye | Colour-grading LUTs |
| # | Trick | What it fakes, and why it's cheap | Use here |
|---|---|---|---|
| L1 | Texture streaming plus BC compression | Only the mips needed at the current distance stay resident; BC7 is about 1/4 of RGBA8 | Every material; pairs with the cook step |
| L2 | Parallax occlusion mapping with self-shadow and depth offset | Bricks, setts and rock relief with no geometry; edges blend into neighbours | Upgrade the limestone parallax to all masonry, roads and rock |
| L3 | Detail textures plus stochastic (anti-tiling) sampling | Close-up micro detail from tiny tiles; hex-blend sampling hides repeats | Every terrain/kit material (the "no tiling" rule) |
| L4 | Deferred decals | Grime, cracks, leaks, soot, blood and moss as projected quads; unique look from small textures | Editor decal tool; dressing |
| L5 | World-aligned and height blends | Moss/snow/dust on up-faces, puddles in low spots, wetness for rain; one shader, no extra meshes | The Overgrowth and Decay layer (M5); weather |
| L6 | Interior mapping | Whole rooms behind every window from one cube texture; no interior geometry | Villages and castles at distance |
| L7 | Octahedral impostors plus cluster HLODs | Far props and buildings become a few quads or a merged mesh | Far tiles for structures and kits |
| L8 | Flow maps plus motion-vector flipbooks | Rivers, lava and clouds that flow; fire and smoke that animate smoothly from a few frames | Water, the Infernal Core, the Bloodborne-style fire, the night sky |
| L9 | Light shafts, height fog, fog cards, light cookies, soft and half-res particles | God rays, mist banks and stained-glass light patterns at fill-rate prices | Cathedrals, caves, the summit |
| L10 | Cached shadow cascades, capsule character shadows, SH light probes, box-projected reflection probes | Far shadows update rarely; soft contact shadows; cheap GI and interior reflections | Global lighting quality at a fixed cost |
| L11 | Vertex animation textures plus vertex-shader wind | Banners, cloth, chains, crowds of husks and baked collapses play as textures | Dressing and set pieces |
| L12 | Colour-grading LUTs, film grain, vignette | The whole UDK/FromSoft grade for one texture lookup | Per area and time of day |

## G10 Ship readiness (engine side, lead + builder)
- **Off-machine backup:** a private remote for the git repo (the PC has had BSODs; one disk failure is total loss). Push only with the user's OK.
- **Licences file:** `cargo about` (or cargo-deny) generates THIRD_PARTY_LICENSES for every crate (MIT/Apache notices) plus the
  egui default fonts (Ubuntu Font Licence, OFL, MIT). It ships in dist and shows on the credits screen. Copyleft crates are banned in CI.
- **Asset provenance ledger** (`docs/ASSET_LEDGER.md`): every file under `assets/` records its source (our code, Higgsfield job id,
  Meshy task, CC0 scan URL, ...), its licence/plan and the date. No Epic/UDK/Unreal-only content (Manny/Quinn, UDK packages, Megascans
  under an Unreal-only licence), no Enshrouded files, no non-commercial (NC) licences.
- **Writable data out of the install folder:** saves, settings, terrain caches and logs go to `%APPDATA%` / `%LOCALAPPDATA%`; the install
  stays read-only (Program Files, Steam verify, Steam Cloud).
- **Windows code signing** (OV or Azure Trusted Signing), so SmartScreen and antivirus don't flag the unsigned exe.
- **Ship the runtime DLLs the renderer needs** (e.g. DXC for the DX12 path, if enabled), then test on a clean Windows machine without dev tools.
- **Min-spec matrix:** a mid NVIDIA (GTX 1060/RTX 2060 class), an AMD and an Intel GPU, a laptop, and a Steam Deck (Proton). Also check
  VRAM and RAM budgets, ultrawide, 16:10, DPI scaling, alt-tab and multi-monitor.
- **Steamworks:** the steamworks-rs crate for achievements, Steam Cloud saves, overlay and Steam Input; Deck verification checks.
- **Crash reports and telemetry** opt-in only (otherwise a privacy policy is needed); EULA and credits screen.
- Pin Bevy 0.20.1 for the life of the game (pre-1.0, breaking releases); upgrade only as a deliberate project.

## Team and token rules
- **Lead (main session): plan, brief, review, gate, merge, report.**
  - Reads diffs (`git diff --stat`, then hunks), never whole files.
  - Sends one shot sheet or GIF per round.
- **One builder agent per round:**
  - ~70-call cap, then a `RESUME_G<n>.md` note and a fresh agent.
  - Works in its own lane (a git worktree, or `D:/WorldPlanner_lane` if git is off) with its own target dir.
  - Cargo output goes to a log; it prints only the error tail.
  - Final report is 25 lines or fewer: files touched, gate lines, open issues.
- **One lane only:** a second Bevy build would halve both, so the lead reviews while the builder builds.
- Accept after pass 1 or 2 if all gates pass. A regression is reverted, never shipped. Two failed approaches means change the approach.
- `NOTES.md` gets one short section per merged round (the resume file).
