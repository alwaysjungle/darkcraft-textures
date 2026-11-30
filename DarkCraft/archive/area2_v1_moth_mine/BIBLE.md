# DarkCraft, Area 2: The Gnawed Deep (the bible)

A compact area in two slices, made because Area 1 (six slices) is too big. Every lane, auditor and judge reads this file. It holds no slice content.

## What carries over from Area 1

Read `../area1/BIBLE.md` for these. They apply unchanged:
- the world and the doll;
- the core rules of play (pin cushions, thread, the Mending Thimble, Steel Pins, Thread Veils, no carried light);
- the **scale table**;
- H2 materials, H3 light and tone, H8 fair hazards, H10 sheets agree, H11 boundaries and H14 explorable architecture;
- the design lessons (L40, L53, L62, L63, L67) and the material vocabulary;
- the slice file format: its 16 headings, its fenced blocks and its IDs.

Everything below replaces or adds to those rules for Area 2.

## User rulings for this area

- **A2-1. Two slices only.** The whole area is two 160 x 160 slices. A straight run takes about 6 minutes; exploring it fully takes 30-45 minutes.
- **A2-2. No elemental places yet.** Nothing in this area is a fire, heat, ember or lava place. Nothing is a water, resin, ice or snow place, nothing is a wind, storm or lightning place, and nothing is a gas or acid place. Every hazard is physical or living:
  - falls, eaten and collapsing ground, sinking fibre, unravelling weave and crushing weights;
  - snares, swarms, larvae and the dark.
- **A2-3. Challenging, fun and full of storytelling dressing.**
  - **Challenging:** hazards and enemies are planned together, and the area's people built traps that still work. Every slice has at least two places where the player must read a tell under pressure.
  - **Fun:** every slice gives the player at least three ways to use the world against its enemies (a pulled thread, a kicked cart, a bared light, a thrown button).
  - **Storytelling:** sheet 13 carries at least 18 beats per slice. Together they tell the area's story with no text dump: the player pieces it together from what they see.

## The story (never told outright; the dressing tells it)

1. **The mine.** The makers stuffed their dolls with batting dug from this mine. Doll miners, the Fillers, cut it from the seams by lintcap light. They sorted it into troughs and sent it up the Filling Chute to the makers' floor far above.
2. **The tally.** The Tallyman, the mine's foreman, counted every fill on tally boards, in rows of five. His wife, Mother Darn, mended the miners' torn seams. Miners were paid in button eyes, one for every hundred fills.
3. **The fleece.** Under the batting lay an older seam of raw wool, the Fleece. The miners broke into it, and moth eggs older than the mine woke in it.
4. **The gnawing.** The larvae ate the wool, then the miners' stuffing. The eaten walk on as Hollowed Fillers, driven by the larvae inside them.
5. **The cedar.** The mine's wardens learned that moths will not cross cedar. They drew ward-lines of cedar shavings across the tunnels and built a cedar palisade, and set loom-weight deadfalls and spool rolls on the approaches. They lost the lines one by one; each broken line is a last stand.
6. **The foreman.** The Tallyman went down to bring his miners back and came back hollow. He still keeps the tally. He still re-knits the bridge over the Filling Shaft each night, as his wife darns the moth holes in her alcove walls each day.
7. **The rejects.** The makers still throw failed dolls down the chute. The player is one of them: it wakes in the Rag Heap. The Tallyman's last tally mark is fresh, and it counts the player.
8. **The Mother.** Deep in the eaten Fleece, the Mothmother drinks the light of the glow-caps. Her wings are covered in the button eyes of every doll her brood has eaten.
9. **The road up.** Her moths fly up a chimney they ate through the earth, toward a single far light on the surface. Nobody below knows what it is. The demo ends on that light.

## Hard rules (Area 2)

- **A2-H1. Scale and squeeze:** as Area 1 H1. These are tight tunnels:
  - at least 6 blind corners and 3 dark threats per slice;
  - chambers at most 30 across and 15 high, arenas at most 24 x 24;
  - main-route sightlines at most 30, except one GLIMPSE per slice of at most 60;
  - the climb up the Moth Road and the view from the Moth Door are the ending (A2-H13d), the one exception.
- **A2-H4. Route integrity.** The critical path runs unbroken from the wake point (S1) to the Moth Door (S2), with no jump required. The main route never drops more than 3.0. The single port matches its contract.
- **A2-H5. Pin cushions.** Exactly 2 per slice, 4 in the area, no two closer than 60 units of walking.
- **A2-H6. Cast.** Ordinary enemies, elites, bosses and NPCs come only from `CAST.md`:
  - S1 holds exactly one mini-boss, the Tallyman;
  - S2 holds one optional elite, the Encased Warden, and the area boss, the Mothmother;
  - there are exactly 2 friendly NPCs, one per slice.
- **A2-H7. Runbacks.**
  - From the nearest pin cushion to the area boss's Thread Veil: at most 45 units, with no forced combat, no drop over 3.0 and no trap.
  - To the mini-boss and the elite: at most 90 units each.
- **A2-H9. Power cap.**
  - Weapons at most +2: +1 costs 2 Steel Pins and +2 costs 3, and the area holds exactly 5.
  - Healing at most 3 + 2 Thimble charges: one Thimble Seed per slice, each behind a secret or an elite.
  - No item stronger than the Mothmother's drop.
- **A2-H12. Length.** Each slice is at most 4,500 words, not counting fenced blocks or sheet 16. This is raised from Area 1's 3,300 because each slice carries the area's story dressing.
- **A2-H13. Top tier, every slice.**
  - **(a) Sell the game.** One SIGNATURE set piece (the first row of sheet 13) and one GLIMPSE (sheet 4).
  - **(b) One twist each, no repeats.** S1's twist is the **loose end**: the land is woven, and pulling a loose end unravels it. S2's twist is **light-hunger**: moths go to the brightest light, and the player bares or hides glow to steer them.
  - **(c) Natural hazards.** At least 4 natural hazards per slice, grown from its own materials and never elemental (A2-2), and at least one of them is a pitfall. At least 2 made traps per slice, left by the wardens or the miners. Every one obeys H8, and a threat waits beside each.
  - **(d) The ending.** The Moth Door opens onto the night surface. At least 5 distinct features show at once, the far light among them, and the demo ends there. The player never walks out.

## Area-wide rules of play (new in Area 2)

- **AW1. Loose ends (S1's twist; it appears nowhere else).**
  - **Tell:** a loose end is a pale knotted tuft of thread hanging from a woven wall, ledge, floor or bridge, seen at 6.
  - **Pulling:** pull it (hold 1.5 s) and the weave runs along its row at 5 u/s for the panel's length, unmaking it.
  - **Results:** a wall opens; a ledge or floor drops whatever stands on it; a bridge falls.
  - **Limits:** each pull works once. Only the Tallyman among the enemies pulls threads.
- **AW2. Light-hunger (S2's twist; S1 moths only show the habit).**
  - Glow-caps grow in banks under felt-moss shrouds.
  - **Tearing a shroud** (hold 1.0 s) bares its bank. Every moth within 20 leaves its target and drinks at the bank for 8 s. While drinking, a moth is light-drunk: it takes double damage and does not fight back.
  - A bared bank stays lit, and every moth that comes later goes to it first.
  - The Mothmother obeys the same rule, at boss scale (S2 sheet 9).
- **AW3. Gnaw.**
  - **Build-up:** larval bites and some boss moves build Gnaw.
  - **When full:** it eats a hole worth 20% of maximum health, and that part of the bar stays empty until the doll rests or Mother Darn mends it.
  - **Tell:** the health bar shows a moth hole, and grey fuzz puffs from the doll.
  - **Cedar Chips** (a consumable) stop build-up for 30 s, and larvae and moths will not touch the doll for 10 s. Cedar ward-lines do the same while the doll stands on them.
- **AW4. Finish the larva.**
  - A Hollowed Filler that falls rises again 4 s later at half health if the larva inside it lives.
  - **Tell:** a bulge still crawls under its burlap, seen at 4.
  - Any hit on the fallen body kills the larva for good.
- **AW5. Kick-flip.** A kick turns a Case-Crawler onto its back for 2 s, open to a critical hit. Its case blocks 80% of damage from the front.
- **AW6. Cedar repels.** No moth or larva crosses a cedar ward-line, a cedar palisade or a cedar-lined room, and no moth or larva enemy is ever placed inside one. Both pin cushions in each slice stand in cedar.
- **AW7. Starting kit.**
  - **Weapon:** the Seam Blade, a straight sword ground from a dressmaker's shear blade.
  - **Shield:** a burlap patch buckler.
  - **Healing:** 3 Thimble charges, with no consumables.
  - **Rattle Buttons** are found, not carried at the start. A thrown button clatters, and every enemy within 10 that has not seen the doll walks to the spot for 5 s.

## Tunnel worlds (LR)

| Slice | Tunnel world | Glow (H3) | Natural hazards (A2-H13c) | Made traps |
|---|---|---|---|---|
| S1 | **The Filling Seams:** an abandoned stuffing mine. Chalk-white strata of compressed batting lie between hard bands of coarse brown woven bedrock, and the galleries are propped with charred timber and laid with iron rails. | cold blue-white lintcaps, small glowing fungus on the batting faces, in pools 3-8 across | eaten floors (pitfall); batting drifts and deep slumps (sinking); ravelling weave; roof peel (rockfall) | loom-weight deadfalls |
| S2 | **The Moth Hollow:** the eaten Fleece. Grey wool strata are chewed into lace, and the tunnels see through into one another. There are silk-hung galleries, cocoon walls and dunes of frass. | silver moth-scale dust on the walls, a faint shimmer; pale gold glow-cap banks under felt-moss shrouds | lace floors (pitfall); frass slides; falling cocoons; scale-dust drifts that dim the light | spool roll; loom-weight deadfall; carding bed |

## The layout

Both slices are underground, each on its own local grid labelled by local square ("S2 C5"). North is up. Each map character is 5 units, 4 x 4 characters per square. The route descends from the wake point at -20 to the Lamp Hall at -60, then climbs the Moth Road 60 to the surface at 0.

| Slice | Name and purpose | Grid | Ground (about) |
|---|---|---|---|
| S1 | **The Filling Seams.** Wake in the Rag Heap. Learn the mine, its larvae and its loose ends. Meet Mother Darn, survive the Run, kill the Tallyman. | 160 x 160: A-H, rows 1-8, 20-unit squares | -20 to -45 |
| S2 | **The Moth Hollow.** The light-hungry deep: break the Wardens' Line and pass the Larder, with the Encased Warden in the Undercroft as an option. Fight the Mothmother in the Lamp Hall, climb the Moth Road and reach the view. | 160 x 160: A-H, rows 1-8, 20-unit squares | -45 to -60, then the climb to 0 |

**The critical path:** S1 (the wake) -> the Tallyman -> P1 -> S2 -> the Wardens' Line -> the Mothmother -> the Moth Road -> the Moth Door (the end of the demo).

**The contract between the slices** (also in `tools/layout.json`, which the checker reads):

| Port | From | To | Elevation | Width |
|---|---|---|---|---|
| P1 | S1 north edge D1 | S2 south edge D8 | -45 | 10 |

## Checking

```
python3 DarkCraft/area2/tools/check.py      # Area 1's checker, run against this folder's layout
```
