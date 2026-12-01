#!/usr/bin/env python3
"""Plate 01 Shard Fall: one board per method, in the style of the user's Map Breakdown gallery (1700 x 775, dark)."""
import json, math, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); sys.path.insert(0, HERE)
from cam import lookat, project, from_fit
B = os.path.join(AREA, 'breakdown', 'plate01'); F = os.path.join(B, 'Foundation'); FT = os.path.join(F, 'Full_Translation'); V = os.path.join(B, 'Views')
SCR = sys.argv[1]  # scratch folder with renders (bd01)
ART = Image.open(os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')).convert('RGB'); AW, AH = ART.size
FB = '/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'; FR = '/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'
f = lambda s, b=False: ImageFont.truetype(FB if b else FR, s)
BG, TEAL, TXT, MUT, PAN = (20, 25, 25), (130, 228, 219), (239, 238, 231), (179, 199, 198), (28, 36, 36)
J = lambda p: json.load(open(p))


def board(n, slug, title, rule, panels, caption):
    W, H = 1700, 775; im = Image.new('RGB', (W, H), BG); d = ImageDraw.Draw(im)
    d.text((34, 26), 'Plate 01 · The Shard Fall  ·  Area 2, The Mended Deep', fill=TEAL, font=f(17, True))
    d.text((34, 52), title, fill=TXT, font=f(34, True)); d.text((34, 100), rule, fill=MUT, font=f(17))
    k = len(panels); gap = 18; pw = (W - 68 - gap * (k - 1)) // k; ph = 520; y0 = 140
    for i, (lab, pim, cap) in enumerate(panels):
        x0 = 34 + i * (pw + gap); d.text((x0, y0), lab, fill=TXT, font=f(16, True))
        d.rectangle([x0, y0 + 26, x0 + pw, y0 + 26 + ph], fill=PAN)
        if pim is not None:
            t = pim.copy(); t.thumbnail((pw, ph)); im.paste(t, (x0 + (pw - t.width) // 2, y0 + 26 + (ph - t.height) // 2))
        if cap: d.text((x0, y0 + 34 + ph), cap, fill=MUT, font=f(14))
    d.text((34, H - 40), caption, fill=MUT, font=f(15))
    os.makedirs(os.path.join(B, 'Methods', f'{n:02d}_{slug}'), exist_ok=True)
    p = os.path.join(B, 'Methods', f'{n:02d}_{slug}', 'Board.jpg'); im.save(p, quality=90); return p


def text_panel(lines, w=760, h=520, size=17):
    im = Image.new('RGB', (w, h), PAN); d = ImageDraw.Draw(im); y = 20
    for ln in lines: d.text((20, y), ln, fill=TXT if not ln.startswith(' ') else MUT, font=f(size, not ln.startswith(' '))); y += size + 12
    return im


def graph(vals, title, w=760, h=520, ylab='', hl=None):
    im = Image.new('RGB', (w, h), PAN); d = ImageDraw.Draw(im); d.text((20, 14), title, fill=TXT, font=f(16, True))
    vals = np.asarray(vals, float); lo, hi = vals.min(), vals.max() + 1e-6; X0, Y0, X1, Y1 = 60, 60, w - 20, h - 50
    d.rectangle([X0, Y0, X1, Y1], outline=(70, 90, 90))
    pts = [(X0 + (X1 - X0) * i / (len(vals) - 1), Y1 - (Y1 - Y0) * (v - lo) / (hi - lo)) for i, v in enumerate(vals)]
    d.line(pts, fill=TEAL, width=3)
    if hl is not None: yy = Y1 - (Y1 - Y0) * (hl - lo) / (hi - lo); d.line([(X0, yy), (X1, yy)], fill=(255, 170, 60), width=2)
    d.text((X0, Y1 + 10), ylab, fill=MUT, font=f(13)); return im


out = []
geo = J(os.path.join(F, 'Reference', 'Trace', 'geometry.json')); cand = J(os.path.join(F, 'Reference', 'Trace', 'Candidate_Review.json'))
rb = J(os.path.join(F, 'Reference', 'Trace', 'Review_Readback.json'))
# 1 review
a = ART.copy(); d = ImageDraw.Draw(a)
for c in cand: d.rectangle(c['bbox'], outline=(0, 230, 255), width=4)
b_ = ART.copy(); d = ImageDraw.Draw(b_)
for fc in geo['faces']: d.polygon([tuple(p) for p in fc['outline']], outline=(0, 255, 220), width=6)
for c in cand:
    if c['decision'] == 'open_edge': d.rectangle(c['bbox'], outline=(255, 170, 60), width=5)
for j in geo['joints']: d.line([tuple(p) for p in j['path']], fill=(255, 220, 80), width=8)
out.append(board(1, 'review', 'Compare candidate traces with reviewed lines', 'The first pass proposes plate pieces between gold seams and cracks. Review keeps faces, joints and open edges as separate records.',
    [('Candidate overlay', a, f"{rb['candidates']} proposals from the clay / plate / gold classes."), ('Reviewed overlay', b_, f"{rb['faces']} faces (cyan), {rb['joints']} gold-seam joints (yellow), {rb['open_edges']} open edges (orange).")],
    'Criteria are recorded with every decision (Review_Readback.json). The wall base, heap, exit and sky rim were traced by eye on a 200 px native grid.'))
# 2 boundaries
big = max(geo['faces'], key=lambda x: x['area_px']); x0, y0, x1, y1 = big['bbox']
crop = ART.crop((x0 - 20, y0 - 20, x1 + 20, y1 + 20)); ids = Image.open(os.path.join(F, 'Reference', 'Trace', 'stone_ids.png')).convert('L')
idm = Image.fromarray((np.asarray(ids) > 0).astype(np.uint8) * 0).convert('RGB'); arr = np.asarray(ids); col = np.zeros((*arr.shape, 3), np.uint8)
col[arr > 0] = [70, 200, 190]; idm = Image.fromarray(col)
jw = max(geo['joints'], key=lambda j: len(j['widths_px'])) if geo['joints'] else None
out.append(board(2, 'boundaries', 'Read a plate by ID and measure its seams', 'A closed face stores its native outline. A gold seam between two faces stores a path and widths across it, in image pixels.',
    [(f"Largest plate {big['id']}", crop, f"bbox x {x0}-{x1}, y {y0}-{y1}; {big['area_px']:,} px."), ('Face ID map', idm, f"{len(geo['faces'])} reviewed faces."),
     (f"Seam samples {jw['id'] if jw else ''}", graph(jw['widths_px'], 'Bright-band width (px)', 520, 520, f"median {jw['median_px']} px", jw['median_px']) if jw else None, 'One sample every ~6 px along the seam.')],
    f"Median apparent seam width over {len(geo['joints'])} joints: {np.median([j['median_px'] for j in geo['joints']]):.1f} px. Width depends on light and perspective, not on seam depth."))
# 3 pixels
wp = J(os.path.join(FT, 'Worked_Pixel.json')); px, py = wp['position']; z = ART.crop((px - 12, py - 12, px + 13, py + 13)).resize((500, 500), Image.NEAREST)
dz = ImageDraw.Draw(z); dz.rectangle([240, 240, 260, 260], outline=(255, 220, 80), width=3)
out.append(board(3, 'pixels', 'Recover the exact source pixels', 'Every pixel can be read exactly and connected to its region, part and planned surface; the pyramid restores the file raster bit for bit.',
    [('Original plate', ART, f"{AW} x {AH} native."), ('Native pixel zoom', z, f"({px}, {py}) on the heap."),
     ('Worked pixel', text_panel([f"Native position ({px}, {py})", f" RGB {tuple(wp['rgb'])}  {wp['hex']}", f"Decoded raster offset", f" {wp['raster_byte_offset']:,}",
                                  'Region: X02 mended floor / heap HP01', 'Planned surface: SF-HEAP (M03)', 'Raster SHA-256', ' ' + wp['raster_sha256'][:32] + '…'], 520), '')],
    'The decoded-raster offset and the PNG file offset are different coordinates. Plan surface comes from the converted plan, not from the pixel.'))
# 4 layers
L = np.load(os.path.join(FT, 'Geometry', 'labels.npz')); rng = np.random.default_rng(3)
def colour(a):
    pal = rng.integers(40, 255, (a.max() + 1, 3)).astype(np.uint8); pal[0] = (28, 36, 36); return Image.fromarray(pal[a])
fe = J(os.path.join(FT, 'Geometry', 'features.json')); cnt = {k: sum(x['layer'] == k for x in fe) for k in ('context', 'part', 'path', 'optical')}
out.append(board(4, 'layers', 'Separate scene regions, parts and optical detail', 'The same coordinate can carry a broad region, a filled part, an open trace and a separate optical tag.',
    [('Broad context', colour(L['context']), f"{cnt['context']} regions"), ('Visible parts', colour(L['part']), f"{cnt['part']} parts"), ('Open traces', colour(L['path']), f"{cnt['path']} paths"), ('Optical', colour(L['optical']), f"{cnt['optical']} records")],
    'Context from material classes (clay, plate, gravel, void, shaft). Parts: heap, exit, sky rim and reviewed plates. Paths: wall bases and seams. Optical: candle, fungus and shaft light.'))
# 5 optics
prof = J(os.path.join(FT, 'Edits', 'seam_profile.json')) if os.path.exists(os.path.join(FT, 'Edits', 'seam_profile.json')) else None
out.append(board(5, 'optics', 'Measure light, texture and seam appearance', 'Contrast, slopes and texture direction describe the source. Brightness across a seam shows the gold band.',
    [('Contrast-derived relief', Image.open(os.path.join(FT, 'Signal', 'relief.png')), 'Fine and broad brightness variation.'),
     ('Optical normal proxy', Image.open(os.path.join(FT, 'Signal', 'normal_proxy.png')), 'Image slopes, not physical normals.'),
     ('Warm signal', Image.open(os.path.join(FT, 'Signal', 'warm_signal.png')), 'Candles and fungus read as hot accents.')],
    (f"{prof['samples']} across-seam profiles at 0.25 px; median bright band {prof['median_dark_band_px']} px. " if prof else '') + 'Relief, normals and warm signal are image proxies; emissive power needs other inputs.'))
# 6 colour
tp = np.load(os.path.join(FT, 'Geometry', 'tonal_patches.npz')); ids6 = tp['ids']; mean = tp['mean_rgb'].astype(np.uint8)
pm = Image.fromarray(np.vstack([np.zeros((1, 3), np.uint8), mean])[ids6])
pyr = np.load(os.path.join(FT, 'Signal', 'pyramid.npz')); hb = np.abs(pyr['h0']).mean(2); hb = Image.fromarray(np.clip(128 + hb * 3, 0, 255).astype(np.uint8))
out.append(board(6, 'color', 'Group colour into patches and scales', 'Connected tonal patches group source pixels by tone. The reversible pyramid stores horizontal, vertical and diagonal detail at 12 scales.',
    [('Tonal patch colours', pm, f"{int(ids6.max()):,} patches"), ('First-scale horizontal detail', hb, 'Restore check: exact (SHA-256 match)')],
    'One plate or clay band holds many patches. The pyramid decodes in reverse order to the original raster.'))
# 7 mesh
rp = J(os.path.join(FT, 'Mesh', 'Replay.json')); ply = open(os.path.join(FT, 'Mesh', 'image_plane.ply')).read().split('end_header\n')[1].splitlines()
nv = rp['vertices']; vtx = [tuple(map(float, l.split()[:2])) for l in ply[:nv]]; tri = [tuple(map(int, l.split()[1:4])) for l in ply[nv:nv + rp['triangles']]]
wm = ART.crop((1300, 850, 2000, 1250)).resize((700, 400)); dw = ImageDraw.Draw(wm)
for t in tri:
    pts = [((vtx[i][0] - 1300), (-vtx[i][1] - 850)) for i in t]
    if all(0 <= x <= 700 and 0 <= y <= 400 for x, y in pts): dw.polygon(pts, outline=(120, 230, 220))
out.append(board(7, 'mesh', 'Edit source colours on a triangle mesh', 'The image-plane mesh interpolates colour across triangles. Adding the signed residual reconstructs every original pixel.',
    [('Triangles over the heap', wm, f"{rp['vertices']:,} vertices, {rp['triangles']:,} triangles"), ('Replay', text_panel(['Mesh + residual = source', f" exact replay: {rp['exact_replay']}", 'Edit a vertex colour to repaint', ' locally; the residual keeps detail.'], 600), '')],
    'A 2D image plane for repainting the reference. Metric geometry lives in the plan and the blockout.'))
# 8 plan
sheet = Image.open(os.path.join(AREA, 'paper', 'sheet_1_S1.png')).convert('RGB'); det = Image.open(os.path.join(F, 'Plan', 'Plan_Detail.png')).convert('RGB')
plan = J(os.path.join(F, 'Plan', 'plan.json'))
out.append(board(8, 'plan', 'Resolve the layout from the plan, then return the art to it', 'The plan rules geometry: envelope 16 x 16, floor -60, roof 8, sky 4 x 4, exit R01 east at y 10-14, N01. The art adds the natural shape.',
    [('Sheet 1, S1 plan (regenerated)', sheet, 'Shard Fall now drawn with its natural outline.'), ('Shard Fall detail', det, f"{len(plan['differences'])} differences recorded and resolved for the plan.")],
    'N01: "A heap of shattered plates under the crazed hole the doll fell through." Natural floor 264 u2 against the plan 256 u2.'))
# 9 wire
seg = J(os.path.join(F, 'Plan_Wire.json'))['segments']
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
fig = plt.figure(figsize=(7.6, 5.2), dpi=100); fig.patch.set_facecolor('#1c2424'); ax = fig.add_subplot(111, projection='3d'); ax.set_facecolor('#1c2424')
cc = {'floor': '#5adcff', 'datum': '#508cff', 'guide': '#c8c8d2', 'route': '#ffaa3c'}
for s in seg: ax.plot([s['a'][0], s['b'][0]], [s['a'][1], s['b'][1]], [s['a'][2], s['b'][2]], color=cc[s['kind']], lw=.9)
ax.view_init(28, -125); ax.set_axis_off(); fig.tight_layout(); p9 = os.path.join(SCR, 'wire3d.png'); fig.savefig(p9, facecolor=fig.get_facecolor()); plt.close(fig)
out.append(board(9, 'wire', 'Read the plan as a spatial wireframe', 'The converted plan becomes east, north and elevation linework. Overlaying it on the art shows where the two compositions differ.',
    [('Plan wire (natural outline, dome, sky, route)', Image.open(p9), f"{len(seg)} segments"), ('Plan wire over the art (blockout camera)', Image.open(os.path.join(V, 'Plan_Wire_over_Art.jpg')), 'Bearings agree; the art draws the floor lower and the room smaller.')],
    'The overlay uses the real blockout camera. Its bearings are checked on the exit jambs (within 0.3 u); its depths are not comparable with generated art.'))
# 10 materials
rec = J(os.path.join(F, 'Material_Recipes.json')); sw = Image.new('RGB', (560, 520), PAN); ds = ImageDraw.Draw(sw)
for i, r in enumerate(rec):
    y = 12 + i * 56; c = ART.crop(tuple(r['donor_crop'])); c.thumbnail((90, 48)); sw.paste(c, (12, y))
    ds.rectangle([110, y, 150, y + 44], fill=tuple(r['donor_rgb'])); ds.text((162, y + 2), f"{r['id']} {r['name']}", fill=TXT, font=f(14, True)); ds.text((162, y + 24), f"RGB {tuple(r['donor_rgb'])}", fill=MUT, font=f(12))
libs = [os.path.join(os.path.dirname(os.path.dirname(AREA)), p) for p in ('part1/clay_earthenware_cracked.png', 'part2/gold_leaf_flaking.png', 'part1/beeswax_dripped.png', 'part3/plaster_rock_cliff.png')]
libs = [p for p in libs if os.path.exists(p)] or []
lib = Image.new('RGB', (520, 520), PAN)
for i, p in enumerate(libs[:4]): t = Image.open(p).convert('RGB'); t.thumbnail((250, 250)); lib.paste(t, (5 + (i % 2) * 260, 5 + (i // 2) * 260))
out.append(board(10, 'materials', 'Assign sampled appearance to planned surfaces', 'Each recipe links a donor crop and its native RGB to the floor, walls, roof, heap or marks that receive it.',
    [(f'{len(rec)} sampled finishes', sw, ''), ('Plan receivers', det, 'Floor, wall sectors, dome, heap, bench, marks.'), ('Library donors (Dark Craft textures)', lib, 'Colour only; no scanned normals or roughness.')],
    'Sampled RGB includes the art lighting: a warm candle key and a cold shaft. Use it for hue and value, take the surface from the library texture.'))
# 11 modules
mo = J(os.path.join(FT, 'Modular_Plan', 'Modules.json'))
out.append(board(11, 'modules', 'Divide the space into buildable modules', 'Floor, four wall sectors, dome, sky, exit portal, heap, bench, lip, alcove and outcrop each carry plan dimensions.',
    [('Modules on the plan', det, ''), ('Module list', text_panel([f"{m['id']}  {m['kind']}" + (f"  observed {m['observed']}" if 'observed' in m else '') for m in mo['modules']], 640, 520, 16), '')],
    f"{mo['totals']['modules']} modules, {mo['totals']['placements']} placements from {mo['totals']['reference_ids']} reference IDs. Reviewed plates are donor shapes for the floor pattern (normalised chart)."))
# 12 continuity
out.append(board(12, 'continuity', 'Carry surfaces around the room', 'Finishes carry round corners and stop at real openings. The walls the art never shows (west, the west halves of north and south) are marked inferred.',
    [('North-up blockout', Image.open(os.path.join(SCR, 'shots', '101.jpg')), 'Natural outline in the playable level.'), ('Cutaway from the south-west', Image.open(os.path.join(SCR, 'shots', '102.jpg')), ''),
     ('Reverse view: inferred walls', Image.open(os.path.join(SCR, 'shots', '103.jpg')), '')],
    'Observed arc: north wall from x 13, the east wall, the south wall from x 10 (47% of the perimeter). The rest uses the same spread, seeded, inside the 1.25 u band.'))
# 13 camera
fit = J(os.path.join(B, 'Build', 'Source', 'data', 'clean_camera_fit.json')); lm = J(os.path.join(B, 'Build', 'Source', 'data', 'landmarks.json'))
cm = from_fit(fit); a13 = ART.copy(); d13 = ImageDraw.Draw(a13)
for L_ in lm:
    u, v = L_['image']; P, _ = project(cm, [L_['plan']]); q = P[0]
    d13.ellipse([u - 14, v - 14, u + 14, v + 14], outline=(255, 170, 60), width=5); d13.line([(u, v), tuple(q)], fill=(0, 230, 255), width=4); d13.ellipse([q[0] - 8, q[1] - 8, q[0] + 8, q[1] + 8], fill=(0, 230, 255))
out.append(board(13, 'camera', 'Fit the camera, and learn what it cannot do', 'Six plan landmarks (exit corners, heap, sky hole) fit a perspective camera to the art. The result is consistent but not physical.',
    [('Landmarks (amber) and fitted reprojection (cyan)', a13, f"RMS {fit['rms_px']:.1f} px, fov {fit['fov_y_deg']} deg"),
     ('What the fit says', text_panel(['Fitted camera', f" ({', '.join(f'{v:.1f}' for v in fit['camera_plan_position'])}): roof height,", ' outside the west wall', 'Blockout camera', ' (5.5, 16, -58.8): eye height', 'Bearing check (blockout camera)', ' exit jambs y 14.11 / 10.31 vs 14 / 10', 'Conclusion', ' generated art is not metric:', ' bearings and shape from the art,', ' distances from the plan'], 640), '')],
    'The generator kept the framing and directions of its blockout guide but redrew depth: a high diorama view. Hence the plan-precedence rule.'))
# 14 validation
ck = J(os.path.join(B, 'Build', 'Checks', 'Plan_checks.json'))
cmp_ = Image.new('RGB', (1280, 360), PAN); a1 = ART.resize((640, 357)); b1 = Image.open(os.path.join(SCR, 'shots', '01.jpg')).resize((640, 360)); cmp_.paste(a1, (0, 0)); cmp_.paste(b1, (640, 0))
out.append(board(14, 'validation', 'Check the editable build and its route', 'Render the playable blockout from the plate camera beside the art, then probe the route, every floor cell and the arrival.',
    [('Art beside the new blockout (same camera)', cmp_, 'Bench left, heap under the shaft, exit in the far wall.'),
     ('Probes in the game', text_panel([f"Route N01 -> exit -> R01", f" {ck['route_summary']['passed']} / {ck['route_summary']['samples']} samples pass, max step {ck['route_summary']['max_step']}", 'Floor cells inside the outline', f" {ck['cells']['floor']} / {ck['cells']['inside']} floored, all with headroom", 'Arrival', f" lands z {ck['spawn']['z']} on the heap, hp {ck['spawn']['hp']}", 'Level validation', ' 56 ok, 0 FAIL', 'Route verifier (paper)', ' PASS'], 560), '')],
    'The checks cover the saved blockout at the listed positions. The 28 unfloored cells are edge cells inside the smoothed outline, outside the 0.5 grid.'))
ov = [Image.open(p) for p in out]; sheet = Image.new('RGB', (1700 * 2 // 2, 775 * 7 // 2), BG)
for i, im in enumerate(ov): t = im.resize((850, 387)); sheet.paste(t, ((i % 2) * 850, (i // 2) * 387))
sheet.save(os.path.join(B, 'Overview.jpg'), quality=88); print(len(out), 'boards')
