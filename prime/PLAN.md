# World Planner engine: plan

**Scope:** our own game engine in Rust (on Bevy). The player flies or walks a third-person character around a fully voxel world and builds the way Enshrouded does.
- Building and terraforming only: no survival, combat, NPC, farming or altar gameplay.
- No Unreal. This engine *is* the game's engine.
- All code and assets are our own; only the building mechanics follow Enshrouded.

**Reference:** `D:/Unreal Projects/MyProject 5.8/SoulsForge/ENSHROUDED_BUILD_REF.md` (shapes, sizes, tools, workflow).

## Milestones
| # | Status | Milestone | Contents |
|---|---|---|---|
| M1 | done | Voxel core | 0.5 m voxels in 32^3 chunks; smooth terrain plus sharp building materials; shape stamps; undo; save and load |
| M2 | now | Player | Third-person character; fly (default), walk with gravity, jump and step-up, noclip; voxel collision; shoulder camera that pulls in when blocked; build from the character with a solid ghost preview of the real stamp shape; hold to keep placing |
| M3 | | Build UX parity | Shape bar with icons (1–0, Alt for more); material picker panel; blueprints (save a selection and stamp it, merging seamlessly); drag-to-fill lines and areas; mirror and copy |
| M4 | | Terrain tools | Raise, lower, flatten, smooth and level-pad brushes; pickaxe mining |
| M5 | | Overgrowth and Decay | A second per-voxel channel painted with brushes (moss, vines, cracks, ruin), driving the material and decal props |
| M6 | | Look | Triplanar texture arrays per material; edge wear; sky, sun and day cycle; fog; SSAO; shadow quality |
| M7 | | Props | Snap-to-surface prop objects (furniture, lights, doors) and a catalogue browser |
| M8 | | Big worlds | Chunk streaming, threaded meshing, LOD, compression, a 10 km map |
| M9 | | Engine foundation | Scenes and levels, game-mode hooks, DualSense input, audio, packaging |
