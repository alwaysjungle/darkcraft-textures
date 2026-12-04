#!/usr/bin/env python3
"""Plate 01 kit: the contact sheet and the README, written from the build's own records (kit.json, leaks.json) and renders.

    python3 plate01_kit_report.py  ->  Map_Pieces/kit/{Plate01_Tripo_Kit_Sheet.jpg, README.md}
"""
import json, os
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
B = os.path.join(AREA, 'breakdown', 'plate01'); KIT = os.path.join(B, 'Map_Pieces', 'kit'); RND = os.path.join(KIT, 'renders')
kit = json.load(open(os.path.join(KIT, 'kit.json'))); P = kit['pieces']
leaks = json.load(open(os.path.join(KIT, 'leaks.json'))) if os.path.exists(os.path.join(KIT, 'leaks.json')) else None
COLREP = json.load(open(os.path.join(KIT, 'collision', 'report.json'))) if os.path.exists(os.path.join(KIT, 'collision', 'report.json')) else {}
VOID_AS_FITTED = 0.0697   # measured: plate01_tripo_kit.py --only-plate --quick --keep-roof --keep-walls (the roof as fitted, tonight's light)

# ---------------------------------------------------------------- the sheet: the art beside the plate camera, then the other views
def font(sz):
    for f in ('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf', '/usr/share/fonts/dejavu/DejaVuSans.ttf'):
        if os.path.exists(f): return ImageFont.truetype(f, sz)
    return ImageFont.load_default()
tiles = [('The art (Plate 01)', os.path.join(B, 'Foundation', 'Reference', 'Plate01_Shard_Fall.png')), ('The kit from the plate camera', os.path.join(RND, 'plate_camera.png')),
         ('Walking height, heap to the R01 exit', os.path.join(RND, 'walk_N01_to_R01.png')), ('Walking height, R01 back to the heap', os.path.join(RND, 'walk_R01_to_N01.png')),
         ('Aerial, roof off', os.path.join(RND, 'aerial_no_roof.png')), ('Exploded, roof lifted 8 m', os.path.join(RND, 'exploded_roof_lifted.png')),
         ('The pieces over the 2D map (seams red, wall line yellow)', os.path.join(RND, 'fit_over_map.png')), ('Roof seal: where the roof meets the walls', os.path.join(RND, 'roof_seal_map.png'))]
tiles = [(t, p) for t, p in tiles if os.path.exists(p)]
import subprocess
def rendered_at(p):   # the commit that last changed a render and its date (git); ('this build', 'not yet committed') for a changed file; None outside a checkout
    try:
        g_ = lambda *a: subprocess.run(['git', *a, '--', os.path.basename(p)], cwd=os.path.dirname(p), capture_output=True, text=True, timeout=20).stdout
        if g_('status', '--porcelain').strip(): return ('this build', 'not yet committed')
        r_ = g_('log', '-1', '--format=%h %ad', '--date=short').split()
    except Exception: r_ = []
    return tuple(r_) if len(r_) == 2 else None
AT = {f_: rendered_at(os.path.join(RND, f_)) for f_ in sorted(os.listdir(RND)) if f_.endswith(('.png', '.jpg'))}; NOW = AT.get('plate_camera.png')
tiles = [(t + (f' · rendered at {AT[os.path.basename(p)][0]}' if AT.get(os.path.basename(p)) and NOW and AT[os.path.basename(p)] != NOW else ''), p) for t, p in tiles]
TW, TH, PAD, HEAD = 800, 450, 14, 34
sheet = Image.new('RGB', (2 * TW + 3 * PAD, (len(tiles) + 1) // 2 * (TH + HEAD + PAD) + PAD + 60), (20, 17, 15)); d = ImageDraw.Draw(sheet)
d.text((PAD, 16), 'Plate 01 · The Shard Fall · your 10 Tripo pieces adjusted onto the map, one floor, the plate dressing and light', font=font(26), fill=(241, 228, 214))
for i, (t, p) in enumerate(tiles):
    im = Image.open(p).convert('RGB'); im.thumbnail((TW, TH)); x = PAD + (i % 2) * (TW + PAD); y = 60 + PAD + (i // 2) * (TH + HEAD + PAD)
    d.text((x, y + 4), t, font=font(20), fill=(227, 176, 75)); sheet.paste(im, (x + (TW - im.size[0]) // 2, y + HEAD + (TH - im.size[1]) // 2))
sheet.save(os.path.join(KIT, 'Plate01_Tripo_Kit_Sheet.jpg'), quality=88)

# ---------------------------------------------------------------- the viewer's mini-map: the 2D map at 20 px per metre, its frame in minimap.json
import sys; sys.path.insert(0, HERE); import plate01_map_pieces as MP
os.makedirs(os.path.join(KIT, 'viewer'), exist_ok=True); mm_ = MP.draw_map(labels=False).convert('RGB'); k_ = 20 / MP.PPM
mm_.resize((round(mm_.size[0] * k_), round(mm_.size[1] * k_)), Image.LANCZOS).save(os.path.join(KIT, 'viewer', 'minimap.jpg'), quality=85)
json.dump({'x0': MP.X0, 'x1': MP.X1, 'y0': MP.Y0, 'y1': MP.Y1, 'px_per_m': 20}, open(os.path.join(KIT, 'viewer', 'minimap.json'), 'w'))

# ---------------------------------------------------------------- the README
order = ['P01-NW', 'P01-N', 'P01-NE', 'P01-W', 'P01-C', 'P01-E', 'P01-SW', 'P01-S', 'P01-SE', 'P01-ROOF']
ROAD_STEP = {'P01-N': 6, 'P01-S': 7, 'P01-W': 8, 'P01-NE': 9, 'P01-NW': 10, 'P01-E': 11, 'P01-SW': 12}   # the road plan v3 step that takes each wall to true proportions
rows = []
for pid in order:
    v = P.get(pid)
    if not v: continue
    sx, sy, sz = v['scale_xyz']; off = v.get('offset_from_piece_centre_m', [0, 0]); src = os.path.basename(v.get('source_glb', ''))
    raised = v.get('raised_to_the_roof'); tp_ = v.get('true_proportions')
    extra = (f"no: true proportions (road step {ROAD_STEP.get(pid, '6-12')}), the roof bent onto it" if tp_ else f"{raised:.2f}×" if raised else ('seated, see above' if pid == 'P01-ROOF' else '–'))
    hs_ = '–' if pid == 'P01-ROOF' else f"{sz / (sx * sy) ** 0.5:.2f}"   # the roof is a shell: its height scale is not a wall's
    rows.append(f"| {pid} | `…{src[-17:]}` | {round(v.get('rotation_deg', 0)) % 360}° | {sx:.2f} × {sy:.2f} × {sz:.2f} | {v.get('stretch_xy', 1):.2f} | {hs_} | {off[0]:+.1f}, {off[1]:+.1f} | {extra} | {v['tris']:,} | {v['mb']} |")
TRUE = [w_ for w_ in kit.get('true_walls', []) if P.get(w_, {}).get('true_proportions')]
TRUE_AND = TRUE[0] if len(TRUE) == 1 else ', '.join(TRUE[:-1]) + ' and ' + TRUE[-1] if TRUE else ''   # 'P01-N and P01-S'
seat = P.get('P01-ROOF', {}).get('seated_on_walls')
seam = ', '.join(f"{k} {v}" for k, v in kit.get('seam_disagreement_m', {}).items() if v > 0)
fl = P.get('P01-FLOOR'); dr = P.get('P01-DRESSING')
lines = [
'# Plate 01 · your 10 Tripo pieces, adjusted and assembled', '',
"The ten GLBs in `../tripo_in/` are the structural map pieces as generated. This folder holds them adjusted onto the 2D map and assembled, "
"with the one floor you chose, the plate's dressing and the plate's light. " + ("**Each piece is turned, scaled and moved, and no geometry is cut or added. Since road step 6 the roof is also bent: its rim comes down onto each wall "
 f"taken back to true proportions ({', '.join(TRUE)} so far; below).**" if TRUE else "**Each piece is only turned, scaled and moved: no geometry is cut or added.**"), '',
'![sheet](Plate01_Tripo_Kit_Sheet.jpg)', '',
'## What each adjustment is', '',
"- **Rotation.** A quarter turn, chosen so the piece's tall geometry matches the map's walls for that piece. The roof is also levelled (below).",
"- **Scale.** One horizontal scale per piece, with x against y allowed to differ by at most 1.2× so the model keeps its look. Wall height first goes to 6 m. "
"Once the roof is seated, each wall piece grows in height by at most a quarter, so its wall tops meet the roof; tops tucked under the roof are hidden." +
(f" Road steps 6–12 take the walls back, one at a time, to a height scale at most 1.2 times the mean of their two plan scales (the height stretch in the table), and bend the roof's rim down onto their tops instead: so far {', '.join(TRUE)}." if TRUE else ''),
"- **Position.** Searched so the walls meet the plan's wall line and the floor covers the piece. Pieces may overlap their neighbours a little, as kit pieces do, "
"and alternate pieces are lifted 12 mm so overlapping floors never share a plane.",
"- **The heap (P01-C)** keeps its plan size. The one floor closes the gaps it used to stretch over.",
]
if fl: lines.append(f"- **The one floor** is your P01-SE-style slab, {fl['size_m'][0]:g} × {fl['size_m'][1]:g} × {fl['size_m'][2]:g} m. Its top sits 3 cm over the pieces' own floors, and its east edge is on the R01 arch line (x 20), so the passage keeps its own floor.")
if seat:
    b_, a_ = seat['before'], seat.get('after_walls_raised', seat['after']); t_ = seat.get('after_true_walls') if TRUE else None
    lines += ['', '## The roof, seated on the walls', '',
        f"As fitted, the roof's lowest point sat at 6 m, but that point was outside the walls. The shell was tilted, and at the walls' inner faces its underside started "
        f"a median {b_['gap_m_p25_p50_p75'][1]} m above the wall tops, so a band of void showed all round. The seat:",
        *([f"- turns it a further {seat['quarter_turn_deg']}° about the sky hole: of the four quarter turns, that one covers the walls best;"] if seat.get('quarter_turn_deg') else []),
        f"- levels its underside at the walls ({seat['levelled_deg']}°);",
        f"- grows it {seat['grown_xy']}× around the sky hole;",
        f"- lowers it {seat['lowered_m']} m, as far as the plate camera (0.45 m under the ceiling) and a 5.9 m room allow;",
        f"- then raises the wall pieces ({', '.join(f'{k} {v}×' for k, v in seat.get('walls_raised_by', {}).items())})" + (';' if TRUE else '.'),
        *([f"- since road step 6, takes {TRUE_AND} back to true proportions and bends the roof's rim down over {'its top' if len(TRUE) == 1 else 'their tops'}: an S-bend that keeps the "
           "underside's length where it shows, carried on along a neighbour's top where the wall's face line runs onto it, and drooped where the "
           "roof's edge stops short of the wall line (since road step 7) or runs past it too little to reach the wall's top (since road step 8); "
           "behind P01-W's face the rim the bend pulled in is let back out toward where it ended before the bend, but held inside "
           "the wall's back face, so it stays in the wall's body (since road step 8; "
           "`plate01_roof_bend.py`; `true_proportions` and `rim_bent_onto` in `kit.json`). "
           "Over P01-NE, whose east arm stands east of the roof's edge, the rim is first drawn out over the wall and down onto its top, "
           "with the rest of the roof following as rigidly as it can (an as-rigid-as-possible solve on the roof's own surface; the sky hole "
           "and the roof's south-west part held), and the S-bends come after (since road step 9; `plate01_roof_draw.py`)."] if TRUE else []), '',
        *(["All four quarter turns of the roof about its hole were tried (`turns_tried` in `kit.json`). " +
           ("The fitted one stays: the others cover the walls no better by 3 points, or hide the sky hole from the plate camera." if not seat.get('quarter_turn_deg') else
            "The chosen one covers the walls clearly better and keeps the sky hole in the plate camera's view."), ''] if seat.get('turns_tried') else []),
        *(['| At the walls’ inner faces | As fitted | Seated, walls raised | Now |', '|---|---|---|---|'] if t_ else ['| At the walls’ inner faces | As fitted | Seated |', '|---|---|---|']),
        f"| Gap from wall top to roof (m), 25th · 50th · 75th percentile | {' · '.join(map(str, b_['gap_m_p25_p50_p75']))} | {' · '.join(map(str, a_['gap_m_p25_p50_p75']))} |" + (f" {' · '.join(map(str, t_['gap_m_p25_p50_p75']))} |" if t_ else ''),
        f"| Wall faces with no roof over them | {b_['no_roof_over_wall_faces']:.0%} | {a_['no_roof_over_wall_faces']:.0%} |" + (f" {t_['no_roof_over_wall_faces']:.1%} |" if t_ else ''),
        f"| Ceiling over the floor (m), 1st · 50th percentile | {' · '.join(map(str, b_['ceiling_over_floor_m_p1_p50']))} | {' · '.join(map(str, a_['ceiling_over_floor_m_p1_p50']))} |" + (f" {' · '.join(map(str, t_['ceiling_over_floor_m_p1_p50']))} |" if t_ else '')]
    if kit.get('plate_camera_void_share') is not None: lines.append(f"| Plate-camera frame that sees out of the room | {VOID_AS_FITTED:.1%} | " + (f"– | {kit['plate_camera_void_share']:.1%} |" if t_ else f"{kit['plate_camera_void_share']:.1%} |"))
    if t_: lines += ['', f"*Now* is this kit, with {TRUE_AND} at true proportions and the rim bent onto {'it' if len(TRUE) == 1 else 'them'} (`seated_on_walls.after_true_walls` in `kit.json`; the plate-camera share is this build's render). "
                     "*Seated, walls raised* is the seat before road step 6, every wall raised to the roof."]
    lines += ['', "What's left is where the roof model doesn't reach the walls at all, and where a wall top dips low (see `REVIEW_NOTES.md`). Adjusting can't close those.",
              '', '![before and after](renders/before_after_roof_seat.jpg)']
lines += ['', '## The pieces', '', '| Piece | Source GLB | Turn | Scale x × y × z | Stretch x:y | Height stretch | Offset (m) | Raised to the roof | Tris | MB |', '|---|---|---|---|---|---|---|---|---|---|'] + rows + ['',
    "*Stretch x:y* is how much the two plan scales differ (at most 1.2). *Height stretch* is the height scale over the mean of the two plan scales, √(x·y): 1 keeps the model's own proportions; the road takes each wall to at most 1.2.", '',
    f"**Floor:** pieces alone leave {kit.get('floor_gaps_m2')} m² of the room's floor open, and the one floor covers it. Floor covered twice by pieces: {kit.get('floor_overlap_m2')} m² (overlaps).", '',
    f"**Where neighbouring walls still disagree** (metres along each seam): {seam}. P01-S has its own side wall on its east edge where the map has open floor (S|SE). Trimming it would be an edit, not an adjustment."]
if leaks:
    wg = sum(c['rays'] for c in leaks['wall_gaps']); rg = sum(c['rays'] for c in leaks['roof_gaps'])
    lines += ['', '## Leak test', '',
        f"`leaks.json` and `renders/leaks_over_map.png` come from `plate01_kit_leaks.py`. From {leaks['origins']} walkable points it casts {leaks['level_rays']:,} level rays "
        f"(1, 2.5 and 4.5 m up) and {leaks['upward_rays']:,} upward rays. Of these, **{wg} level rays and {rg} upward rays leave the room** other than through the sky hole.",
        "Red circles on the map are wall gaps and blue squares are roof gaps. `renders/roof_seal_map.png` shows where the roof meets each wall."]
    if leaks.get('contacts'):
        cs = leaks['contacts']; fl_ = [k for k, v in cs.items() if v['note'] == 'floating']
        lines += ['', '**Contacts.** For each dressing group, the gap between its lowest point and the kit beneath it: ' +
                  ', '.join(f"{k} {v['gap_to_surface_m']:+.2f} m" for k, v in cs.items() if v.get('gap_to_surface_m') is not None and not k.startswith('R1')) +
                  ('. The roots hang from the sky hole by design.' if any(k.startswith('R1') for k in cs) else '.') +
                  (f" **Floating:** {', '.join(fl_)}." if fl_ else ' Nothing floats.')]
if dr:
    lines += ['', '## Dressing and light', '',
        f"`P01-DRESSING.glb` ({dr['mb']} MB) holds the plate's props at their plan marks, each dropped onto the kit:",
        '- candles C1–C3;', '- amber fungus F1 and F2;', '- the brass wire frame W1;', '- the hanging roots under the sky hole;', '- two husks on the heap (a Tripo model of their own).', '',
        "The light follows the painting: daylight down the sky hole, a visible shaft onto the heap, candle pools, fungus glow and a low warm bounce. "
        "It was chosen by scoring 15 lighting variants against the art, region by region (`renders/variants/`). `kit.json` lists the candle and fungus lights."]
lines += ['', '## Using the kit', '',
    f"- **The files.** Each `P01-*.glb` ships its source's full density as LOD0 ({min(v['tris'] for k, v in P.items() if v.get('tris')):,} to {max(v['tris'] for k, v in P.items() if v.get('tris')):,} triangles a piece) and is already placed."
    " Colour maps are 4096 px (the floor's 8192 px, its full source), normal and roughness maps 2048 px. Import them all into Blender or an engine and the plate assembles itself.",
    "- **Collision.** `collision/P01-*_COL.glb` holds one collision mesh per piece, at most 2,500 triangles each: positions only, with shared vertices, in plan coordinates with no node transform: place each file as it is, not under its render piece's node (which carries a translation). Each is closed and wound consistently. The dressing's covers all 67 of its objects: the two husks simplified, a box per clay post, an upright box per candle stub taking in its flame, one slab for the brass wire frame from the floor to its top strand, a convex hull per fungus cap, and a closed skin 4 cm around the hanging roots. `collision/report.json` holds the fit to the render meshes (by kind for the dressing) and the walking check."
    + (' They were simplified at road step 2 from the pieces as exported then (about 30,000 triangles each) and measured again against these full-density pieces (`measured_again` in the report).' if COLREP.get('measured_again') else ''),
    "- **Coordinates.** Units are metres. x is east and y is north in the plan, the floor is at 0 (the plan datum is −60), and glTF is Y-up.",
    "- **The record.** `kit.json` records every transform, the fit scores, the roof seat and the seam and coverage checks. `walk_grid.json` holds the ground height every 0.25 m for walking.",
    "- **The views.** `renders/` holds the plate camera, two walking-height views, the aerial and exploded views, the fit on the map and the seal and leak maps." +
    (" Not every view is re-rendered on every build: " + '; '.join(f"`{f_}` at {h_[0]} ({h_[1]})" for f_, h_ in sorted(AT.items()) if h_) + '.' if any(AT.values()) else ''),
    "- **The walk-through.** `viewer/index.html` is a browser viewer. It has the plate camera, the painting as an overlay on it, presets, a mini-map and a walk mode. "
    "Serve `Map_Pieces/` (for example `python3 -m http.server`) and open `/kit/viewer/`.",
    '', '## Rebuild', '', '```bash',
    'python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py                  # full quality: renders, GLBs, kit.json (about 25 min on CPU)',
    'python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --quick          # half-size renders, for checking',
    'python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --export-only    # GLBs and kit.json only, renders kept',
    'python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --keep-roof      # the roof as fitted, not seated (--keep-walls: no wall raise)',
    'python3 DarkCraft/area2/tools/breakdown/plate01_kit_leaks.py                  # leak test and roof seal map on the exported GLBs',
    'python3 DarkCraft/area2/tools/breakdown/plate01_collision.py                  # collision meshes and their report (Blender as a Python module)',
    'python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py OUT_DIR    # the same checks, independently, without Blender',
    'python3 DarkCraft/area2/tools/breakdown/plate01_collision_extra.py OUT.json  # beyond the acceptance: collision far from the render; one-sided rays at the dressing',
    'python3 DarkCraft/area2/tools/breakdown/plate01_kit_report.py                 # this README and the sheet',
    '```', '']
open(os.path.join(KIT, 'README.md'), 'w').write('\n'.join(lines))
print('[report] sheet', len(tiles), 'tiles; README', len(lines), 'lines')
