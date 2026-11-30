#!/usr/bin/env python3
"""Scene-by-scene description of the recorded playthrough, for image generation and video-to-video tools.

  python3 timeline.py <outdir>      # writes TIMELINE.md, timeline.json and clips.csv

Times come from the autopilot's deterministic task timeline (24 fps, frame-exact with the recording).
Map facts (IDs, squares, elevations, sizes) come from paper/THE_MENDED_DEEP.md and tools/paper_map.py.
Prompts describe the environment only; the characters in each shot are listed separately (user rule: no hero or enemies
in reference images unless wanted).
"""
import json, os, sys

FPS = 24
STYLE = ('Elden Ring-scale dark fantasy, AAA game screenshot, grounded and heavy, never cute. The land is made of craft materials '
         'the way our world is made of rock: broken plates and fired clay as bedrock, gold mending seams as veins, geode crystal as glow. '
         'Every surface reads first as real cave geology at full scale and shows its craft grain only up close. Tight, claustrophobic '
         'tunnels, light only from the land itself, deep shadow between pools of glow.')

# (start frame, end frame, title, location, camera, action, map description, prompt, characters)
S = [
 (0, 106, 'Arrival: the Shard Fall', 'S1, N01 Shard Fall (12, 12), floor z -60; chamber 16 x 16, roof 8 with a crazed hole to the world above',
  'Third person, low behind the doll, looking down then turning east toward the only tunnel.',
  'The doll drops through a crazed hole in the roof and lands on the chamber floor, then turns east.',
  'A cramped square chamber of red clay strata banded like sediment and threaded with thin brass wire veins. The floor is a bed of broken '
  'pottery plates, cream and bone-coloured, cracked into shards and glued back together with veins of gold. Straight above, a ragged hole '
  'in a crazed ceiling lets down a single pale shaft of light, the only cool light in the scene, catching dust. A small cluster of purple '
  'geode crystal glows in one wall. One low tunnel mouth leads east into darkness.',
  'A cramped underground chamber whose walls are layered red clay strata threaded with fine brass wire veins, the floor a bed of broken '
  'cream pottery plates mended with glowing gold seams. A single pale shaft of light falls from a ragged crazed hole in the ceiling onto '
  'the shards, dust hanging in it. A small purple geode crystal cluster glows in the wall. A low dark tunnel mouth leads away east. '
  'Oppressive, quiet, the moment after a fall.', 'The doll (small burlap knight, button eyes, short blade).'),
 (106, 339, 'R01 to the Craze Gallery; the pocket gives way', 'S1, R01 tunnel (20-32, 10-14) then N02 Craze Gallery (32-46, 6-18), z -60 to -61; H01a crazed pocket (36-40, 10-14) drops 2 to z -63',
  'Close behind the doll in a 4-wide tunnel, then a wider low gallery.',
  'The doll walks the tunnel east; in the gallery a pale crazed floor panel crackles and gives way, dropping the doll 2 units into a shallow pocket.',
  'A tight tunnel 4 units wide and 3.5 high, clay strata on both sides, a dark roof pressing down. It opens into a low gallery whose floor '
  'has one pale square of crazed glaze, fine gold crackle lines all over it, lighter than the plate floor around it. The panel breaks into '
  'a pocket two doll-heights deep lined with soft broken shards, a short slope of plates leading back up.',
  'A narrow underground tunnel of red clay strata with thin brass veins opening into a low gallery; in the floor a square panel of pale '
  'crazed glaze, a fine web of gold crackle lines, half collapsed into a shallow pit of broken cream pottery shards. Dim purple glow from '
  'crystal in the walls, deep shadow overhead. Tense, fragile ground.', 'The doll.'),
 (339, 458, 'Into the Listening Hall', 'S1, R02 to N03 Listening Hall (50-66, 4-20), z -62; roof 6',
  'Behind the doll as it climbs out of the pocket and enters a larger hall.',
  'The doll climbs the plate slope and walks into the hall where a blind Mender stands listening.',
  'A hall 16 x 16 with a roof 6 up. A stripe of loose plate scree crosses the floor (loud underfoot); along the north edge runs a quieter '
  'lane of plates mended flat with gold, with a brass trip wire glinting at ankle height and a stack of heavy platters balanced on a '
  'shelf above it (a deadfall). Brass ear-trumpets are bolted to the walls.',
  'A low underground hall of red clay strata with brass wire veins, floor of broken cream plates mended with gold seams, a band of loose '
  'clinking plate scree across it, a quiet lane of flat gold-mended plates along one wall with a stack of heavy platters balanced on a '
  'shelf above a glinting brass trip wire. Brass horn-shaped listening trumpets bolted to the walls. Purple geode glow, darkness '
  'beyond. Silent, listening.', 'The doll; one Gilt Mender ahead (hunched burlap doll, gold seams, eyes gilded shut, trowel).'),
 (458, 584, 'The blind Mender (E01)', 'S1, N03 Listening Hall, east door (64, 13), z -62',
  'Over the shoulder, framing the Mender in front of the doll.',
  'The Mender hears the doll, turns, raises its trowel in a slow tell; the doll trades blows and kills it.',
  'Same hall: the east doorway is a dark arch in the clay; the Mender stands with its head cocked, gold where its eyes were.',
  'An underground hall of red clay strata and gold-mended plate floor, a dark arched doorway in the east wall, purple crystal glow '
  'casting long shadows, shards scattered from a struggle. Grim, close-quarters.', 'The doll; the Gilt Mender attacking, trowel raised.'),
 (584, 964, 'Junction and the Mended Chapel (CP01)', 'S1, R03/R05: N04 Junction (72-84, 8-20) north along a corridor (76-80, 20-40) to the chapel niche (62-76, 26-34), z -63',
  'Following the doll down corridors, then a close shot as it rests.',
  'The doll crosses the junction, turns north, and kneels at a pin cushion in a side niche to rest.',
  'A crossroads chamber, then a straight corridor north. Off its west side a quiet niche holds the pin cushion: a red cushion bristling '
  'with gold pins on a small wooden plinth, the one warm red in the slice. Gold seams in the walls catch the crystal light.',
  'A narrow underground corridor of red clay strata opening on a small quiet niche, in it a plump crimson pin cushion bristling with '
  'gold pins on a dark wooden plinth, a refuge. Walls veined with brass and gold mending seams, purple geode glow, warm stillness after '
  'danger.', 'The doll, resting.'),
 (964, 1284, 'The Tilting Platter (VT01)', 'S1, R06/R07: N06 platter hinge (78, 40), z -63, down to the Gallery of Saints (78, 54), z -69',
  'Behind the doll looking north along a giant hinged platter, then riding it down.',
  'The doll walks out onto a huge hinged plate; past halfway it tilts down under the doll\'s weight and becomes a ramp into the gallery below.',
  'A vast broken platter 14 long and 5 wide, glazed cream with a gold rim, hinged at the corridor\'s end and held level by a chain and a '
  'gold counterweight. Beyond and 6 below, the long Gallery of Saints glows faintly purple. As it tilts the far end drops to the gallery floor.',
  'A huge cracked ceramic platter used as a hinged ramp, cream glaze with a gold rim, tilting down from a dark corridor into a long gallery '
  'six levels below, a heavy gold counterweight on a chain behind the hinge. Red clay strata walls, purple geode light from below, '
  'vertiginous and precarious.', 'The doll on the platter.'),
 (1284, 1624, 'Gallery of Saints: shattering the floor', 'S1, N07 Gallery of Saints (54-84, 52-66), z -69, roof 9; H01b crazed panel (64-72, 55-62) over the Undercroft 7 below',
  'Behind the doll standing beside a pale crazed panel, facing west down the gallery.',
  'A patrolling Mender walks onto the crazed panel; the doll\'s heavy blow shatters it and the Mender falls into the dark Undercroft.',
  'A long hall 30 x 14 with a roof 9 up. Niches hold statues of saints mended so many times they are more gold than clay; two are mended '
  'face to face. A large rectangle of pale crazed glaze spans the floor; it bursts into a black hole when struck. A lacquer pot gleams on '
  'a ledge at the east end.',
  'A long vaulted underground gallery of red clay strata, niches with tall saint statues of fired clay mended with so much gold they are '
  'more gold than clay, two statues glued face to face. In the floor a large panel of pale crazed glaze exploding into a black pit, shards '
  'and gold dust in the air. Purple geode light, gold glints. Awe and violence.', 'The doll mid heavy swing; a Gilt Mender falling.'),
 (1624, 2129, 'Around the hole to the Fracture (V01)', 'S1, R11: north band of the gallery (y 64), west corridor (44-54, 56-60) to N09 Fracture east lip (46, 58), z -70',
  'Behind the doll, then a slow look west across the Fracture.',
  'The doll skirts the hole, walks the west corridor and stops at the lip of a great crack in the world, waiting for it to settle.',
  'The Fracture is a crack 12 wide that splits the Deep north to south, its floor out of sight 50 below; its walls are torn strata with '
  'broken gold staples bridging old repairs. Across it the Settling Bridge, a span of interlocked plates 2.5 wide, sways. Far off to the '
  'north a raised plate drawbridge and the faint glow of a thread veil (the glimpse V01).',
  'The lip of a colossal fissure splitting an underground world of red clay strata, twelve doll-lengths across and bottomless, its walls '
  'torn layers with snapped gold mending staples hanging over the void. A narrow bridge of interlocked cream ceramic plates spans it, '
  'dust falling from it. Far beyond, a raised drawbridge of plates and a faint pale glow. Purple crystal light, dread and depth.',
  'The doll at the lip.'),
 (2129, 2284, 'The Settling Bridge (R12)', 'S1, R12 Settling Bridge (32-44, 57-59.5), deck z -70.5; H05 the Fracture below',
  'Behind the doll crossing the narrow bridge.',
  'The doll crosses between settles; the deck tilts 10 degrees every 14 seconds after a groan.',
  'A deck of interlocked plates and gold staples, no rails, the void on both sides, the west lip ahead in red strata.',
  'A narrow bridge of interlocking cracked cream plates held with gold staples, no railings, crossing a bottomless fissure in red clay '
  'strata, dust sifting down, the far lip lit purple by crystal, black depth on both sides. Vertigo, tension.', 'The doll crossing.'),
 (2284, 2423, 'Old Kint\'s Workshop (CP02)', 'S1, CP02 Kint\'s Workshop (6-20, 56-70), z -71',
  'Behind the doll, then facing the NPC.',
  'The doll visits Old Kint, the one Mender who never gilded her eyes, mending a single plate.',
  'A small workshop cave: a bench, a plate in a hundred pieces, a jar of gold gone dry, a pin cushion, felt scraps; a quiet refuge on the '
  'west lip.',
  'A small cave workshop cut into red clay strata, a low workbench with a ceramic plate broken into a hundred pieces, an empty jar crusted '
  'with dry gold, brushes, felt scraps, a crimson pin cushion with gold pins. Soft purple crystal glow, warm and melancholy.',
  'The doll; Old Kint (small grey felt doll with button eyes, holding a plate).'),
 (2423, 2674, 'The drawbridge (R15)', 'S1, R14 north along the west lip to N11 the winch (30, 74), z -72; drawbridge spans 34-42',
  'Behind the doll, then a wide look east as the bridge lowers.',
  'The doll works the winch; a drawbridge of plates swings down across the Fracture, opening the shortcut back east.',
  'A brass winch on the west lip; a plate drawbridge 8 long hinged on the west side swings from upright to flat over the narrower north end '
  'of the Fracture.',
  'A drawbridge made of a long cracked ceramic slab with gold bands swinging down across a narrow chasm in red clay strata, chains running '
  'from a brass winch, dust and shards falling into the dark. Purple crystal glow. A shortcut opening.', 'The doll at the winch.'),
 (2674, 2968, 'To the Joining Room', 'S1, R17 corridor (24-28, 64-89) north, then east (28-42, 87-91) through the Thread Veil at (42, 88)',
  'Behind the doll in a long corridor, into the arena.',
  'The doll walks north and east and passes a curtain of grey thread; it knits shut behind.',
  'A long tunnel climbing gently, then a doorway veiled with grey tangled thread opening into a hall 24 x 16 with a roof 10 up. Two mending '
  'tables stand in the hall; a groove of gold runs across the floor between two doll-shaped grooves.',
  'A long narrow tunnel of red clay strata ending at a doorway veiled with a curtain of tangled grey thread, beyond it a tall hall with two '
  'heavy wooden mending tables and a seam of gold inlaid across the floor joining two doll-shaped grooves. Purple glow, ominous.',
  'The doll; the Gilded Twins waiting.'),
 (2968, 3323, 'The Gilded Twins (mini-boss)', 'S1, N14 the Joining Room (42-66, 80-96), z -74',
  'Close third person against a large enemy.',
  'The Twins (two dolls mended into one, four arms) sweep and slam; their seam tears and they split into two dolls; both fall.',
  'The hall: mending tables as cover, the floor scarred by sweeps, gold dust. Through the east gate a sealed gold seam cracks open when they die.',
  'A tall underground hall of red clay strata, two heavy mending tables, floor of gold-mended plates scarred and scattered with shards '
  'and gold dust, a sealed gate in the east wall bound with a seam of gold. Purple crystal light, violent.',
  'The doll fighting the Gilded Twins (two burlap dolls sewn into one body with four arms and a gold seam), later two separate dolls.'),
 (3323, 3736, 'The Glaze Chute to P1 (VT04)', 'S1, east gate (66, 86) to the corridor (66-78, 84-92), the chute (73.5-76.5, 88-98) down 6 to the P1 landing (74, 100), z -74 to -80',
  'Behind the doll, then sliding down a glossy chute.',
  'The doll leaves through the opened gate and slides down a glazed chute to the landing at the border of the next slice.',
  'A glossy pale-blue glazed slide cut into the cliff, 10 long, dropping 6; beside it brass mending staples climb the crack like rungs. '
  'At the bottom a landing and a tunnel north into deeper, purple rock.',
  'A glossy pale-blue glazed ceramic slide carved down a red clay cliff, brass mending staples running up the crack beside it like ladder '
  'rungs, a landing below and a tunnel mouth glowing faintly purple. Motion, descent.', 'The doll sliding.'),
 (3736, 3917, 'S2: the Ringing Gallery', 'S2, R21 north to N16 Ringing Gallery (64-88, 112-128), z -81, roof 6',
  'Behind the doll; it faces a wall crystal and strikes it.',
  'The doll strikes a geode; it rings, and the blind Menders turn toward the sound.',
  'The rock changes: walls of dark violet geode stone speckled with crystal, gold seams, crystals that hum. The east side of the floor is '
  'a crazed fault over a 9-deep drop, with a mended safe lane beside it.',
  'An underground gallery of dark violet geode rock speckled with tiny crystals and veined with gold seams, clusters of glowing purple '
  'crystal in the walls, one ringing with light, a floor of gold-mended cream plates, a pale crazed strip of floor along one side hiding '
  'a drop. Resonant, eerie.', 'The doll striking a crystal; two Gilt Menders turning to the sound.'),
 (3917, 4120, 'Menders in the Ringing Gallery', 'S2, N16 Ringing Gallery', 'Over the shoulder, close fight.',
  'The doll fights the two Menders drawn by the ringing.', 'As above, shards and crystal light.',
  'A fight in a violet geode-rock gallery, gold seams and glowing purple crystal clusters, broken plate floor scattered with shards. Tight, '
  'violent.', 'The doll; Gilt Menders.'),
 (4120, 4518, 'The Fork and the Kennel Cut', 'S2, R23 to N17 the Fork (68-84, 134-142), z -82, then R24 west (46-68, 136-140) to N18 the Kennel Cut head (46, 139)',
  'Behind the doll; a pause looking west into the cut.',
  'At the fork the doll turns west toward hound howls and walks to the top of a scree slope.',
  'A chamber with two ways on: east glints of lacquer and lamps, west a narrow cut of loose plate scree falling away, kennels in the side, '
  'ceiling crystals overhead.',
  'A fork in dark violet geode tunnels, one way glinting gold with lacquer, the other a narrow cut sloping down over loose broken plate '
  'scree, kennel niches in its wall, crystals hanging from the ceiling. Purple light, menace.', 'The doll.'),
 (4518, 4606, 'The Scree Sled (VT06)', 'S2, R25 the sled run (44-48, 140-160), z -82 to -85',
  'Behind the doll riding a plate down the slope at speed.',
  'The doll rides a loose plate down the scree in 4 seconds; the noise wakes the hounds.',
  'A narrow cut 4 wide, its floor a river of loose plate shards sliding downhill, crystal spikes overhead, kennels flashing past.',
  'A steep narrow cut of loose broken pottery scree in dark violet geode rock, a plate sliding down it at speed throwing shards and dust, '
  'crystal spikes hanging from the low ceiling, motion blur. Fast, loud, dangerous.', 'The doll sledding.'),
 (4606, 4758, 'The Brass Hounds', 'S2, foot of the scree (46, 160), z -85', 'Close third person, fast enemies.',
  'Two hounds wound from brass wire chase the doll down; it fights them at the foot of the slope.',
  'The scree foot opening into a corridor; violet rock and gold seams.',
  'The foot of a scree slope in dark violet geode rock, broken plate shards everywhere, gold seams in the walls, purple crystal light, '
  'chaos.', 'The doll; two Brass Hounds (dogs wound from brass wire, geode-chip eyes).'),
 (4758, 5103, 'The Last Mend (CP03)', 'S2, N20 Cathedral Approach (58-72, 160-172) and CP03 the Last Mend (40-54, 166-178), z -86',
  'Behind the doll, then resting.',
  'The doll passes the geode window (V02: the Saint kneeling at the lift) and rests at the last pin cushion.',
  'A cathedral-like approach with a window of clear geode looking down into the arena; a small refuge with a cracked geode panel in its wall.',
  'A tall violet geode-rock approach with a window of clear crystal looking down onto a vast kneeling figure, a small refuge with a crimson '
  'pin cushion bristling with gold pins, a cracked crystal panel in the wall. Hushed, before the storm.', 'The doll resting.'),
 (5103, 5312, 'Into the Throat', 'S2, R30/R31 to N22 the Throat (54-78, 176-196), z -88, roof 14',
  'Behind the doll walking in; the veil closes.',
  'The doll enters the arena; the Saint rises.',
  'A great chamber 24 x 20 with a roof 14 up, three pillars of purple geode, a floor mosaic of mended plates whose seams all run toward a '
  'cage lift at the north wall, sealed with a seam of gold.',
  'A vast underground cathedral chamber of dark violet geode rock, three tall glowing purple crystal pillars, a floor mosaic of broken cream '
  'plates whose gold seams all converge on an iron-and-gold cage lift at the far wall sealed with a band of gold. Awe and dread.',
  'The doll; the Saint of Seams rising (towering figure of mended dolls and plate shards, brass-wire halo).'),
 (5312, 5883, 'The Saint of Seams', 'S2, N22 the Throat', 'Close third person, low angle on a huge enemy.',
  'The doll makes the pillars sing; the blind Saint lunges at them and shatters herself on the crystal; she tears her seam, mended dolls '
  'fall out; she falls.', 'The arena with pillars breaking into crystal shards, gold lacquer rings on the floor.',
  'A colossal fight in a violet geode cathedral, a crystal pillar exploding into purple shards, gold lacquer glowing in a ring on a mosaic '
  'floor of mended plates, dust and shards in the air, a cage lift at the far wall. Epic, violent.',
  'The doll; the Saint of Seams; two Gilt Menders in phase 2.'),
 (5883, 6009, 'To the lift', 'S2, R32 the gate (66, 196) to N23 the lift base (66, 199), z -88',
  'Behind the doll walking into the cage.', 'The gold seam on the gate has cracked; the doll steps into the cage.',
  'An open cage 4 x 4 of dark wood and gold bars on brass rails, a lever, the shaft rising into darkness.',
  'An open cage lift of dark wood and gold bars at the foot of a tall shaft in violet geode rock, brass rails climbing into darkness, a '
  'broken gold seam hanging from the gate. Quiet after battle.', 'The doll stepping in.'),
 (6009, 6393, 'The Reliquary Lift (VT08)', 'S2, VT08 shaft (63-69, 196-202), rising from z -88 to 0',
  'Behind the doll, looking up the shaft as the cage rises.',
  'The cage rises 88 units; strata of the Deep slide past; light grows above.',
  'A square shaft 6 x 6 lined with violet rock giving way to clay, brass rails, a counterweight of stacked mended platters passing on the '
  'way down, a growing pale light at the top.',
  'Looking up a tall square shaft from inside a rising cage lift, brass rails, walls of violet crystal rock and red clay strata sliding past, '
  'a counterweight of stacked mended plates passing, a pale light growing far above. Ascent, hope.', 'The doll riding.'),
 (6393, 6633, 'The doors: the green world', 'Surface, N24 lift house (60-72, 194-206), z 0; the doors face north',
  'Behind the doll facing the doors; they slide apart; daylight floods in.',
  'The doors open on green hills under open sky; the doll walks to the threshold. The demo ends.',
  'A small dark lift house of stone; two heavy gold doors slide apart onto a vast, green, vibrant world: rolling hills of grass, dark woods, '
  'grey crags, a river, open sky. The first open space in the game.',
  'Two heavy gold doors sliding open from a dark stone room onto a vast green vibrant world, rolling grassy hills, dark woods, grey stone '
  'crags, a winding river, a bright open sky, sunlight pouring in across a floor of mended plates. Breathtaking release, a cliffhanger.',
  'The doll at the threshold, seen from behind.'),
]


def ts(f): s = f / FPS; return f'{int(s // 60)}:{s % 60:04.1f}'


def main(out):
    os.makedirs(out, exist_ok=True)
    rows, md = [], ['# The Mended Deep: playthrough timeline for image generation', '',
                    f'Video: `MendedDeep_playthrough.mp4`, 1280 x 720, {FPS} fps, {S[-1][1] / FPS:.1f} s, no HUD or text. '
                    'Clips: `clips/clip_NNN_<start>-<end>s.mp4`, 10 s each. Stills: `stills/`, one every 2 s, named by time.', '',
                    '**Shared style line** (put it before any prompt below):', '', '> ' + STYLE, '',
                    'Prompts describe the environment only; the characters in each shot are listed separately.', '']
    for i, (a, b, title, loc, cam, act, desc, prompt, chars) in enumerate(S, 1):
        clips = list(range(a // (10 * FPS) + 1, (b - 1) // (10 * FPS) + 2))
        rows.append({'scene': i, 'start': ts(a), 'end': ts(b), 'start_s': round(a / FPS, 2), 'end_s': round(b / FPS, 2), 'frames': [a, b - 1],
                     'clips': clips, 'title': title, 'location': loc, 'camera': cam, 'action': act, 'map': desc, 'prompt': prompt, 'characters': chars})
        md += [f'## {i:02d}. {ts(a)} to {ts(b)}  {title}', '', f'- **Clips:** {", ".join(f"{c:03d}" for c in clips)}  (frames {a}-{b - 1})',
               f'- **Where on the map:** {loc}', f'- **Camera:** {cam}', f'- **What happens:** {act}', f'- **The map in this shot:** {desc}', '',
               f'**Image prompt (environment):** {prompt}', '', f'**Characters in frame:** {chars}', '']
    json.dump({'fps': FPS, 'resolution': [1280, 720], 'style': STYLE, 'scenes': rows}, open(os.path.join(out, 'timeline.json'), 'w'), indent=1)
    open(os.path.join(out, 'TIMELINE.md'), 'w').write('\n'.join(md) + '\n')
    n = (S[-1][1] + 10 * FPS - 1) // (10 * FPS)
    with open(os.path.join(out, 'clips.csv'), 'w') as f:
        f.write('clip,file,start_s,end_s,scenes,prompt\n')
        for c in range(1, n + 1):
            a, b = (c - 1) * 10, min(c * 10, S[-1][1] / FPS)
            sc = [r for r in rows if r['start_s'] < b and r['end_s'] > a]
            p = ' Then: '.join(r['prompt'] for r in sc).replace('"', "'")
            f.write(f'{c},clips/clip_{c:03d}_{a:04d}-{int(round(b)):04d}s.mp4,{a},{b:.1f},{" ".join(str(r["scene"]) for r in sc)},"{p}"\n')
    print('scenes', len(rows), 'clips', n)


if __name__ == '__main__':
    main(sys.argv[1])
