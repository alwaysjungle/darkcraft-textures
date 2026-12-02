#!/usr/bin/env python3
"""Plate 01: the road to triple-A, 1% at a time.

0% is today's level, not AAA. 100% is full AAA quality. Each 1% is one real fix with an acceptance test. The road moves on
only when a blind critic passes the step: a fresh reviewer that sees the goal, the acceptance test and the evidence, never how
the work was done or what the builder thinks of it. If the critic fails a step, we stay at that percent and fix it.

    python3 plate01_road.py init                     # write road.json (keeps progress already recorded)
    python3 plate01_road.py scorecard [out.json]     # measure the level now (default Road_to_AAA/scorecard.json)
    python3 plate01_road.py record N verdict.json    # store the critic's verdict for step N; only a PASS moves the road on
    python3 plate01_road.py readme                   # Road_to_AAA/README.md from road.json
"""
import json, os, sys, glob, struct, io, datetime
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
B = os.path.join(AREA, 'breakdown', 'plate01'); KIT = os.path.join(B, 'Map_Pieces', 'kit'); ROAD = os.path.join(B, 'Road_to_AAA')
NEW, HEREW, CALL = 'new model', 'here', 'your call'

# (phase, title, the work, the acceptance test, what it needs)
STEPS = [
# ---- 1-8: foundations we never throw away (pipeline and plan fixes that stay valid when pieces are regenerated)
('Foundations', 'Sharper textures', 'Export each piece\'s colour map at 4096 from its 8K source (normal and roughness stay 2048).',
 'Every structural piece\'s base colour is 4096 px. Texel density at least doubles on every piece (scorecard). The plate view is otherwise unchanged and the walk-through still loads.', HEREW),
('Foundations', 'Collision', 'A simplified collision mesh per piece (at most 2,500 triangles).',
 '95% of render-surface samples lie within 0.10 m of the collision. A walk grid from collision matches the render walk grid within 5 cm on 98% of walkable cells.', HEREW),
('Foundations', 'LODs', 'LOD1 (about 40%) and LOD2 (about 12%) per piece.',
 'Mean surface deviation LOD1 at most 2 cm, LOD2 at most 8 cm. Triangle counts recorded.', HEREW),
('Foundations', 'Lightmap UVs', 'A second UV set (UV2) per piece for baked light.',
 'UV2 present on every piece. 0% overlapping area. At least 55% of the UV square used.', HEREW),
('Foundations', 'Navmesh', 'A walkable navmesh from collision (agent radius 0.3 m, step 0.45 m, slope 45 degrees).',
 'A path joins the spawn to the exit. Area within 5% of the reachable walk-grid area. No navmesh inside walls.', HEREW),
('Foundations', 'Spawn and exit', 'The N01 spawn on the heap and an R01 exit trigger in the passage, exported with the kit.',
 'Spawn stands on walkable ground with at least 2.1 m headroom. The exit volume spans the passage. Path spawn to exit at most 25 m.', HEREW),
('Foundations', 'R01 arch on the plan', 'Move P01-E so its arch sits on the plan\'s R01.',
 'Arch centre within 0.3 m of the plan (now about 1 m south). Seams E|NE and SE|E no worse by more than 0.2 m. Passage still walkable.', HEREW),
('Foundations', 'Dressing materials fixed for glTF', 'Export the hanging roots and clay-strata parts with valid texture coordinates.',
 'No texture in P01-DRESSING points at a missing UV set. The roots show their texture in the walk-through.', HEREW),
# ---- 9-40: seal and correct the structure
('Structure', 'Roof v2 concept', 'A new roof concept image from the roof brief.',
 'Rim follows the room outline as a flat seat ring, porous lobed underside, ragged crazed sky hole. Judged against the brief and the art\'s ceiling.', NEW),
('Structure', 'Roof v2 model', 'The roof as a 3D model.',
 'One through-hole (the sky hole), no other hole wider than 0.3 m, at least 6 underside cavities deeper than 0.5 m, colour maps at least 4K.', NEW),
('Structure', 'Roof v2 seated', 'Fit and seat the new roof on the walls.',
 'Wall faces with no roof over them at most 5% (now 21%). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%.', NEW),
('Structure', 'Roof sealed', 'Close every leak above the walls.',
 'Upward leak rays at most 30 of about 33,700 (now 396), none over a wall top.', NEW),
('Structure', 'Sky hole like the art', 'The hole\'s opening placed and sized like the art\'s.',
 'From the plate camera, the opening\'s centroid within 3% of frame width of the art\'s sky opening, area within 25%.', NEW),
('Structure', 'Ceiling cavities', 'The underside reads as the art\'s cavernous ceiling.',
 'Side by side from the plate camera, the ceiling\'s hollows and lobes read like the art\'s (critic).', NEW),
('Structure', 'Roots on the new rim', 'Re-hang the roots from the new hole rim.',
 'Every strand\'s top within 5 cm of the rim. No strand passes through the roof.', HEREW),
('Structure', 'P01-S v2 concept', 'P01-S without its east side wall, the blind alcove kept.',
 'Open floor along its east edge, alcove 3.4 x 2.6 x 1.6 m. Judged against the map piece.', NEW),
('Structure', 'P01-S v2 fitted', 'Fit the new P01-S.',
 'S|SE seam disagreement at most 1.0 m (now 6.7). No wall standing in the plan\'s open floor.', NEW),
('Structure', 'Arrival sightline', 'Clear view from the heap to the exit.',
 'From the heap top, at least 90% of the R01 opening is visible (sight-line test).', NEW),
('Structure', 'West wall sealed', 'Close the W|NW seam and its slot.',
 'W|NW seam at most 0.5 m (now 1.7). Zero level leak rays (now 225).', NEW),
('Structure', 'NW|N seam', 'Make P01-NW and P01-N meet.', 'Seam at most 0.5 m (now 1.6).', NEW),
('Structure', 'E|NE seam', 'Make P01-E and P01-NE meet.', 'Seam at most 0.5 m (now 2.2).', NEW),
('Structure', 'SE|E seam', 'Make P01-SE and P01-E meet.', 'Seam at most 0.5 m (now 1.8).', NEW),
('Structure', 'SW|W seam', 'Make P01-SW and P01-W meet.', 'Seam at most 0.5 m (now 1.4).', NEW),
('Structure', 'SW|S seam', 'Make P01-SW and P01-S meet.', 'Seam at most 0.5 m (now 1.3).', NEW),
('Structure', 'Seam faces', 'No visible steps where pieces meet.',
 'No step in a wall face larger than 0.3 m at any seam, in eight walking views (critic).', NEW),
('Structure', 'Bench at plan height', 'The NE bench at the plan\'s +0.5 m.', 'Bench top 0.5 +/- 0.1 m along its run (now about 0.86).', NEW),
('Structure', 'R01 lip at plan height', 'The lip at the plan\'s +0.3 m.', 'Lip 0.3 +/- 0.05 m (now 0.55).', NEW),
('Structure', 'Heap at plan height', 'The heap\'s terraces up to the plan\'s +1.2 m.', 'Heap top 1.2 +/- 0.1 m (now 0.8).', NEW),
('Structure', 'Walls unstretched', 'Walls at true proportions.',
 'Every wall piece\'s height-to-width scale at most 1.2 (now up to 1.94), wall tops still meeting the roof.', NEW),
('Structure', 'P01-N v2', 'Regenerate P01-N at true proportions.', 'Scale ratio at most 1.2, seams with neighbours at most 0.5 m.', NEW),
('Structure', 'P01-NE v2', 'Regenerate P01-NE at true proportions.', 'Scale ratio at most 1.2, seams at most 0.5 m, bench at plan height.', NEW),
('Structure', 'P01-NW v2', 'Regenerate P01-NW at true proportions.', 'Scale ratio at most 1.2, seams at most 0.5 m.', NEW),
('Structure', 'P01-W v2', 'Regenerate P01-W at true proportions.', 'Scale ratio at most 1.2, seams at most 0.5 m.', NEW),
('Structure', 'P01-E v2', 'Regenerate P01-E at true proportions.', 'Scale ratio at most 1.2, arch on the plan, lip at plan height.', NEW),
('Structure', 'P01-SW v2', 'Regenerate P01-SW at true proportions, outcrop kept.', 'Scale ratio at most 1.2, seams at most 0.5 m.', NEW),
('Structure', 'P01-SE v2', 'Regenerate P01-SE at true proportions.', 'Scale ratio at most 1.2, seams at most 0.5 m.', NEW),
('Structure', 'Heap v2 concept', 'A mound of white porcelain shards with gold seams, terraced to 1.2 m.',
 'Reads like the art\'s heap, not a ring round a dais (critic against the art).', NEW),
('Structure', 'Heap v2 fitted', 'Fit the new heap at plan size.', 'Footprint 4.4 m +/- 0.3, top 1.2 +/- 0.1 m.', NEW),
('Structure', 'Husks on the new heap', 'Drape the husks over the new heap like the art.', 'Bearing contact at most 2 cm, poses follow the slope (critic).', HEREW),
('Structure', 'Husk size', 'Decide the husk size and match it to the art.', 'Husk length to heap width within 15% of the art\'s ratio.', CALL),
# ---- 41-58: surfaces
('Surfaces', 'One rock palette', 'Bring every wall piece to one shared clay palette.',
 'Each wall piece\'s median albedo within delta-E 5 of a target taken from the art\'s walls.', HEREW),
('Surfaces', 'De-lit albedo', 'Remove the shading baked into the colour maps.', 'Albedo brightness versus each mesh\'s own occlusion: correlation at most 0.2.', HEREW),
('Surfaces', 'Seam colour', 'No colour jump where pieces meet.', 'Mean delta-E across each seam at most 3.', HEREW),
('Surfaces', 'Close-up detail', 'A detail layer for walking distance.', 'Effective texel density at least 256 px/m on walls.', HEREW),
('Surfaces', 'Strata read', 'Horizontal clay strata on the walls as in the art.', 'Side by side with the art, the walls read as layered strata (critic).', NEW),
('Surfaces', 'Gold seams', 'Kintsugi seams as gold metal with a faint glow.', 'Gold texels metallic at least 0.9, roughness at most 0.35, glow visible in dark areas.', HEREW),
('Surfaces', 'Floor tone', 'Keep your P01-SE floor pattern, match the art\'s floor value and colour.', 'Floor region within delta-E 6 of the art.', CALL),
('Surfaces', 'Crazed rims', 'Fine crackle on the hole rim, the alcove lip and the shards.', 'Crackle visible at walking distance (critic against the art).', HEREW),
('Surfaces', 'Ceiling material', 'Porous clay with crackle on the roof underside.', 'Reads like the art\'s ceiling (critic).', HEREW),
('Surfaces', 'Heap porcelain', 'White glaze with gold seams on the heap.', 'Reads like the art\'s shards (critic).', HEREW),
('Surfaces', 'Husk material', 'Knitted or burlap husks with stitching like the art.', 'Reads like the art\'s dolls at walking distance (critic).', HEREW),
('Surfaces', 'Brass', 'The wire frame as aged brass.', 'Metallic at least 0.9 on brass, reads as brass in the walk-through.', HEREW),
('Surfaces', 'Candle wax', 'Translucent wax and real flames.', 'Wax lets light through at the edges, flames emissive (critic).', HEREW),
('Surfaces', 'Fungus', 'Amber translucent fungus with glow.', 'Matches the art\'s fungus colour within delta-E 8, glow visible.', HEREW),
('Surfaces', 'Normal maps consistent', 'One tangent-space convention across the kit.', 'No lighting inversion on any piece in a test render under a moving light.', HEREW),
('Surfaces', 'Roughness and metal sane', 'Physically sensible values everywhere.', 'Metallic at most 0.05 on clay, rock and porcelain.', HEREW),
('Surfaces', 'Texture memory', 'A texture budget for the room.', 'Total at most 512 MB block-compressed, recorded per piece.', HEREW),
('Surfaces', 'Materials engine-ready', 'One material per surface type, named for engine import.', 'Material list complete, no duplicates, every texture used.', HEREW),
# ---- 59-75: dressing
('Dressing', 'Shards round the heap', 'Scatter porcelain shards round the heap like the art.', 'Density within 25% of the art\'s in the plate view.', HEREW),
('Dressing', 'Shards at wall bases', 'Shards along the wall bases and the bench.', 'Present where the art has them (critic).', HEREW),
('Dressing', 'Cobwebs', 'Cobwebs where the art has them.', 'At least 4 visible in the plate view, at the art\'s places.', HEREW),
('Dressing', 'Rubble and dust', 'Small rubble and dust at wall bases.', 'Wall bases no longer meet the floor in a clean line (critic).', HEREW),
('Dressing', 'Candles as in the art', 'Candle count and places from the art.', 'Every candle the art shows, within 0.5 m of its traced place.', HEREW),
('Dressing', 'Wax drips', 'Drips and puddles under the candles.', 'Present under every candle (critic).', HEREW),
('Dressing', 'Fungus clusters', 'F1 and F2 at the art\'s sizes.', 'Cluster sizes within 20% of the art-derived sizes.', HEREW),
('Dressing', 'Wire loom', 'The W1 loom\'s strands and pegs as in the art.', 'Strand count and layout match the art (critic).', HEREW),
('Dressing', 'Roots', 'Root density and length as in the art.', 'Strand count within 25% of the art\'s, lengths within 25%.', HEREW),
('Dressing', 'Alcove contents', 'The alcove and niches dressed as in the art.', 'Matches the art (critic).', HEREW),
('Dressing', 'Soot and stains', 'Soot above the candles, stains on the walls.', 'Present above every candle (critic).', HEREW),
('Dressing', 'Dust in the shaft', 'Dust motes in the light shaft.', 'Visible in the shaft in the plate view (critic).', HEREW),
('Dressing', 'Prop sizes', 'Every prop at its art-derived size.', 'Every prop within 10% of its art-derived size.', HEREW),
('Dressing', 'Contacts', 'Every prop sits properly.', 'No prop floating more than 1 cm or sunk more than 3 cm.', HEREW),
('Dressing', 'Dressing budget', 'Triangle and draw-call budget for the dressing.', 'Dressing at most 150k triangles and 60 draw calls.', HEREW),
('Dressing', 'Dressing like the art', 'Plate-view dressing pass.', 'Side by side, the dressing reads like the art (critic).', HEREW),
('Dressing', 'Dressing clear of the route', 'Walking views read intentional.', 'Nothing blocks the golden path; no clutter in the walking views (critic).', HEREW),
# ---- 76-87: light and atmosphere
('Light', 'Candle pools', 'Warm candle light on the walls like the art.', 'Wall brightness near each candle within 6 L of the art.', HEREW),
('Light', 'Shaft', 'The beam\'s angle, width and brightness like the art.', 'Beam region within 6 L of the art; angle within 5 degrees.', HEREW),
('Light', 'Sky opening', 'Sky brightness and bloom like the art.', 'Sky opening region within 8 L of the art.', HEREW),
('Light', 'Fungus light', 'Light pools round the fungus.', 'Pools visible, fungus regions within 8 L of the art.', HEREW),
('Light', 'Walls lit like the art', 'Wall light by region.', 'Every wall region within 6 L of the art (now -6 to -12).', HEREW),
('Light', 'Floor lit like the art', 'Floor light.', 'Floor region within 6 L of the art (now about +9).', HEREW),
('Light', 'Heap lit like the art', 'Heap light.', 'Heap region within 5 L of the art.', HEREW),
('Light', 'Grade', 'Colour grade.', 'Frame mean colour within delta-E 4 of the art.', HEREW),
('Light', 'Contrast and vignette', 'Contrast and vignette like the art.', 'Luminance histogram within 10% of the art (earth mover distance on L).', HEREW),
('Light', 'Haze', 'Depth haze like the art.', 'Far-wall contrast within 15% of the art (critic).', HEREW),
('Light', 'Contact shadows', 'Occlusion at wall bases and under props.', 'Visible contact shadows (critic).', HEREW),
('Light', 'Engine lighting spec', 'Baked-light settings, light list and probes, exported.', 'Spec file complete; lights match the renders.', HEREW),
# ---- 88-96: play, engine and QA
('Play and engine', 'Golden path', 'A bot walks spawn to exit.', 'Reaches the exit with no stuck point, in at most 20 s at walking speed.', HEREW),
('Play and engine', 'Coverage', 'Every walkable cell checked.', 'Every walkable cell reachable or deliberately blocked, with a report.', HEREW),
('Play and engine', 'No invisible walls', 'Collision against render.', 'No collision where nothing is drawn; no drawn floor without collision.', HEREW),
('Play and engine', 'Headroom', 'Clearance along the route.', 'At least 2.1 m headroom along the whole golden path.', HEREW),
('Play and engine', 'The exit reads', 'Landmarking.', 'From the spawn, the exit lies within 30 degrees of the forward view and is lit.', HEREW),
('Play and engine', 'Performance', 'Room budget.', 'At the plate camera: at most 500k visible triangles and 200 draw calls.', HEREW),
('Play and engine', 'LOD transitions', 'No popping.', 'Flythrough frames show no visible popping (critic).', HEREW),
('Play and engine', 'glTF valid', 'Validator clean.', '0 errors across every kit file.', HEREW),
('Play and engine', 'Naming and pivots', 'Engine conventions.', 'Names, pivots and folders follow one documented convention.', HEREW),
# ---- 97-100: match the art and sign off
('Sign-off', 'Colour match', 'Plate camera against the art.', 'Region-weighted delta-E at most 6 (now about 10).', HEREW),
('Sign-off', 'Structure match', 'Edges against the art through the overlay.', 'Edge overlap with the art at least 0.6.', HEREW),
('Sign-off', 'Blind panel', 'Three fresh critics compare the render with the art.', 'All three judge it the same scene at AAA quality.', HEREW),
('Sign-off', 'AAA sign-off', 'Final review set and archive.', 'A fresh critic signs off the walking views, the GIF and the archive.', HEREW),
]
assert len(STEPS) == 100, len(STEPS)

def load():
    p = os.path.join(ROAD, 'road.json')
    return json.load(open(p)) if os.path.exists(p) else None

def save(r): json.dump(r, open(os.path.join(ROAD, 'road.json'), 'w'), indent=1)

def init():
    old = load() or {}; byid = {s['id']: s for s in old.get('steps', [])}
    steps = []
    for i, (ph, title, work, accept, needs) in enumerate(STEPS, 1):
        o = byid.get(i, {})
        steps.append({'id': i, 'phase': ph, 'title': title, 'work': work, 'accept': accept, 'needs': needs,
                      'status': o.get('status', 'pending'), 'attempts': o.get('attempts', [])})
    r = {'name': 'Plate 01: the road to triple-A', 'rule': '0% is today\'s level, 100% is full AAA. Each step is 1%. A step counts only when a fresh, blind critic passes it; if it fails, we stay at that percent and fix it.',
         'percent': sum(1 for s in steps if s['status'] == 'passed'), 'steps': steps}
    save(r); return r

# ---------------------------------------------------------------- the scorecard: the level, measured
CT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}; NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}
def glb(p):
    b = open(p, 'rb').read(); off = 12; j = None; bin_ = b''
    while off < len(b):
        L, T = struct.unpack('<II', b[off:off + 8]); c = b[off + 8:off + 8 + L]; off += 8 + L
        if T == 0x4E4F534A: j = json.loads(c)
        elif T == 0x004E4942: bin_ = c
    return j, bin_
def acc(j, b, i):
    a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]; n = a['count'] * NC[a['type']]; o = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    return np.frombuffer(b, CT[a['componentType']], n, o).reshape(a['count'], NC[a['type']])

def piece_stats(p):
    from PIL import Image
    j, b = glb(p); A = UVA = 0.0; uv2 = True; tris = 0; bad_uv = []
    for m in j['meshes']:
        for pr in m['primitives']:
            P = acc(j, b, pr['attributes']['POSITION']).astype(float); I = acc(j, b, pr['indices']).reshape(-1, 3).astype(int); tris += len(I)
            A += 0.5 * np.linalg.norm(np.cross(P[I[:, 1]] - P[I[:, 0]], P[I[:, 2]] - P[I[:, 0]]), axis=1).sum()
            if 'TEXCOORD_0' in pr['attributes']:
                U = acc(j, b, pr['attributes']['TEXCOORD_0']).astype(float); a_ = U[I[:, 1]] - U[I[:, 0]]; c_ = U[I[:, 2]] - U[I[:, 0]]
                UVA += 0.5 * np.abs(a_[:, 0] * c_[:, 1] - a_[:, 1] * c_[:, 0]).sum()
            uv2 = uv2 and 'TEXCOORD_1' in pr['attributes']
    sizes = {}; base = None
    for mi, mat in enumerate(j.get('materials', [])):
        refs = {'base': (mat.get('pbrMetallicRoughness') or {}).get('baseColorTexture'), 'normal': mat.get('normalTexture'),
                'rough_metal': (mat.get('pbrMetallicRoughness') or {}).get('metallicRoughnessTexture'), 'emissive': mat.get('emissiveTexture')}
        for k, ref in refs.items():
            if not ref: continue
            if ref.get('texCoord', 0) != 0: bad_uv.append(f"{mat.get('name')}:{k}:texCoord {ref.get('texCoord')}")
            im = j['images'][j['textures'][ref['index']]['source']]; v = j['bufferViews'][im['bufferView']]
            w, h = Image.open(io.BytesIO(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])).size
            sizes.setdefault(k, []).append(w)
            if k == 'base' and base is None: base = (w, h)
    dens = float(np.sqrt(min(UVA, 1.0) * base[0] * base[1] / max(A, 1e-9))) if base else None
    return {'tris': tris, 'area_m2': round(A, 1), 'texture_px': {k: max(v) for k, v in sizes.items()}, 'texel_density_px_per_m': round(dens) if dens else None,
            'uv2': uv2, 'missing_uv_refs': bad_uv, 'mb': round(os.path.getsize(p) / 1e6, 2)}

def art_match(render):
    """Region colour difference against the art, by plan surface (Lab), from the plate-camera render."""
    from PIL import Image
    from collections import defaultdict
    L = np.load(os.path.join(B, 'Foundation', 'Regions', 'regions.npz'))['label'][::4, ::4]; R = json.load(open(os.path.join(B, 'Foundation', 'Regions', 'regions.json')))['regions']
    ref = np.asarray(Image.open(os.path.join(B, 'Foundation', 'Reference', 'Plate01_Shard_Fall.png')).convert('RGB').resize((L.shape[1], L.shape[0]), Image.BOX)).astype(float)
    ren = np.asarray(Image.open(render).convert('RGB').resize((L.shape[1], L.shape[0]), Image.BOX)).astype(float)
    def lab(a):
        a = a / 255.; a = np.where(a > 0.04045, ((a + 0.055) / 1.055) ** 2.4, a / 12.92); xyz = a @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T / np.array([0.9505, 1, 1.089])
        f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116); return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)
    grp = defaultdict(list)
    for i, it in enumerate(R): grp[(it.get('plan') or {}).get('surface') or it['class']].append(i + 1)
    out = {}; dE = dL = wt = 0.0
    for s, ids in grp.items():
        m = np.isin(L, ids)
        if m.sum() < 120: continue
        a, c = lab(ref[m].mean(0)), lab(ren[m].mean(0)); e = float(np.linalg.norm(c - a))
        out[s] = {'dL': round(float(c[0] - a[0]), 1), 'dE': round(e, 1)}; dE += e * m.sum(); dL += abs(c[0] - a[0]) * m.sum(); wt += m.sum()
    return {'weighted_dE': round(dE / wt, 2), 'weighted_abs_dL': round(dL / wt, 2), 'frame_dL': round(float(lab(ren.reshape(-1, 3).mean(0))[0] - lab(ref.reshape(-1, 3).mean(0))[0]), 1), 'by_surface': out}

def scorecard(out=None):
    kit = json.load(open(os.path.join(KIT, 'kit.json'))); leaks = json.load(open(os.path.join(KIT, 'leaks.json'))) if os.path.exists(os.path.join(KIT, 'leaks.json')) else {}
    g = json.load(open(os.path.join(KIT, 'walk_grid.json'))); H = np.array([np.nan if v is None else v for v in g['h']]).reshape(g['ny'], g['nx']); c = g['cell']
    def zone(x0, x1, y0, y1):
        a = H[int(y0 / c):int(y1 / c), int(x0 / c):int(x1 / c)]; a = a[(a < 2.0) & ~np.isnan(a)]; return round(float(np.median(a)), 2) if a.size else None
    walk = (H < 1.6) & ~np.isnan(H)
    from collections import deque
    sy, sx = int(12.0 / c), int(12.0 / c); seen = np.zeros_like(walk); q = deque([(sy, sx)]); seen[sy, sx] = True
    while q:
        j_, i_ = q.popleft()
        for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            a_, b_ = j_ + dj, i_ + di
            if 0 <= a_ < H.shape[0] and 0 <= b_ < H.shape[1] and walk[a_, b_] and not seen[a_, b_] and H[a_, b_] - H[j_, i_] < 0.55: seen[a_, b_] = True; q.append((a_, b_))
    pieces = {os.path.basename(p)[:-4]: piece_stats(p) for p in sorted(glob.glob(os.path.join(KIT, 'P01-*.glb')))}
    for pid, v in pieces.items():
        s = kit['pieces'].get(pid, {}).get('scale_xyz')
        if s and pid not in ('P01-FLOOR', 'P01-ROOF', 'P01-C', 'P01-DRESSING'): v['height_to_width_scale'] = round(s[2] / float(np.sqrt(s[0] * s[1])), 2)
    rs = leaks.get('roof_seal', {}); fl = [k for k, v in (leaks.get('contacts') or {}).items() if v.get('note') == 'floating']
    sc = {'when': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d %H:%M UTC'),
          'structure': {'wall_faces_without_roof': rs.get('no_roof_over_the_wall'), 'median_wall_top_gap_m': (rs.get('gap_m_p10_p50_p90') or [None] * 3)[1],
                        'plate_camera_void_share': kit.get('plate_camera_void_share'), 'level_leak_rays': sum(x['rays'] for x in leaks.get('wall_gaps', [])),
                        'upward_leak_rays': sum(x['rays'] for x in leaks.get('roof_gaps', [])), 'seams_m': kit.get('seam_disagreement_m')},
          'plan_heights_m': {'bench_NE (plan 0.5)': zone(15, 19.5, 19.5, 21.5), 'R01_lip (plan 0.3)': zone(18.5, 20, 10.5, 12), 'heap_top (plan 1.2)': zone(11, 13, 11, 13)},
          'route': {'walkable_m2': round(float(walk.sum() * c * c), 1), 'reachable_from_heap_m2': round(float(seen.sum() * c * c), 1),
                    'exit_passage_reachable': bool(seen[int(10.8 / c):int(11.6 / c), int(22 / c):int(22.8 / c)].any())},
          'pieces': pieces, 'floating_props': fl,
          'engine': {'collision': bool(glob.glob(os.path.join(KIT, 'collision', '*.glb'))), 'lods': bool(glob.glob(os.path.join(KIT, 'lod', '*.glb'))),
                     'uv2_on_every_piece': all(v['uv2'] for k, v in pieces.items() if k != 'P01-DRESSING'), 'navmesh': os.path.exists(os.path.join(KIT, 'navmesh.glb')),
                     'missing_uv_refs': {k: v['missing_uv_refs'] for k, v in pieces.items() if v['missing_uv_refs']}},
          'art_match': art_match(os.path.join(KIT, 'renders', 'plate_camera.png'))}
    out = out or os.path.join(ROAD, 'scorecard.json'); json.dump(sc, open(out, 'w'), indent=1); return sc

def record(n, verdict_path):
    r = load() or init(); v = json.load(open(verdict_path)); s = r['steps'][n - 1]
    first_open = next((x['id'] for x in r['steps'] if x['status'] != 'passed'), None)
    assert n == first_open, f'one percent at a time: the next step is {first_open}, not {n}'
    ok = str(v.get('verdict', '')).upper() == 'PASS'
    s['attempts'].append({'when': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d %H:%M UTC'), 'verdict': 'PASS' if ok else 'FAIL',
                          'file': os.path.relpath(verdict_path, ROAD), 'summary': v.get('summary') or v.get('notes', '')})
    s['status'] = 'passed' if ok else 'failed'; r['percent'] = sum(1 for x in r['steps'] if x['status'] == 'passed'); save(r); readme(r)
    print(f"step {n}: {'PASS' if ok else 'FAIL'} -> road at {r['percent']}%")

def readme(r=None):
    r = r or load(); pct = r['percent']; nxt = next((s for s in r['steps'] if s['status'] != 'passed'), None)
    bar = '█' * (pct // 2) + '░' * (50 - pct // 2)
    L = ['# Plate 01 · the road to triple-A', '', f'**{pct}%** `{bar}`', '',
         '0% is the level as it stood at the audit, not AAA. 100% is full AAA quality. Each step is 1%: one real fix with an acceptance test.',
         '',
         'A step counts only when a **blind critic** passes it. The critic is a fresh reviewer for every step: it sees the goal, the acceptance test and the evidence, but never how the work was done or what the builder thinks of it. If it fails the step, the road stays at that percent until the fix is real. See `CRITIC.md`.', '',
         f"**Next:** step {nxt['id']}, {nxt['title']}." if nxt else '**Done: AAA.**', '',
         'Needs: *here* = I can do it in this session; *new model* = a regenerated piece (Higgsfield or your Tripo); *your call* = a decision.', '']
    bp = os.path.join(ROAD, 'scorecard_baseline.json')
    if os.path.exists(bp):   # where the road started: the numbers each step is measured against
        b0 = json.load(open(bp)); st0 = b0['structure']; ph0 = b0['plan_heights_m']; am0 = b0['art_match']
        walls0 = [v['texel_density_px_per_m'] for k, v in b0['pieces'].items() if v.get('height_to_width_scale')]
        L += ['## Where the road starts (0%)', '', '| Measure | At 0% | AAA target |', '|---|---|---|',
              f"| Wall faces with no roof over them | {st0['wall_faces_without_roof']:.0%} | 0% |",
              f"| Leak rays (level / upward, other than the sky hole) | {st0['level_leak_rays']} / {st0['upward_leak_rays']} | 0 / 0 |",
              f"| Worst seam disagreement | {max(st0['seams_m'].values())} m | at most 0.5 m |",
              f"| Bench, R01 lip, heap top (plan 0.5, 0.3, 1.2 m) | {', '.join(str(v) for v in ph0.values())} m | plan heights |",
              f"| Wall texel density | {min(walls0)}-{max(walls0)} px/m | at least 256 px/m |",
              f"| Wall height-to-width scale | up to {max(v['height_to_width_scale'] for v in b0['pieces'].values() if v.get('height_to_width_scale'))} | at most 1.2 |",
              f"| Plate camera against the art (region-weighted delta-E) | {am0['weighted_dE']} | at most 6 |",
              f"| Collision, LODs, lightmap UVs, navmesh | {'none' if not any(b0['engine'][k] for k in ('collision', 'lods', 'uv2_on_every_piece', 'navmesh')) else 'partial'} | all |", '']
    if r.get('carried'):   # notes a critic left for later steps
        L += ['## Carried forward from critics', ''] + [f"- **For step {c['for_step']}** (from step {c['from_step']}): {c['note']}" if c['for_step'] else f"- (from step {c['from_step']}) {c['note']}" for c in r['carried']] + ['']
    for ph in dict.fromkeys(s['phase'] for s in r['steps']):
        L += [f'## {ph}', '', '| % | Step | Acceptance | Needs | Status |', '|---|---|---|---|---|']
        for s in [x for x in r['steps'] if x['phase'] == ph]:
            st = {'passed': 'passed', 'failed': f"failed ({len(s['attempts'])} tries)", 'pending': ''}[s['status']]
            esc = lambda t: t.replace('|', '\\|')
            L.append(f"| {s['id']} | **{esc(s['title'])}**: {esc(s['work'])} | {esc(s['accept'])} | {s['needs']} | {st} |")
        L.append('')
    open(os.path.join(ROAD, 'README.md'), 'w').write('\n'.join(L))

if __name__ == '__main__':
    os.makedirs(ROAD, exist_ok=True); cmd = sys.argv[1] if len(sys.argv) > 1 else 'readme'
    if cmd == 'init': r = init(); readme(r); print('road:', len(r['steps']), 'steps, at', r['percent'], '%')
    elif cmd == 'scorecard': print(json.dumps(scorecard(sys.argv[2] if len(sys.argv) > 2 else None), indent=1)[:3000])
    elif cmd == 'record': record(int(sys.argv[2]), sys.argv[3])
    else: readme()
