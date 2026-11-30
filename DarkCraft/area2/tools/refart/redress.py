#!/usr/bin/env python3
"""Fully dressed reference plates for The Mended Deep (round 2).

Same 32 cameras and blockouts as refart.py; now every plate is dressed with layered, Bluepoint-grade decay and borrows its
materials from the user's own Dark Craft library (E:\\Dark Craft\\terrain, paths, rock_formations, foliage; the
crops are named as in DarkCraft/area1/refs/STYLE_LIBRARY.md). Still no hero and no enemies (user rule).

  python3 redress.py requests <media.json> <ids...>   # generate_image_batch requests; media.json = {blockout:{n:id}, lib:{piece:id}}
  python3 refart.py record <jobs.json> <outdir>         # download + label (unchanged)
"""
import json, re, sys
from refart import P

PRE = ("Next-gen in-game screenshot with the fidelity and decay of Bluepoint's Demon's Souls remake: dark fantasy, ancient, ruined, "
       "heavy, never cute. Empty of characters and creatures. Image 1 is only a rough grey-box guide to this space: keep its camera "
       "direction, where the path runs, where the openings are and the key objects, but do NOT keep its boxy shapes. Reshape every wall, "
       "roof and floor into natural, eroded, irregular cave forms: undercut and slumped strata, bulging and receding walls, collapsed "
       "roof pockets, uneven floors with ledges, lips and rubble slopes; no square rooms, no flat ceilings, no straight edges or right "
       "angles anywhere. Then fully dress it. The world is a handmade craft-material diorama shot at grand "
       "scale with macro photography: surfaces read first as real cave geology and show their craft grain up close. Dense AAA set "
       "dressing with layered decay and history: grime, dust, damp, cracks, rot, spills and debris in every corner. Volumetric haze, "
       "dust motes, a cold shaft of light, warm and coloured glow pooling from the land, deep shadow between. Push the handmade look: "
       "visible fibres, glaze crackle, brass wire, wax drips; several warm glow sources (candles, amber fungus) against the cold light. The other images are "
       "tabletop pieces from our library: take their materials, forms and dressing ideas, never their cutting mat, workbench, label "
       "card or background. No text, no UI, no watermark, no frame, border or display-case edge: a full-bleed in-game view. ")
MAT = {'S1': "Slice 1, the Shard Galleries: walls of red clay strata threaded with brass wire and gold mending seams; floors of broken cream plates mended with gold. ",
       'S2': "Slice 2, the Geode Throat: walls of dark violet geode rock packed with purple crystal and gold seams; floors of mended cream plates. ",
       'Surface': ""}
BASE = {'S1': ['terrain_01-left', 'paths_02-left'], 'S2': ['rock_formations_03-right', 'paths_02-left'], 'Surface': ['paths_02-left']}

# plate: (library piece for this plate's dressing, dressing text)
D = {
 1: ('rock_formations_01-right', 'Torn clay and hanging roots around the ceiling hole, a cone of shattered crockery and grit under the light, two empty, faceless burlap doll husks half-buried in it, cobwebs in the corners.'),
 2: ('foliage_01-mid', 'Pale hanging roots trailing from the roof, cobwebs strung across the strata, fallen shards and grit along the walls, a damp seep glistening down the clay.'),
 3: ('foliage_02-right', 'Amber shelf fungus glowing in the clay, dust lying thick except on the pale crazed panel, a broken plate cart tipped on its side, cobwebs.'),
 4: ('foliage_04-mid', 'Dented brass listening trumpets on rusted brackets, the scree band of loose clinking shards, a balanced stack of chipped platters on a sagging shelf, hanging roots, cobwebs, damp.'),
 5: ('foliage_02-right', 'Old gold staples bridging cracks, amber shelf fungus, a toppled mending trestle, scattered shards and wax drips, a slow drip pooling on the floor.'),
 6: ('paths_01-mid', 'A shrine of wine-red felt stuck with pins and thimbles around the crimson pin cushion, guttered candle stubs and wax runs, faded votive scraps of cloth pinned to the clay, warm candlelight.'),
 7: ('rock_formations_02-left', 'Deep drifts of broken plates in shingled layers like scree, a few empty burlap doll husks sunk among them, cobwebs over the pile, cold dust.'),
 8: ('rock_formations_01-right', 'Corroded chain and a cracked gold counterweight, roots dangling over the drop, broken edge of the corridor floor crumbling into the dark, faint purple glow far below.'),
 9: ('foliage_01-mid', 'Niches holding cracked, mended ceramic saint statues with gilded eyes, candle stubs and wax pools at their feet, hanging roots, cobwebs between the statues, gold leaf flaking.'),
 10: ('foliage_04-mid', 'A soft heap of fallen shards under the hatch, frayed rope and a worn wicker basket, pale roots hanging into the dark, standing water reflecting purple glow.'),
 11: ('paths_01-mid', 'Dusty shelves of sealed jars and a swollen ledger, wax seals, the glowing thimble seed on a felt cushion, broken glaze crumbs around the breach.'),
 12: ('rock_formations_01-right', 'Torn strata, snapped gold staples hanging over the void, roots and threads dangling into the abyss, crumbling plate edges, a faceless burlap husk caught on a ledge.'),
 13: ('foliage_04-mid', 'A sagging bridge of interlocked plates with gold-stitched joints, frayed brass wire guide lines, roots hanging above, purple glow rising from far below.'),
 14: ('paths_01-mid', 'A cluttered mender\'s bench: the shattered plate, gold-crusted jar, brushes and felt scraps, spools of thread, candle stubs, a worn stool, pinned notes; warm, lived-in, melancholy.'),
 15: ('foliage_02-right', 'A heavy brass winch green with verdigris, chain coiled on the floor, the plate drawbridge raised and stitched with gold bands, amber fungus on the chasm lip.'),
 16: ('terrain_04-mid', 'A heavy veil of tangled grey thread and rotted cheesecloth across the doorway, cobwebs thickening toward it, dust, roots, a cold draught stirring the threads.'),
 17: ('foliage_01-mid', 'Two scarred mending tables with clamps, awls and gold pots, the inlaid gold seam across the floor, two doll-shaped grooves worn into the plates, the gold-banded gate, candles burnt down.'),
 18: ('rock_formations_04-mid', 'The pale-blue glaze slide worn glossy, brass staples rusted in the crack, honeycombed clay on the cliff, moss in the hollows, shards piled at the landing.'),
 19: ('rock_formations_03-right', 'The red clay giving way to violet geode at the tunnel mouth, crystals breaking through the clay, shards and grit at the cliff foot, a faint purple haze ahead.'),
 20: ('terrain_07-right', 'Purple shelf fungus with lime threads on the geode walls, dented brass trumpets, the pale crazed strip beside a narrow mended lane, crystal dust glittering in the haze.'),
 21: ('foliage_06-mid', 'Split geode faces glowing, a tiny shrine of offerings: thimbles, buttons, a gilded eye on a ledge, blood-red roots threading the crystal, candle stubs.'),
 22: ('terrain_08-mid', 'One way glistening with drips of amber lacquer down the rock, the other falling away over loose shard scree, purple fungus, cobwebs, a cracked lantern.'),
 23: ('rock_formations_02-left', 'A river of shingled shard scree, kennel niches with frayed rope and gnawed brass wire, crystal spikes hanging from the low roof, claw scratches in the rock.'),
 24: ('terrain_08-mid', 'A workshop gallery of lacquer pots and long brushes, amber drips frozen down the rock, the brass lever at the crack edge, the sheer cliff of flush slab ends beyond; no stairs.'),
 25: ('terrain_07-right', 'The separate drawer slabs jutting from the cliff with void between them, brass runners, purple fungus on the cliff, threads of lacquer dripping into the crack; no staircase.'),
 26: ('terrain_08-mid', 'Glossy pools of amber lacquer, dried vats with crusted rims, long brushes, spilled gold, the heavy screw press over a polished plate at the door, amber drips everywhere.'),
 27: ('terrain_07-right', 'A tall approach of violet geode, purple fungus, cobwebs, a crystal window looking down into a great empty domed chamber with a gold cage lift, cold light through the crystal.'),
 28: ('paths_01-mid', 'The crimson pin cushion on its plinth wrapped in wine-red felt with pins and thimbles, a cracked geode panel with gold hairlines, candle stubs, a last quiet refuge.'),
 29: ('foliage_06-mid', 'A great geode throat, crystal columns, blood-red roots threading the violet rock, gold seams glowing, shards and crystal dust on the floor.'),
 30: ('terrain_03-mid', 'The cage lift of dark wood and gold bars, brass rails and scaffold climbing the shaft, a broken gold seam hanging from the gate, rust, cobwebs, crystal dust.'),
 31: ('terrain_03-mid', 'Brass rails and timber scaffold rising up the shaft, violet crystal giving way to red clay strata, a counterweight of stacked mended plates, roots hanging from far above, pale light at the top.'),
 32: ('foliage_04-mid', 'A worn stone lift house dressed with roots, moss and dust; two heavy gold doors open onto a vast, green, vibrant world of rolling hills, dark woods, grey crags, a winding river and bright sky; sunlight pours across the mended floor.'),
}

# the blockout sizes pull the art back to boxes; drop them (user: "less blocky, more naturally shaped")
UNBOX = [(r'cramped square chamber 16 wide with a low roof', 'cramped cave chamber with a low, sagging roof'),
         (r'three doll-heights tall and four wide', 'low and tight'),
         (r'with a roof (six|nine|ten|fourteen) up', 'with a high, irregular roof'), (r'roof (six|nine|ten|fourteen) up', 'a low, irregular roof'),
         (r'\b(twenty-four|twenty) by (sixteen|twenty)\b', 'vast'), (r'tall square shaft', 'tall rough-hewn shaft'),
         (r'square (shaft|hatch)', r'ragged \1'), (r'one square panel', 'one patch'), (r'square chamber', 'cave chamber'),
         (r'\b(four|six|twelve|fourteen|thirty) (wide|long|high)\b ?', ''), (r' ,', ','), (r',\s*,', ','), (r'\s+;', ';')]


def requests(m, ids):
    out = []
    for i, sl, t, c, a, s, x in P:
        if ids and i not in ids:
            continue
        piece, dress = D[i]
        scene = x.split('glow. ', 1)[-1].split('in the walls. ', 1)[-1]
        for a, b in UNBOX:
            scene = re.sub(a, b, scene)
        refs = [m['blur'][str(i)] if 'blur' in m else m['blockout'][str(i)]] + [m['lib'][p] for p in BASE[sl] + [piece] if p in m['lib']]
        out.append({'index': i, 'params': {'model': 'nano_banana_2_1', 'aspect_ratio': '16:9', 'resolution': '2k', 'thinking_level': 'high',
                    'prompt': PRE + MAT[sl] + scene + ' Dressing: ' + dress, 'medias': [{'value': v, 'role': 'image_references'} for v in dict.fromkeys(refs)]}})
    return out


if __name__ == '__main__':
    if sys.argv[1] == 'requests':
        print(json.dumps(requests(json.load(open(sys.argv[2])), {int(v) for v in sys.argv[3:]})))
    elif sys.argv[1] == 'pieces':
        print(' '.join(sorted({p for v in BASE.values() for p in v} | {d[0] for d in D.values()})))
