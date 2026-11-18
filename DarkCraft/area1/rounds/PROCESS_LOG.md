# Process log (v4: the tunnel system)

## v4 restart (user rulings, before any v3 judging)

The v3 storyboard (18 frames, `archive/area1_v3_caverns/renders/round1/contact_sheet.jpg`) was shown to the user before judging. The user rejected it and ordered a restart:

1. **"The materials are the world."** Material is geology, the way dirt and rock are ours, at Elden Ring scale. The user circled two parts of S2's arrival frame as right: the resin fall down a bark cliff and the felt roof. Those are saved as `refs/user/yes_scale_*.jpg`. Everything else read as a diorama: card sheets as walls, cotton-fluff floors, model houses.
2. **"Are we able to go to those houses? No? Then why put them?"** S2 had a village of 34 houses, of which the player could enter 2. No backdrop architecture underground (H14, "nothing you cannot use").
3. **"A well lit cave as big as an open city?"** Tunnels are enclosed: blind spots, dark corners, hard to see, glowing rocks, pitfalls.
4. **"Start over again: claustrophobic tight spacing, natural hazards, glowing ambiance. Find new inspiration in the repo."** The repo is `alwaysjungle/hf-images-nov-2026`, `dark-craft/terrain/` (17 sheets of three blocks each). Twelve blocks were cropped as per-slice references in `refs/terrain/`.
5. **Builders on Haiku 5.5, max effort (user ruling, during round 0 design).** "Make all agents minus the critic and judge Haiku 5.5 max effort, the builders." From the end of round 0 on, every builder agent (design lanes and fix agents) runs on Haiku 5.5 at max effort. The blind judge and the fairness judge keep the session model. S1's round-0 lane was already running and finishes on the session model, by the user's choice ("lane S1 will change once work's done"); S2-S6 round-0 lanes also ran on the session model. This mix is a user ruling, not a process shortcut. The setting is in `tools/agents.json`.

**Coordinator's own error, recorded:** the v3 bible itself caused (2) and (3). H1 required a space 100+ high in every slice from S2 on, H13b required a "grand vista", and LR assigned S2 "a buried makers' village". The v3 render prefix asked for an "epic cinematic wide shot". All four are gone in v4.

**v4 changes:**
- **Bible:**
  - H1 is now the squeeze: tunnels 2.5-6 wide, chambers at most 30, sightlines at most 30 plus one glimpse at most 60, at least 6 blind corners.
  - H2: the materials are the world.
  - H3: glowing ambience, with no carried light and dark gaps of at most 15.
  - H13b: a GLIMPSE replaces the grand vista. H13c is new: natural hazards.
  - H14 adds "nothing you cannot use".
  - LR is now a tunnel roster of six worlds, each with its own glow and hazards.
  - Grids: S2-S5 are 160 x 160 with 20-unit squares, and every map character is 5 units.
- **Checker:**
  - Exactly 3 prompt blocks.
  - Banned words in prompts: towns, villages, houses, open caverns, tabletop.
  - New metrics: `max_chamber_span`, `longest_sightline`, `glimpse_length`, `blind_corners`, `dark_threats`, `max_dark_gap`, `natural_hazards`, `pitfalls`.
- **Render prefix:** a close third-person camera in a tight tunnel lit by the land. The S6 reveal frame keeps its own open-view prefix.
- **Judging:** category 11 is now "Glimpses and terrain".
- **Kept:** ports, elevations, the cast, castle 187 in S4 (now wedged in a narrow shaft), RW, WT, the reveal, one blind judge plus one fairness judge.

v1-v3 are in `archive/`. The lanes start fresh, with no v3 slice as a starting point.
