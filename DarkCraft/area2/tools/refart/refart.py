#!/usr/bin/env python3
"""Comprehensive reference art for The Mended Deep (Higgsfield, Nano Banana 2.1, 2k, thinking high).

  python3 refart.py shots <out.json>                  # camera shots for the clean blockout references (refshots.js)
  python3 refart.py requests <media.json> [--from N --n 8]   # generate_image_batch requests (index = plate number)
  python3 refart.py record <jobs.json> <outdir>       # download finished images, stamp the small label

Environment plates: no characters (user rule). Each plate's first reference is a clean grey-box render of that exact
space from the playable level (game/), so the art keeps the map's layout ("block to real"); the material photos only
show grain and glow. Cast sheets (C, plates 33-39) are written but NOT generated: the user's rule is no hero or enemies
in the images. Plate 10's first wording ('crypt') was refused by the safety filter; 24 and 25 were redone because the first
results drew staircases.
Coordinates are paper-map coordinates: x east, y north, z up (the doll is 1.2 tall).
"""
import json, os, subprocess, sys

ENV_PRE = ('Elden Ring style in-game screenshot, AAA next-gen graphics, dark fantasy, grounded, heavy and grand, never cute. '
           'An empty location with no characters or creatures in it. '
           'The first reference image is a grey-box blockout of this exact space from the game: keep its camera position, framing, '
           'perspective, room layout, openings, floor levels and object positions exactly, and replace its flat surfaces with the real materials described. '
           'The land itself is made of craft materials the way our world is made of rock: every wall, floor and roof reads first as real cave '
           'geology at grand scale and shows its craft grain only up close. The scene text decides every landform, material and colour; '
           'the other reference photos only show how the craft-material grain and glow look, never their tabletop, cutting mat, tools or background. '
           'Light only from the land itself, in pools, with deep darkness between. No text, no UI, no watermark. ')
CAST_PRE = ('Dark fantasy character concept art in the style of an Elden Ring art book: one full-body figure, three-quarter view, on a plain '
            'dark charcoal backdrop, dramatic rim light, highly detailed, grounded and menacing, never cute. The figure is built from real '
            'craft materials (burlap, fired clay and porcelain shards, gold mending seams, brass wire) at grand scale. The reference photo '
            'only shows how gold-mended plates look. No text, no labels, no UI. ')
S1M = 'S1 materials: walls of layered red clay strata threaded with fine brass wire veins and gold mending seams; floors of broken cream pottery plates glued back together with gold seams; small purple geode crystal clusters are the only glow. '
S2M = 'S2 materials: walls of dark violet geode rock speckled with tiny crystals and veined with gold seams; floors of broken cream pottery plates mended with gold; purple crystal clusters glow in the walls. '

# id, slice, title, cam (x, y, z), look-at (x, y, z), state js (or None), scene text
P = [
 (1, 'S1', 'Shard Fall', (5.5, 16, -58.8), (19, 11, -59.4), None, S1M + 'A cramped square chamber 16 wide with a low roof; a ragged crazed hole in the ceiling lets down one pale shaft of light onto a heap of shattered plates; one low tunnel mouth leads east into darkness.'),
 (2, 'S1', 'The first tunnel', (21, 12, -59.3), (34, 12, -60.2), None, S1M + 'A narrow tunnel three doll-heights tall and four wide, red clay strata pressing in on both sides, a dark roof just overhead, opening ahead into a low gallery.'),
 (3, 'S1', 'Craze Gallery', (33, 16.5, -59.6), (40, 11, -61), None, S1M + 'A low gallery; in its floor one square panel of pale crazed glaze covered in a fine web of gold crackle lines, lighter than the plate floor around it, fragile.'),
 (4, 'S1', 'Listening Hall', (51, 5, -60.3), (62, 17, -61.2), None, S1M + 'A hall with a roof six up; a band of loose clinking plate scree crosses the floor; along the far wall a quiet lane of flat gold-mended plates with a brass trip wire at ankle height and a stack of heavy platters balanced on a shelf above it; brass listening trumpets bolted to the walls.'),
 (5, 'S1', 'The Junction', (73, 9, -61.6), (78, 24, -62.2), None, S1M + 'A crossroads chamber; a straight corridor leads north into darkness and another east; old gold staples bridge cracks in the walls.'),
 (6, 'S1', 'Mended Chapel', (75, 30, -61.8), (65, 30, -62.6), None, S1M + 'A quiet side niche off the corridor; in it a plump crimson pin cushion bristling with gold pins on a dark wooden plinth, the one warm red in the deep; a refuge.'),
 (7, 'S1', 'Plate Beds', (93, 6, -62.5), (106, 18, -64), None, S1M + 'A wide low chamber whose floor is a deep bed of loose broken plates, some lying like shields, crimson-rimmed shards among the cream; a dead end.'),
 (8, 'S1', 'The Tilting Platter', (78, 36.5, -61.4), (78, 60, -68.5), None, S1M + 'At the end of a corridor a huge cracked ceramic platter, fourteen long, cream glaze with a gold rim, is hinged and held level over a drop by a chain and a heavy gold counterweight; six levels below and beyond it a long gallery glows faintly purple.'),
 (9, 'S1', 'Gallery of Saints', (82.5, 64.5, -66.4), (60, 57, -69), None, S1M + 'A long vaulted gallery thirty long with a roof nine up; niches hold tall saint statues of fired clay mended with so much gold they are more gold than clay, two glued face to face; in the floor a large panel of pale crazed glaze with gold crackle; a raised ledge at the near end.'),
 (10, 'S1', 'The Undercroft', (82, 51, -74.6), (60, 58, -76), None, S1M + 'A low dark undercroft beneath the gallery, roof six up, the floor covered in fallen broken pottery shards, a woven wicker hoist basket hanging on a chain under a square hatch in the roof, a cracked glaze wall at the far end.'),
 (11, 'S1', 'The Reliquary (secret)', (57.2, 58.5, -74.8), (51, 56, -76), "G.blocks.S01wall.active=false;G.blocks.S01wall.mesh.visible=false;", S1M + 'A small hidden reliquary behind a broken crazed wall; shelves cut into the clay hold jars, a ledger and a single glowing thimble-shaped seed on a cushion; broken glaze around the opening.'),
 (12, 'S1', 'The Fracture', (45.2, 57.2, -68.4), (33, 67, -73), None, S1M + 'The lip of a colossal fissure twelve wide splitting the deep, bottomless, its walls torn strata with snapped gold mending staples hanging over the void; a narrow bridge of interlocked plates crosses it; far beyond, a drawbridge of plates stands raised upright.'),
 (13, 'S1', 'The Settling Bridge', (45, 58.2, -69.1), (30, 58, -70.9), None, S1M + 'A narrow bridge of interlocking cracked cream plates held with gold staples, no railings, crossing a bottomless fissure; dust sifting down; the far lip lit purple.'),
 (14, 'S1', "Kint's Workshop", (19.5, 57.8, -69.5), (10, 66, -71), None, S1M + 'A small cave workshop: a low workbench with a ceramic plate broken into a hundred pieces, an empty jar crusted with dry gold, brushes and felt scraps, a crimson pin cushion with gold pins; warm and melancholy.'),
 (15, 'S1', 'The Drawbridge Winch', (28, 72.3, -70.4), (42, 74, -72.5), None, S1M + 'A brass winch on the edge of a narrow chasm; across it a drawbridge made of a long cracked ceramic slab bound with gold bands stands raised upright on its hinge, chains running back to the winch.'),
 (16, 'S1', 'The Veil Corridor', (26, 75, -70.7), (34, 89, -73.4), None, S1M + 'A long tunnel climbing gently north, then turning east to a doorway veiled with a curtain of tangled grey thread.'),
 (17, 'S1', 'The Joining Room', (43, 83, -72), (60, 90, -74), None, S1M + 'A tall hall twenty-four by sixteen with a roof ten up; two heavy wooden mending tables; a seam of gold inlaid across the floor joining two doll-shaped grooves; a gate in the far wall sealed with a band of gold.'),
 (18, 'S1', 'The Glaze Chute', (70, 85, -72.3), (75, 97, -79), None, S1M + 'A glossy pale-blue glazed slide carved down a red clay cliff six high, brass mending staples running up the crack beside it like ladder rungs, a landing below.'),
 (19, 'S1', 'The P1 Landing', (70, 94, -78.5), (74, 106, -80.4), None, S1M + 'A landing at the foot of a cliff; ahead a tunnel mouth where the red clay gives way to dark violet crystal rock, glowing faintly purple: the border of the next region.'),
 (20, 'S2', 'The Ringing Gallery', (75, 113, -79.3), (79, 126, -81), None, S2M + 'A gallery twenty-four by sixteen; clusters of purple crystal hum in the walls; along one side a strip of pale crazed floor hides a drop beside a narrow mended safe lane; brass trumpets on the walls.'),
 (21, 'S2', 'The Singing Pocket (secret)', (63.2, 121.5, -79.5), (56.5, 119, -80.4), "G.blocks.S02wall.active=false;G.blocks.S02wall.mesh.visible=false;", S2M + 'A small hidden pocket behind a split geode wall, the crystal faces of the split glowing; inside, offerings and a single gilded eye on a ledge.'),
 (22, 'S2', 'The Fork', (77.5, 135, -80.2), (68, 139, -82), None, S2M + 'A fork in the tunnels: one way glints gold with lacquer, the other drops away as a narrow cut over loose plate scree.'),
 (23, 'S2', 'The Kennel Cut', (46.4, 140.8, -80.5), (46, 156, -84.6), None, S2M + 'A steep narrow cut four wide, its floor a river of loose broken pottery scree sliding downhill, kennel niches in the side wall, clusters of crystal spikes hanging from the low ceiling.'),
 (24, 'S2', 'The Lacquer Works', (98, 137.5, -80.3), (108, 146, -83), None, S2M + 'A workshop gallery whose floor ends abruptly at a deep dark crack; a tall brass lever stands at the edge. Beyond the crack rises a sheer smooth cliff face with twelve flush rectangular slab ends set into it, still retracted, like closed drawers in a wall. There are NO stairs, NO staircase and NO steps anywhere in this image; the only way down is a sheer drop.'),
 (25, 'S2', 'The Drawer Steps', (104, 143.8, -80.4), (108, 158, -86.2), "G.S.slabs=12;", S2M + 'A sheer violet geode cliff face above a dark bottomless crack. Twelve separate thick rectangular stone drawers have slid straight out of the cliff face, each a free-floating cantilevered block jutting out horizontally with a wide gap of darkness between it and the next, each one a little lower and further along than the last, brass runner rails visible on their sides, gold mending seams on their tops. It is NOT a staircase: no risers, no stringer, no railing, nothing connecting the blocks, no solid stair mass beneath them, only void under each drawer.'),
 (26, 'S2', 'Lacquer Vats and the Press', (114, 168.5, -84.3), (96, 165, -86), None, S2M + 'A lower workshop floor with glossy pools of amber-gold lacquer, dry vats, long brushes, and at the doorway a heavy gold screw press hanging over a polished pressure plate.'),
 (27, 'S2', 'The Cathedral Approach', (60, 161.5, -84.3), (66, 175, -87), None, S2M + 'A tall approach of violet geode rock; in its far wall a window of clear crystal looks down into a great empty domed chamber with a gold cage lift standing at its far side.'),
 (28, 'S2', 'The Last Mend', (53, 175, -84.5), (45, 167, -85.8), None, S2M + 'A small refuge with a crimson pin cushion bristling with gold pins on a plinth; in its wall a cracked geode panel with hairline gold cracks; quiet before the storm.'),
 (29, 'S2', 'The Throat', (66, 177.3, -85.4), (66, 196, -86), None, S2M + 'A vast cathedral chamber twenty-four by twenty with a roof fourteen up; three tall glowing purple crystal pillars; a floor mosaic of mended plates whose gold seams all converge on an iron-and-gold cage lift at the far wall, its gate sealed with a band of gold.'),
 (30, 'S2', 'The Reliquary Lift', (66, 192, -86.5), (66, 201, -86.4), "G.blocks.gate_lift.active=false;G.blocks.gate_lift.mesh.visible=false;", S2M + 'An open cage lift of dark wood and gold bars at the foot of a tall square shaft, brass rails climbing into darkness, a broken gold seam hanging from the gate.'),
 (31, 'S2', 'The Shaft', (65.4, 198.2, -35.5), (66, 200.4, -4), "G.S.lift.z=-40;", S2M + 'Looking straight up a tall square shaft from inside a rising cage, brass rails, walls of violet crystal rock giving way to red clay strata, a counterweight of stacked mended plates, a pale light far above.'),
 (32, 'Surface', 'The Doors: the green world', (66, 198, 1.4), (66, 240, 2), "G.openDoors();", 'A small dark stone lift house; two heavy gold doors slide open onto a vast, green, vibrant world: rolling hills of bright grass, dark woods, grey stone crags, a winding river, a bright open sky, sunlight pouring in across a floor of mended plates. Breathtaking release; the first open space in the game.'),
]
C = [
 (33, 'Cast', 'Gilt Mender', 'A hunched doll-monk 1.3 tall of burlap and sackcloth, its body patched and seamed all over with thick gold kintsugi seams, its eyes gilded shut with gold leaf, cream ceramic plate shards fused onto its shoulders as armour, holding a mending trowel edged with brass teeth; blind, head cocked, listening.'),
 (34, 'Cast', 'Shard Crab', 'A low creature 0.8 across whose shell is a broken cream-and-crimson ceramic plate mended with gold seams, scuttling on bundled brass-wire legs, small shards breaking off its rim.'),
 (35, 'Cast', 'Lacquer Tender', 'A tall thin doll 1.9 tall of frayed bleached muslin wrapped in brass wire, a corroded tin lacquer pot strapped to its back dripping amber-gold lacquer, a long brush in one hand, its eyes gilded shut.'),
 (36, 'Cast', 'Brass Hound', 'A lean hound 0.8 tall wound entirely from brass wire like a wire sculpture, ribs and jaws of coiled wire, two chips of purple geode crystal glowing as eyes, mid-lunge.'),
 (37, 'Cast', 'The Gilded Twins', 'A mini-boss 2.4 tall: two burlap dolls mended into one body by a thick glowing gold seam down the middle, two heads and four arms, one hand holding a long awl and one a heavy trowel, their gilded eyes shut.'),
 (38, 'Cast', 'The Saint of Seams', 'The area boss, a towering abbess 4.5 tall assembled from many mended dolls and cream porcelain shards, a great glowing gold crack running down her front, a halo of tangled brass wire, eyes gilded shut, holding a huge mending trowel four long; regal, blind, terrible.'),
 (39, 'Cast', 'Old Kint', 'A small elderly doll 1.1 tall of patched grey felt with her own black button eyes, never gilded, holding a broken plate and a fine brush, sitting on a stool; tired, kind and sad.'),
]


def stamp(src, dst, label):
    subprocess.run(['convert', src, '-resize', '1920x', '-gravity', 'SouthWest', '-fill', 'rgba(10,8,12,0.72)', '-draw', 'rectangle 0,%d 520,%d' % (1080 - 34, 1080),
                    '-fill', '#efe3c6', '-font', 'DejaVu-Sans', '-pointsize', '20', '-annotate', '+12+8', label, dst], check=True)


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'shots':
        DOWN = {8, 12, 15, 18, 23, 25, 31}   # shots that are meant to look down (or up); the rest look out at eye level
        json.dump([{'id': i, 'cam': c, 'at': a if i in DOWN else (a[0], a[1], max(a[2], c[2] - .9)), 'state': s} for i, sl, t, c, a, s, x in P], open(sys.argv[2], 'w'), indent=1)
    elif cmd == 'requests':
        m = json.load(open(sys.argv[2])); frm = int(sys.argv[sys.argv.index('--from') + 1]) if '--from' in sys.argv else 1; n = int(sys.argv[sys.argv.index('--n') + 1]) if '--n' in sys.argv else 8
        out = []
        for i, sl, t, c, a, s, x in P:
            refs = [m['blockout'][str(i)], m['style']['plates']] + ([m['style']['clay']] if sl == 'S1' else [m['style']['geode']] if sl == 'S2' else [])
            out.append({'index': i, 'params': {'model': 'nano_banana_2_1', 'aspect_ratio': '16:9', 'resolution': '2k', 'thinking_level': 'high',
                        'prompt': ENV_PRE + x, 'medias': [{'value': v, 'role': 'image_references'} for v in refs]}})
        for i, sl, t, x in C:
            out.append({'index': i, 'params': {'model': 'nano_banana_2_1', 'aspect_ratio': '16:9', 'resolution': '2k', 'thinking_level': 'high',
                        'prompt': CAST_PRE + x, 'medias': [{'value': m['style']['plates'], 'role': 'image_references'}]}})
        sel = [r for r in out if frm <= r['index'] < frm + n]
        print(json.dumps(sel))
    elif cmd == 'record':
        jobs, d = json.load(open(sys.argv[2])), sys.argv[3]; os.makedirs(d, exist_ok=True)
        names = {i: (sl, t) for i, sl, t, *_ in P}; names.update({i: (sl, t) for i, sl, t, x in C})
        for j in jobs:
            i = j['index']; sl, t = names[i]; tmp = os.path.join(d, f'{i:02d}.src')
            r = subprocess.run(['curl', '-sS', '-f', '-o', tmp, j['url']], capture_output=True, text=True)
            if r.returncode: print(i, 'FAILED', r.stderr.strip()); continue
            stamp(tmp, os.path.join(d, f'{i:02d}_{sl}_{t.replace(" ", "_").replace(":", "").replace("(", "").replace(")", "").replace(",", "")}.jpg'), f'{i:02d}  {sl}  {t}'); os.remove(tmp); print(i, 'saved')
