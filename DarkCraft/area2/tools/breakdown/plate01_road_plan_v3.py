#!/usr/bin/env python3
"""Plate 01 road to triple-A, plan v3: the live plan.

The user's instruction (2 Dec): "the road to 100% is you working on all the assets I've given ... do not consult me,
it's one level, and I'm leaving all decisions to you." So every step is done here, with the user's own assets, and the
decisions plan v2 asked for are taken below (DECISIONS) with their reasons. Steps keep plan v2's audit problems, shots
and acceptance tests wherever they still apply; the 28 'new model' steps are rewritten as work on the given pieces.

    python3 plate01_road_plan_v3.py      # writes Road_to_AAA/plan_v3.json and Road_to_AAA/PLAN_v3.md
    python3 plate01_road.py init         # the live road takes these steps (step 1's verdicts are kept)
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
ROAD = os.path.join(AREA, 'breakdown', 'plate01', 'Road_to_AAA')
sys.path.insert(0, HERE)
import plate01_road_plan_v2 as v2

V2 = {s[1]: s for s in v2.STEPS}

ASSETS = ('The ten Tripo structural pieces (Map_Pieces/tripo_in/, about 95,000-98,000 triangles each, 8K colour), the Tripo floor '
          '(Map_Pieces/floor/), the Tripo husk (Map_Pieces/dressing/), the doll you gave for the husks (Map_Pieces/dressing/doll/Doll_v1_3_Stuffed_Only_5.fbx: '
          'a 1 m stuffed doll, 43,571 triangles with a 4K colour map, and 16 stuffing meshes inside its body parts), the painting, the plan and the plate dressing already in the level.')

RULES = [
    'Only the assets above. No new generated models and no credits.',
    'The pieces may be edited, not only turned, scaled and moved: deformed (bent, warped, reshaped), welded, displaced from their own textures, '
    'used more than once, and trimmed where a part stands where the plan says nothing stands or is hidden inside other geometry.',
    'Textures may be recoloured, de-lit and given detail made from the pieces\' own maps.',
    'Props the painting shows and the level lacks (shards, cobwebs, rubble, wax, wires) are modelled here, procedurally, with surfaces sampled from the given textures where they exist.',
    'The doll may be changed in any way (you said so): torn, cut, bent, limbs pulled off, stuffing pulled out, grimed.',
    'Passed steps stay passed: each step\'s evidence includes the regression checks of the steps before it, and a step that breaks an earlier one fails.',
]

DECISIONS = [
    ('New 3D pieces', 'No new models. The roof, walls, heap and exit tunnel are made from the given pieces: walls back to true proportions with the roof bent '
     'down to meet them, the roof warped onto the room outline, the heap reshaped into a mound, the tunnel built from wall pieces. You asked for the road to run on the assets you gave.'),
    ('Wall height', 'Walls go back to true proportions (height-to-width stretch at most 1.2) and the roof\'s rim descends to meet each wall top, the way the painting\'s ceiling curves into its walls. '
     'The plan\'s room height holds over the floor: at least 6 m once 1.5 m in from the wall line, 8 m at the dome. Stretching the walls was smearing the strata and lifting the bench and lip off their plan heights.'),
    ('Husk size', 'Match the painting: the painting is the visual target, so the husks take its husk-to-heap proportion.'),
    ('The husks', 'Both husks become the doll you gave, each damaged its own way: torn open with its own stuffing spilling out, limbs bent or missing, grimed. '
     'Done at steps 43 (swap and size), 44 (damage, pose and seat) and 61 (material), in road order.'),
    ('Strata in relief', 'Yes: a displacement pass made from each wall\'s own strata. It adds triangles (well within a PS5 budget) and changes silhouettes, as the painting\'s ledges do.'),
    ('Floor plates in relief', 'Real geometry where the plates meet (the soil lines sink, the rims lift) made from the floor\'s own plate pattern, with chips in the normal map; '
     'no shader-only parallax, because geometry reads in any engine and in the walk-through. The walk grid stays within 2 cm.'),
    ('Texture density', 'A detail layer made from each piece\'s own maps (its fine grain, tiled small and blended over its own colour), plus 4K normal maps baked from the full-density sources. '
     'This is how current games reach 512 px/m, and nothing comes from outside your assets.'),
    ('Floor colour', 'Recolour to the painting\'s white crazed porcelain with dark soil between the plates: done means looking like the painting.'),
]

def S(v2title, phase, **over):
    """A v2 step under a new phase, with any field overridden."""
    ph, t, prob, work, acc, needs, shots, old = V2[v2title]
    return (phase, over.get('title', t), over.get('problem', prob), over.get('work', work), over.get('accept', acc), 'here', over.get('shots', shots), old)

def N(phase, title, problem, work, accept, shots=()):
    return (phase, title, problem, work, accept, 'here', list(shots), None)

def unstretch(pid, now, extra='', shots=()):
    return N('Walls true and on the plan', f'{pid} at true proportions',
             f'{pid} is stretched {now}x taller than its model to reach the roof; its strata look smeared.' + extra,
             f'Rescale {pid} from its full-density source with its height-to-width stretch at most 1.2, and bend the roof\'s rim down over it so its wall top still meets the roof.',
             f'{pid}: height-to-width stretch at most 1.2 (now {now}). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over {pid} and overall. '
             'Its strata no longer smeared in its close-ups (critic).', shots)

W, R, HX, G = 'Walls true and on the plan', 'Roof', 'Heap and exit', 'PS5 geometry'
COLL_ACCEPT = ('95% of render-surface samples within 0.10 m of the collision on every piece. A walk grid from collision matches the render walk grid within 5 cm '
               'on 98% of the walkable cells a player can reach from the spawn (the scorecard\'s reachability rule; grid cells outside the room\'s walls are reported but not counted).')
STEPS = [
    # ---- 1-2 Foundations (step 1 passed; step 2 under way)
    S('Sharper textures', 'Foundations'),
    S('Collision', 'Foundations', accept=COLL_ACCEPT),
    # ---- 3-5 Working base: everything after this edits the full-density pieces
    S('Full-density pieces', 'Working base', problem='The kit ships 30,000 triangles a piece from sources of about 97,000; curves look polygonal. Every later geometry step needs the full-density meshes.'),
    S('No pinholes', 'Working base', work='Weld each piece at export: merge vertices that should coincide and close hairline cracks in the full-density meshes. Shapes do not change.'),
    S('Smooth shading', 'Working base'),
    # ---- 6-31 Walls true and on the plan
    unstretch('P01-N', 1.94, shots=['C02', 'C03', 'W25N']),
    unstretch('P01-S', 1.80, shots=['W12S', 'W16S', 'W17S']),
    unstretch('P01-W', 1.68, ' A slot opens at 4.5-5 m.', shots=['C19', 'C20']),
    unstretch('P01-NE', 1.56, ' The stretch also lifts the bench to 0.85 m.', shots=['C04', 'C05', 'W27N']),
    unstretch('P01-NW', 1.50, shots=['C01', 'C21']),
    unstretch('P01-E', 1.44, ' The stretch also lifts the R01 lip to 0.55 m.', shots=['C08', 'W11E']),
    unstretch('P01-SW', 1.37, shots=['C16', 'C17']),
    N(W, 'Walls unstretched', 'Walls were stretched 1.04-1.94 times taller than their models; strata looked smeared.',
      'Check the seven rescaled pieces together and fix what only shows when they meet.',
      'Every wall piece\'s height-to-width stretch at most 1.2 (scorecard). Wall faces with no roof over them and sky pixels in the walking views no worse than at the start of the road. '
      'Side by side with the painting, the strata read as layers, not smears, in eight walking views (critic).', ['C03', 'C13', 'W02S']),
    S('Clear the open floor', W, work='Re-fit P01-S (turn, move, scale, bend); where its east side wall still stands in the plan\'s open floor, fold it into the south wall line or trim it there.',
      accept='No wall geometry inside the plan\'s open floor. P01-S keeps its alcove.'),
    N(W, 'South alcove on the plan', 'The blind alcove is not at the plan\'s size and place.', 'Fit P01-S\'s alcove to the plan: 3.4 m wide, 2.6 m high, 1.6 m deep, at its plan place.',
      'Alcove width, height and depth each within 0.3 m of the plan; its opening centre within 0.3 m of the plan\'s.', ['C08', 'W12S']),
    S('Exit arch on the plan', W, work='Move or bend P01-E so its arch sits on the plan\'s R01.'),
    N(W, 'Exit arch at plan size', 'The R01 arch reads as a small niche.', 'Bring the arch opening to the plan\'s 3.7 m wide by 3.4 m high, reshaping P01-E where scaling alone can\'t.',
      'Arch opening 3.7 +/- 0.3 m wide and 3.4 +/- 0.3 m high, measured on the mesh.', ['C08', 'W11E', 'W16E']),
    S('Bench at plan height', W, work='Bring the NE bench top to the plan\'s +0.5 m by placing and reshaping P01-NE.'),
    S('Exit lip at plan height', W, work='Bring the R01 lip to the plan\'s +0.3 m by placing and reshaping P01-E.'),
    S('Room outline on the plan', W, work='Fit and bend the wall pieces so their inner faces follow the plan\'s rounded outline.',
      accept='Inner wall faces within 0.5 m of the plan outline on at least 80% of the perimeter (baseline measured at the start).'),
    S('W|NW seam', W, work='Bend the meeting ends of P01-W and P01-NW until they meet.', accept='Seam at most 0.5 m (now 1.7).'),
    S('NW|N seam', W, work='Bend the meeting ends of P01-NW and P01-N until they meet.'),
    S('E|NE seam', W, work='Bend the meeting ends of P01-E and P01-NE until they meet.'),
    S('SE|E seam', W, work='Bend the meeting ends of P01-SE and P01-E until they meet.'),
    S('SW|W seam', W, work='Bend the meeting ends of P01-SW and P01-W until they meet.'),
    S('SW|S seam', W, work='Bend the meeting ends of P01-SW and P01-S until they meet.'),
    N(W, 'S|SE seam', 'P01-S and P01-SE disagree by 6.7 m along their seam.', 'Bend the meeting ends of P01-S and P01-SE until they meet.', 'Seam at most 0.5 m (now 6.7).', ['V_top_open', 'W16S']),
    S('Seam faces', W, work='Blend the joints in shape: no ledges or steps where two pieces meet.'),
    S('Wall feet into the floor', W, work='Sink each wall piece\'s skirt under the floor, by placement or by bending the base, keeping its top on the roof.'),
    S('No light leaks at walking height', W, work='Close the west slot and any opening that lets light out at walking height.'),
    S('No see-through joints', W, work='Overlap or bend the pieces at each joint until no background shows through.'),
    # ---- 32-40 Roof
    N(R, 'Roof rim on the wall line', 'The roof is a flat slab with a ring; 20.6% of wall faces have no roof over them.',
      'Warp the roof in plan so its rim follows the room outline and covers every wall top.',
      'Wall faces with no roof over them at most 5% (now 20.6%), measured by the roof-seal map.', ['V_air_SW', 'V_air_NE', 'W16S']),
    N(R, 'Roof whole', 'The roof model has holes besides the sky hole.', 'Close every hole in the roof except the sky hole, from the roof\'s own surface.',
      'One through-hole (the sky hole); no other hole wider than 0.3 m; colour maps at least 4K.', ['U1', 'U6']),
    N(R, 'Ceiling at plan height', 'The ceiling\'s height over the floor drifts from the plan.', 'Shape the roof\'s underside to the plan\'s dome: 6 m once in from the walls, 8 m at the dome.',
      'Ceiling at least 6 m over 95% of the floor more than 1.5 m from the wall line, 8 +/- 0.5 m under the dome; at least 2.1 m over every walkable cell.', ['U2', 'U4']),
    S('Wall tops meet the roof', R, work='Bend the roof\'s rim and the wall tops until they meet everywhere.',
      accept='0 empty-background gaps in the upper half of the 108 walking views (now {tops_walk}). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%.'),
    S('Roof sealed', R),
    S('Ceiling closed at the edges', R, work='Close the ceiling against the walls round the whole room.'),
    S('Sky hole like the painting', R, work='Warp the roof so its opening takes the painting\'s ragged shape and place.'),
    S('Ceiling hollows', R, work='Deepen the roof\'s underside into hollows and lobes with displacement made from its own surface.',
      accept='At least 6 underside hollows deeper than 0.5 m. Side by side from the plate camera, the ceiling\'s hollows and lobes read like the painting\'s (critic).'),
    S('Roots on the new rim', R),
    # ---- 41-47 Heap and exit
    N(HX, 'Heap reshaped into a mound', 'The heap reads as a ring round a dais; the painting\'s is a mound of porcelain shards.',
      'Reshape P01-C into a terraced mound of its own shards.', 'Reads like the painting\'s heap, not a ring round a dais (critic against the painting).', ['V_plate', 'W13E', 'W22S']),
    N(HX, 'Heap at plan size', 'The heap top is 0.8 m; the plan says terraces to 1.2 m.', 'Scale and shape the heap to its plan footprint and height.',
      'Footprint 4.4 +/- 0.3 m; top 1.2 +/- 0.1 m; husks still resting on it.', ['W10N', 'W11N']),
    S('Husk size', HX, work="Replace both Tripo husks with the doll you gave (dressing/doll/Doll_v1_3_Stuffed_Only_5.fbx) and set its scale from the painting's husk-to-heap ratio.",
      accept="Both husks are the given doll. Husk length to heap width within 15% of the painting's ratio."),
    S('Husks on the new heap', HX, title='Husks on the heap', work='Damage, pose and seat the two dolls: each torn open its own way with its stuffing spilling out, limbs bent or missing, lying along the heap\'s slope.',
      accept='Bearing contact at most 2 cm; poses follow the slope; the two dolls are damaged differently and the stuffing reads as stuffing (critic).'),
    N(HX, 'Exit tunnel built', 'R01 is a shallow niche that leads nowhere; the painting shows a dark tunnel.',
      'Build the first 4 m of the R01 passage behind the arch from the given wall pieces, bent along the passage, roofed with the roof\'s own surface.',
      'Side by side with the painting\'s right-hand tunnel, it reads as a dark, rough tunnel (critic).', ['C08', 'W10E', 'W16E', 'V_plate_art']),
    N(HX, 'Exit tunnel closed and walkable', 'The passage has no ceiling or walls beyond the arch.', 'Close the tunnel and put the exit volume inside it.',
      'A walkable passage at least 4 m deep behind the arch, 2.1 m headroom, no leak rays, exit volume inside.', ['C08']),
    S('Arrival sightline', HX),
    # ---- 48-50 PS5 geometry
    S('Strata in relief', G, work='A displacement pass on each wall made from its own strata.'),
    S('Floor plates in relief', G, work='Floor geometry from its own plate pattern: soil lines sunk, rims lifted; chips in the normal map.'),
    S('Clean silhouettes', G),
    # ---- 51-69 PS5 surfaces
    S('Texture density for PS5', 'PS5 surfaces', work='A detail layer made from each piece\'s own maps, tiled small and blended over its own colour; 4K normal maps baked from the full-density sources.'),
    S('One rock palette', 'PS5 surfaces'), S('De-lit colour', 'PS5 surfaces'), S('Seam colour', 'PS5 surfaces'),
    S('Strata read', 'PS5 surfaces'), S('Gold seams', 'PS5 surfaces'), S('Floor like porcelain', 'PS5 surfaces'), S('Crazed rims', 'PS5 surfaces'),
    S('Ceiling material', 'PS5 surfaces'), S('Heap porcelain', 'PS5 surfaces'), S('Husk material', 'PS5 surfaces', work="The doll's own colour map aged toward the painting's husks: grey-brown, grimy and fibrous, the stuffing soiled where it spills."), S('Brass', 'PS5 surfaces'),
    S('Candle wax', 'PS5 surfaces'), S('Fungus material', 'PS5 surfaces'), S('Normal maps consistent', 'PS5 surfaces'), S('Roughness and metal sane', 'PS5 surfaces'),
    S('Grime and wear', 'PS5 surfaces'), S('Texture memory', 'PS5 surfaces'), S('Materials engine-ready', 'PS5 surfaces'),
    # ---- 70-83 Dressing
    *[S(t, 'Dressing') for t in ('Shards round the heap', 'Shards at wall bases', 'Cobwebs', 'Rubble and dust', 'Candles as in the painting', 'Wax drips', 'Fungus clusters',
                                 'Wire loom', 'Roots', 'Alcove contents', 'Dust in the shaft', 'Prop sizes and contacts', 'Dressing budget', 'Dressing like the painting')],
    # ---- 84-91 Light
    *[S(t, 'Light') for t in ('Global illumination and probes', 'Candle light', 'Shaft', 'Sky in the opening', 'Fungus light', 'Dark walls lifted', 'Floor and heap lit',
                              'Grade, haze and contact shadows')],
    # ---- 92-97 Engine
    S('Collision for the final pieces', 'Engine', accept='Same acceptance as step 2, on the final pieces.'),
    *[S(t, 'Engine') for t in ('LODs and lightmap UVs', 'LOD transitions', 'Navmesh, spawn and exit', 'No invisible walls', 'Golden path and performance')],
    # ---- 98-100 Sign-off
    *[S(t, 'Sign-off') for t in ('Colour and structure match', 'Blind panel', 'PS5 sign-off')],
]

PHASES = [
    ('Foundations', 'Under way.'),
    ('Working base', 'The full-density pieces, welded and smooth: every later geometry step edits these.'),
    ('Walls true and on the plan', 'Walls back to true proportions with the roof bent down to meet them, then every plan feature, seam and joint.'),
    ('Roof', 'The roof warped onto the outline, sealed, at plan height, with the painting\'s sky hole and hollows.'),
    ('Heap and exit', 'The heap as a mound, the husks on it, and a real tunnel behind the arch.'),
    ('PS5 geometry', 'Relief where the painting has it, clean silhouettes.'),
    ('PS5 surfaces', 'Texture density, materials and colour to the painting.'),
    ('Dressing', 'Everything the painting shows, made properly.'),
    ('Light', 'Lit like the painting, with current-generation features.'),
    ('Engine', 'Game-ready once geometry is locked.'),
    ('Sign-off', 'Checked whole, against the painting and the bar.'),
]

# plan v2 step titles that changed name, for the findings
RENAMED = {'Roof v2 seated': 'Wall tops meet the roof', 'Husks on the new heap': 'Husks on the heap', 'South wall v2 concept': 'Clear the open floor',
           'South wall v2 fitted': 'S|SE seam', 'Exit tunnel concept': 'Exit tunnel built', 'Exit tunnel fitted': 'Exit tunnel closed and walkable',
           'Heap v2 concept': 'Heap reshaped into a mound', 'Heap v2 fitted': 'Heap at plan size', 'Heap at plan height': 'Heap at plan size'}

def build(void=None):
    void = void or {}
    keys = ('pinholes', 'pinhole_views', 'tops_walk', 'tops_walk_500', 'closeups_with_slivers', 'U3_gap_pct', 'U5_gap_pct', 'near_black_walk_mean', 'near_black_W04W')
    fill = {k: (format(void[k], ',') if isinstance(void.get(k), int) else void.get(k, '?')) for k in keys}
    assert len(STEPS) == 100, len(STEPS)
    steps = []
    for n, (ph, title, prob, work, acc, needs, shots, old) in enumerate(STEPS, 1):
        steps.append({'n': n, 'phase': ph, 'title': title, 'problem': prob.format(**fill), 'work': work, 'accept': acc.format(**fill),
                      'needs': needs, 'shots': list(shots), 'v1_step': old, 'status': 'passed' if n == 1 else ('in progress' if n == 2 else 'to do')})
    num = {s['title']: s['n'] for s in steps}
    assert len(num) == 100, 'step titles must be unique'
    assert [p for p, _ in PHASES] == list(dict.fromkeys(s['phase'] for s in steps)), 'phases out of order'
    finds = []
    for title, text, key, titles in v2.FINDINGS:
        ts = list(dict.fromkeys(RENAMED.get(t, t) for t in titles if RENAMED.get(t, t) in num))
        finds.append({'title': title, 'text': text.format(**fill), 'steps': [num[t] for t in ts], 'step_titles': ts})
    return {'version': 3, 'assets': ASSETS, 'rules': RULES, 'decisions': [{'question': q, 'decision': d} for q, d in DECISIONS],
            'bar': [{'area': a, 'target': t} for a, t in v2.BAR], 'phases': [{'name': a, 'why': b} for a, b in PHASES],
            'findings': finds, 'steps': steps, 'counts': {'here': 100}}

if __name__ == '__main__':
    vp = os.path.join(ROAD, 'audit', 'void_summary.json'); void = json.load(open(vp)) if os.path.exists(vp) else None
    plan = build(void); json.dump(plan, open(os.path.join(ROAD, 'plan_v3.json'), 'w'), indent=1)
    esc = lambda t: t.replace('|', '\\|')
    L = ['# Road to AAA, plan v3 (the live plan)', '',
         'You asked for the road to run on the assets you gave, with every decision mine. All 100 steps are done here. Plan v2 (`PLAN_v2.md`) is the audit version it came from.', '',
         f'**Assets.** {ASSETS}', '', '## Rules', ''] + [f'- {r}' for r in RULES] + ['', '## Decisions', '']
    L += [f'- **{q}.** {d}' for q, d in DECISIONS]
    L += ['', '## The PS5 bar', ''] + [f'- **{b["area"]}:** {b["target"]}' for b in plan['bar']]
    L += ['', '## What the screenshots show', '']
    L += [f'- **{f["title"]}.** {f["text"]} Steps {", ".join(str(k) for k in f["steps"])}.' for f in plan['findings']]
    L += ['', '## The 100 steps', '']
    cur = None
    for s in plan['steps']:
        if s['phase'] != cur:
            cur = s['phase']; L += ['', f'### {cur}', '', '| % | Step | Problem (shots) | Work | Acceptance |', '|---|---|---|---|---|']
        shots = ', '.join(s['shots'])
        st = ' (passed)' if s['status'] == 'passed' else (' (in progress)' if s['status'] == 'in progress' else '')
        L.append(f'| {s["n"]} | {esc(s["title"])}{st} | {esc(s["problem"])}{" (" + shots + ")" if shots else ""} | {esc(s["work"])} | {esc(s["accept"])} |')
    open(os.path.join(ROAD, 'PLAN_v3.md'), 'w').write('\n'.join(L) + '\n')
    print('plan v3:', len(plan['steps']), 'steps |', len(plan['phases']), 'phases |', len(plan['findings']), 'findings')
