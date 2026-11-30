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

# Plate 32 (round 2b): the demo's final reveal. User: "when you open the door you should be in awe of the endless vistas and
# line of sights of areas you can visit ... you will not be able to travel there yet but i at least want to give the audience
# a glimpse into what could be". Refs: the round-2 plate 32 (job 1340bb1b) + the user's three diorama photos + Needle Keep +
# rocks 169-171. Four variants were made (A1, A2 doors framing; B1, B2 at the threshold); B2 was chosen.
VISTA_REFS = ['job:1340bb1b-d3de-4363-91b7-17895a60ad8a', 'user diorama 1', 'user diorama 2', 'user diorama 3', 'structure_187_needle_keep', 'rocks_169-171']
VISTA = ("Elden Ring style first-reveal vista, AAA next-gen graphics with Bluepoint Demon's Souls remake fidelity: the final shot of the demo, "
         "the moment the doors open after hours underground. The camera has stepped forward onto the threshold of the dark stone lift house shown "
         "in image 1: only the edges of the opened heavy gold doors, root-hung stone jambs, a few guttered candles and the cracked gold-mended plate "
         "floor frame the sides and bottom of the shot; the floor runs out onto a short mossy stone ledge that ends at a sheer drop, with nothing yet "
         "connecting it to the lands beyond. The vista fills most of the frame: an endless, breathtaking panorama at colossal scale, many layers of "
         "depth out to the horizon, a glimpse of a whole world still to come, out of reach for now. Every landform is built from handmade diorama "
         "craft materials at grand scale (static-grass tufts and flock moss as meadows and forests, cork and bark as cliffs, lichen as trees, glossy "
         "resin as rivers, waterfalls and turquoise pools, sticks and twine as bridges, carved foam as stone ruins) and reads first as a real world. "
         "Clear lines of sight to distinct landmarks, each a future destination: in the near distance a mossy gorge spanned by a sagging "
         "rope-and-stick bridge over a black stream; in the middle distance terraced turquoise pools stepping down grey slate cliffs, a ruined grey "
         "stone watchtower with a timber ladder on a grassy crag, a layered cork cliff pouring a waterfall into a blue pool; far away a dark "
         "needle-spired castle keep on a distant peak with one warm lit window, a sun-crowned limestone crag, rolling green hills, dark forests and "
         "a winding river catching the light; on the horizon hazy blue mountain ranges fading into atmospheric haze under a vast bright sky with "
         "towering clouds and a warm low sun. Golden light rakes across the ledge, dust drifting in the beams. Awe, release and longing after the "
         "dark. Empty of characters and creatures. The other images are tabletop craft pieces from our library: take only their materials, forms "
         "and dressing, never their cutting mats, workbench, jars or label cards. No text, no UI, no watermark, no frame or border: a full-bleed in-game view.")

# Plate 32, final version (round 2c): user: "think how elden ring did it when you exited the starting area for the first time".
# The beat, in our own terms: dark doors open on blinding light -> a rest point on a cliff ledge (the First Stitch, a crimson
# pin cushion) -> the land opens: one colossal guiding landmark on the horizon (the Golden Spindle, a world-tree of glowing gold
# thread; the Deep's mending gold is its root), a looming first stronghold (the Needle Keep, from the user's library), and an
# open field of ruins, bridges, pools and rivers between. Out of reach in the demo: a glimpse of what could be.
_STYLE = "Elden Ring style cinematic in-game screenshot, AAA next-gen graphics with Bluepoint Demon's Souls remake fidelity and decay. "
_WORLD = ("Dominating the far horizon: the Golden Spindle, a colossal world-tree woven from twisted glowing gold thread and gold-mended porcelain, "
          "taller than the mountains, its vast crown unspooling luminous golden filaments into the clouds and washing the whole sky in warm gold light, "
          "the unmistakable beacon of this world. In the middle distance on a sheer crag, the Needle Keep: a dark needle-spired castle fortress bristling "
          "with towers and walkways, one warm lit window, the first great stronghold. On the plain below: a ruined grey chapel among lichen trees, a sagging "
          "rope-and-stick bridge over a mossy gorge, terraced turquoise pools stepping down slate cliffs, a waterfall, a winding river catching the light, dark "
          "forests and rolling green meadows; hazy blue mountain ranges beyond under towering clouds. Fine gold seams glint in the cliff rock, running toward "
          "the Spindle like roots. Out of reach for now: a glimpse of everything still to come. Every landform is built from handmade diorama craft materials "
          "at colossal scale (static-grass tufts and flock moss as meadows and forests, cork and bark as cliffs, lichen as trees, glossy resin as rivers, "
          "waterfalls and pools, sticks and twine as bridges, carved foam as stone ruins, gold thread) and reads first as a real world. Empty of characters and "
          "creatures. The reference images are tabletop craft pieces from our library: take only their materials, forms and dressing, never their cutting mats, "
          "workbench, jars or label cards. No text, no UI, no watermark, no frame or border: a full-bleed in-game view.")
REVEAL = {
 '32a The Doors Open': _STYLE + ("The dark stone lift house at the top of the shaft (image 1), seen from inside as the two heavy gold doors grind open: a blinding wedge of daylight "
        "floods in across the cracked gold-mended plate floor, dust motes and drifting seed fluff in the beam, guttered candles and amber fungus in the gloom on either "
        "side, roots hanging from the lintel. Through the widening gap only an overexposed glimpse: a grassy slope rising to a bright sky and, far off in the haze, the "
        "towering warm golden glow of a colossal tree. The breath before the reveal. Everything is built from handmade diorama craft materials at grand scale and reads "
        "first as real. Empty of characters and creatures. No text, no UI, no watermark, no frame or border: a full-bleed in-game view."),
 '32b The First Stitch': _STYLE + ("The first open air of the game. A high grassy cliff ledge just outside a small dark doorway in the rock. In the near foreground at the very edge of "
        "the cliff stands a rest point: a crimson pin cushion bristling with gold pins on a low mossy stone, a few candle stubs, a frayed red thread tied to a stake "
        "fluttering in the wind; the ledge ends in a sheer drop. The camera is just behind and above the pin cushion, looking out over a vast, breathtaking open world at "
        "golden hour, layered out to the horizon. ") + _WORLD,
 '32c The World Beyond': _STYLE + ("Cinematic establishing shot: the camera floats out over the drop and looks back across a towering mossy cork-and-bark cliff face: high up, a tiny "
        "dark doorway in the rock opens onto a grassy ledge where a crimson pin cushion rest point with gold pins and candles glows at the lip; and sweeping away beside "
        "and below it, a vast, breathtaking open world at golden hour, layered out to the horizon. ") + _WORLD,
}
REVEAL_REFS = {'32a The Doors Open': ['job:1340bb1b (round-2 plate 32)', 'user diorama 1'],
               '32b The First Stitch': ['user dioramas 1-3', 'structure_187_needle_keep', 'rocks_169-171', 'paths_01-mid'],
               '32c The World Beyond': ['user dioramas 1-3', 'structure_187_needle_keep', 'rocks_169-171', 'paths_01-mid']}
