#!/usr/bin/env python3
"""Plate 01 Shard Fall: break the 2D map into big structural pieces for fresh generation.

The clean plan is redrawn from paper/shapes.json (same geometry as Plan_Detail and the paper map, without the
camera, rays and notes). It is cut on straight seams into a 3 x 3 set of floor-plan pieces plus one roof piece.
Each piece gets: its crop of the 2D map (seams marked, locator inset), a written description, the material
reference board (crops of the plate art), and a generation prompt. Structure only: no dressing, no background.

    python3 plate01_map_pieces.py  ->  breakdown/plate01/Map_Pieces/{Plate01_Map.png, Plate01_Map_Pieces_Index.png,
                                        Material_Reference.jpg, pieces/*.png, pieces.json, prompts/*.txt}
"""
import json, math, os
import numpy as np, cv2
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
B = os.path.join(AREA, 'breakdown', 'plate01'); OUT = os.path.join(B, 'Map_Pieces'); os.makedirs(os.path.join(OUT, 'pieces'), exist_ok=True)
os.makedirs(os.path.join(OUT, 'prompts'), exist_ok=True)
SH = json.load(open(os.path.join(AREA, 'paper', 'shapes.json')))['Shard Fall']; FT = {f['id']: f for f in SH['features']}
ART = os.path.join(B, 'Foundation', 'Reference', 'Plate01_Shard_Fall.png')

# ------------------------------------------------------------------ map frame (metres) and raster
X0, X1, Y0, Y1, PPM = 1.0, 23.0, 1.0, 22.5, 100          # 100 px per metre
WPX, HPX = int((X1 - X0) * PPM), int((Y1 - Y0) * PPM)
def px(x, y): return (int(round((x - X0) * PPM)), int(round((Y1 - y) * PPM)))
def pxa(P): return np.array([px(x, y) for x, y in P], np.int32)
O = np.array(SH['outline']); BAND = SH['band']
COL = {'paper': (251, 248, 242), 'floor': (232, 221, 212), 'rock': (178, 158, 140), 'rock_edge': (120, 98, 82), 'wall': (92, 66, 52),
       'bench': (222, 200, 168), 'lip': (214, 196, 170), 'heap': (205, 196, 184), 'grid': (225, 216, 206), 'grid5': (196, 182, 168),
       'sky': (52, 120, 150), 'text': (60, 42, 34), 'seam': (200, 40, 40), 'tunnel': (204, 190, 178)}
FONT = '/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'; FONTB = '/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'
def font(sz, bold=False):
    try: return ImageFont.truetype(FONTB if bold else FONT, sz)
    except OSError: return ImageFont.load_default()

def masks():
    inside = np.zeros((HPX, WPX), np.uint8); cv2.fillPoly(inside, [pxa(O)], 255)
    tun = np.zeros_like(inside); cv2.fillPoly(tun, [pxa([(19.8, 10.15), (X1 + 1, 10.15), (X1 + 1, 13.85), (19.8, 13.85)])], 255)   # R01 clear width 3.7
    room = cv2.bitwise_or(inside, tun); k = int(BAND * PPM) * 2 + 1
    rock = cv2.dilate(room, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k))); rock = cv2.bitwise_and(rock, cv2.bitwise_not(room))
    return inside, tun, room, rock

def draw_map(scale=1.0, labels=True, sky=False):
    inside, tun, room, rock = masks()
    img = np.zeros((HPX, WPX, 3), np.uint8); img[:] = COL['paper']
    img[rock > 0] = COL['rock']; img[room > 0] = COL['floor']; img[tun > 0] = COL['tunnel']
    # hatch the rock mass
    hatch = np.zeros_like(rock)
    for c in range(-HPX, WPX, 28): cv2.line(hatch, (c, HPX), (c + HPX, 0), 255, 2)
    img[(hatch > 0) & (rock > 0)] = COL['rock_edge']
    # bench and lip (clipped to the room)
    b = FT['SF-BENCH']; bx0, by_top = b['from']; bx1, by1 = b['to']; d = b['depth']
    bench = np.zeros_like(inside); cv2.fillPoly(bench, [pxa([(bx0, by_top - d), (bx1 + 2, by_top - d), (bx1 + 2, by_top + 3), (bx0, by_top + 3)])], 255)
    cv2.fillPoly(bench, [pxa([(bx1 - d, by1), (bx1 + 2, by1), (bx1 + 2, by_top + 3), (bx1 - d, by_top + 3)])], 255); bench = cv2.bitwise_and(bench, inside)
    img[bench > 0] = COL['bench']; hb = np.zeros_like(bench)
    for c in range(-HPX, WPX, 22): cv2.line(hb, (c, 0), (c + HPX, HPX), 255, 2)
    img[(hb > 0) & (bench > 0)] = (176, 150, 116)
    (lx0, ly0), (lx1, ly1) = FT['SF-LIP']['at']; lip = np.zeros_like(inside); cv2.fillPoly(lip, [pxa([(lx0, ly0), (lx1 + 0.3, ly0), (lx1 + 0.3, ly1), (lx0, ly1)])], 255)
    lip = cv2.bitwise_and(lip, cv2.bitwise_or(inside, tun)); img[lip > 0] = COL['lip']
    for yy in np.arange(ly0 + 0.25, ly1, 0.5):
        for xx in np.arange(lx0 + 0.2, lx1, 0.45): cv2.circle(img, px(xx + 0.1 * math.sin(yy * 7), yy), 5, (150, 130, 110), -1)
    # heap terraces
    hc = FT['SF-HEAP']['centre']
    for (r, h), shade in zip(FT['SF-HEAP']['terraces'], (0, 12, 24)):
        cv2.circle(img, px(*hc), int(r * PPM), tuple(int(v) - shade for v in COL['heap']), -1, cv2.LINE_AA)
        cv2.circle(img, px(*hc), int(r * PPM), (110, 92, 80), 3, cv2.LINE_AA)
    # outcrop boulder (hatched ellipse at the wall)
    ox = sum(FT['SF-OUT']['x']) / 2; ov = np.zeros_like(inside); cv2.ellipse(ov, px(ox, 5.4), (int(1.7 * PPM), int(1.3 * PPM)), 0, 0, 360, 255, -1)
    ovr = cv2.bitwise_and(ov, cv2.dilate(room, np.ones((3, 3), np.uint8))); img[ovr > 0] = (196, 160, 136)
    hob = np.zeros_like(ov)
    for c in range(-HPX, WPX, 18): cv2.line(hob, (c, 0), (c + HPX, HPX), 255, 2)
    img[(hob > 0) & (ovr > 0)] = (150, 112, 92); cv2.ellipse(img, px(ox, 5.4), (int(1.7 * PPM), int(1.3 * PPM)), 0, 0, 360, (110, 80, 64), 3, cv2.LINE_AA)
    # grid
    g = img.copy()
    for x in range(int(X0), int(X1) + 1):
        cv2.line(g, (px(x, 0)[0], 0), (px(x, 0)[0], HPX), COL['grid5'] if x % 5 == 0 else COL['grid'], 3 if x % 5 == 0 else 1)
    for y in range(int(Y0), int(Y1) + 1):
        cv2.line(g, (0, px(0, y)[1]), (WPX, px(0, y)[1]), COL['grid5'] if y % 5 == 0 else COL['grid'], 3 if y % 5 == 0 else 1)
    img = cv2.addWeighted(g, 0.55, img, 0.45, 0)
    # wall line (the cave wall surface) and the tunnel walls
    cv2.polylines(img, [pxa(O)], True, COL['wall'], 6, cv2.LINE_AA)
    for yy in (10.15, 13.85): cv2.line(img, px(20.0, yy), px(X1 + 1, yy), COL['wall'], 6, cv2.LINE_AA)
    # R01 portal: arch frame marks on the jambs
    for yy in (10.15, 13.85):
        cv2.rectangle(img, px(19.55, yy + (0.35 if yy > 12 else -0.35)), px(20.25, yy), (120, 90, 70), -1)
    # sky hole (roof above, index only): core dashed, rim dotted
    a, b_, c, d_ = FT['SF-HOLE']['core']
    if sky:
        for (p, q) in [((a, b_), (c, b_)), ((c, b_), (c, d_)), ((c, d_), (a, d_)), ((a, d_), (a, b_))]:
            L = math.hypot(q[0] - p[0], q[1] - p[1]); n = int(L / 0.3)
            for i in range(0, n, 2):
                t0, t1 = i / n, (i + 1) / n; cv2.line(img, px(p[0] + (q[0] - p[0]) * t0, p[1] + (q[1] - p[1]) * t0), px(p[0] + (q[0] - p[0]) * t1, p[1] + (q[1] - p[1]) * t1), COL['sky'], 5, cv2.LINE_AA)
        rim = FT['SF-HOLE']['rim']; rng = np.random.default_rng(7)
        for t in np.linspace(0, 2 * math.pi, 160, endpoint=False):
            cc, ss = math.cos(t), math.sin(t); r = 2.0 / max(abs(cc), abs(ss)) + rim * (0.5 + 0.5 * math.sin(5 * t) * math.cos(3 * t))
            cv2.circle(img, px(12 + cc * r, 12 + ss * r), 4, COL['sky'], -1, cv2.LINE_AA)
    pil = Image.fromarray(img); dr = ImageDraw.Draw(pil)
    if labels:
        def lab(x, y, s, sz=34, col=COL['text'], bold=True, anchor='mm'):
            p = px(x, y); f = font(sz, bold); bb = dr.textbbox(p, s, font=f, anchor=anchor); dr.rectangle((bb[0] - 6, bb[1] - 4, bb[2] + 6, bb[3] + 4), fill=(251, 248, 242))
            dr.text(p, s, font=f, fill=col, anchor=anchor)
        lab(17.2, 18.9, 'bench +0.5 m', 30); lab(19.0, 16.6, 'bench', 28)
        lab(19.3, 10.55, 'lip +0.3', 24); lab(21.6, 12.0, 'R01 arch', 30); lab(21.6, 11.3, '3.7 w x 3.4 h', 24, bold=False); lab(21.6, 12.7, 'to N02 ->', 24, bold=False)
        lab(12.0, 12.0, 'shard heap', 30); lab(12.0, 11.35, '+1.2 top', 24, bold=False); lab(12.0, 9.65, '+0.4', 22, bold=False); lab(13.4, 12.95, '+0.8', 22, bold=False)
        if sky: lab(12.0, 14.85, 'sky hole 4 x 4 in the roof above', 26, COL['sky'])
        lab(11.15, 3.3, 'alcove', 30); lab(11.15, 2.75, 'roof 2.6, 1.6 deep', 22, bold=False)
        lab(ox, 5.6, 'outcrop', 30); lab(ox, 5.0, 'clay boulder 3 m', 22, bold=False)
        lab(5.2, 18.0, 'cave wall', 26, bold=False); lab(2.0, 13.0, 'rock', 24, (90, 70, 58), bold=False)
    for x in range(5, int(X1) + 1, 5): dr.text((px(x, 0)[0] + 6, HPX - 34), f'{x}', font=font(26), fill=(120, 104, 92))
    for y in range(5, int(Y1) + 1, 5): dr.text((8, px(0, y)[1] + 4), f'{y}', font=font(26), fill=(120, 104, 92))
    # north arrow
    nx, ny = WPX - 90, 120; dr.polygon([(nx, ny - 60), (nx - 22, ny), (nx + 22, ny)], fill=COL['text']); dr.text((nx, ny + 26), 'N', font=font(34, True), fill=COL['text'], anchor='mm')
    return pil

# ------------------------------------------------------------------ pieces (straight seams)
XS = [X0, 9.33, 14.67, X1]; YS = [Y0, 9.33, 15.0, Y1]
NAMES = {(0, 0): 'SW', (1, 0): 'S', (2, 0): 'SE', (0, 1): 'W', (1, 1): 'C', (2, 1): 'E', (0, 2): 'NW', (1, 2): 'N', (2, 2): 'NE'}
DESC = {
 'SW': ('south-west corner with the outcrop',
        'The rounded south-west corner of the cave: a natural wall of layered red fired-clay strata curving from the west wall into the south wall, '
        'undercut at the base, with thin gold kintsugi seams running through the cracks. On the south wall at the east side of this piece a big clay '
        'outcrop boulder (about 3 m wide, 3 m tall) pushes 2 m into the room, layered like the wall. Floor: dark grit, with mended cream porcelain '
        'floor plates (thin gold seams between them) toward the room side.', 'north-east', ('E', 'N')),
 'S':  ('south wall with the blind alcove',
        'A stretch of the south cave wall of layered red clay strata with gold seam cracks. In it, a blind alcove: a rounded recess 3.4 m wide, '
        '2.6 m tall and 1.6 m deep with a closed, shadowed back and a low clay ceiling. Floor: mended cream porcelain plates with thin gold kintsugi '
        'seams, grit along the wall foot.', 'north', ('W', 'E', 'N')),
 'SE': ('south-east corner',
        'The rounded south-east corner: the south wall turns into the east wall (south of the exit). Natural layered red clay with gold veins, '
        'an undercut base and deep horizontal strata ledges. Floor: grit and a few mended porcelain plates.', 'north-west', ('W', 'N')),
 'W':  ('west wall',
        'A straight-ish stretch of the natural west wall: layered red clay strata with gold seam cracks, undercut at the base. Floor: grit and mended '
        'porcelain plates with gold seams. (This side is behind the camera in the painting, so keep it in the same family as the other walls.)', 'east', ('S', 'E', 'N')),
 'C':  ('the arrival heap (N01)',
        'The centre of the room, where the player lands: a low mound of broken cream porcelain plates and gold-mended shards piled over grey grit, '
        'about 4.4 m across, rising in three soft terraces to 1.2 m with a flattish top 1.6 m wide. Around it, a floor of large mended porcelain '
        'plates with thin gold kintsugi seams. No walls in this piece; the sky hole is in the separate roof piece above it.', 'south-west', ('S', 'W', 'E', 'N')),
 'E':  ('east wall with the R01 exit arch',
        'The east cave wall with the only exit: a natural round-arched tunnel mouth in red clay, clear opening 3.7 m wide and 3.4 m tall (the arch '
        'springs at 2.4 m), with a ragged thick clay frame; the first 2 m of the tunnel run east into darkness, its floor falling gently. Across the '
        'floor in front of the arch, a low rubble lip 0.3 m high and 1.4 m deep (walkable). Layered clay walls with gold seam veins on both sides; at '
        'the north jamb the 0.5 m clay bench from the north-east corner ends. The tunnel is cut off 2 m in (it continues as the next link).', 'west', ('W', 'S', 'N')),
 'NW': ('north-west corner',
        'The rounded north-west corner: natural layered red clay wall curving from the west wall into the north wall, gold seam cracks, undercut base. '
        'Floor: grit and mended porcelain plates.', 'south-east', ('S', 'E')),
 'N':  ('north wall where the bench begins',
        'A stretch of the north cave wall of layered red clay strata with gold veins. At the east end of this piece a low eroded clay bench begins: '
        '0.5 m high, 2 m deep along the wall, with a walkable, roughly flat sandy top and a rounded front face; it continues east across the seam. '
        'Floor: mended cream porcelain plates with gold seams.', 'south', ('W', 'S', 'E')),
 'NE': ('north-east corner with the wrapping bench',
        'The rounded north-east corner. A low eroded clay bench (0.5 m high, 2 m deep, walkable sandy top, rounded front face) runs along the north '
        'wall and wraps the corner, turning south down the east wall to stop beside the exit jamb. Behind it, tall walls of layered red clay strata '
        'with gold kintsugi seam veins. Floor in front: mended porcelain plates.', 'south-west', ('W', 'S')),
}
OPP = {'W': 'west', 'E': 'east', 'S': 'south', 'N': 'north'}

def piece_bounds(i, j): return XS[i], XS[i + 1], YS[j], YS[j + 1]
def neighbour(i, j, side):
    di, dj = {'W': (-1, 0), 'E': (1, 0), 'S': (0, -1), 'N': (0, 1)}[side]; return NAMES.get((i + di, j + dj))

def piece_image(full, i, j, pid):
    x0, x1, y0, y1 = piece_bounds(i, j); m = 0.6
    l, t = px(max(X0, x0 - m), min(Y1, y1 + m)); r, b = px(min(X1, x1 + m), max(Y0, y0 - m)); crop = full.crop((l, t, r, b)).copy()
    dr = ImageDraw.Draw(crop); ox_, oy_ = l, t
    # fade the margin outside the piece
    ov = Image.new('RGBA', crop.size, (255, 255, 255, 0)); od = ImageDraw.Draw(ov); a0, a1 = px(x0, y1), px(x1, y0)
    box = (a0[0] - ox_, a0[1] - oy_, a1[0] - ox_, a1[1] - oy_)
    od.rectangle((0, 0, crop.size[0], box[1]), fill=(255, 255, 255, 150)); od.rectangle((0, box[3], crop.size[0], crop.size[1]), fill=(255, 255, 255, 150))
    od.rectangle((0, box[1], box[0], box[3]), fill=(255, 255, 255, 150)); od.rectangle((box[2], box[1], crop.size[0], box[3]), fill=(255, 255, 255, 150))
    crop = Image.alpha_composite(crop.convert('RGBA'), ov).convert('RGB'); dr = ImageDraw.Draw(crop)
    dr.rectangle(box, outline=(40, 40, 40), width=3)
    for side in ('W', 'E', 'S', 'N'):
        nb = neighbour(i, j, side)
        if not nb: continue
        if side in ('W', 'E'): xx = box[0] if side == 'W' else box[2]; seg = [(xx, box[1]), (xx, box[3])]
        else: yy = box[3] if side == 'S' else box[1]; seg = [(box[0], yy), (box[2], yy)]
        (sx, sy), (ex, ey) = seg; L = math.hypot(ex - sx, ey - sy); n = int(L / 24)
        for k in range(0, n, 2): dr.line((sx + (ex - sx) * k / n, sy + (ey - sy) * k / n, sx + (ex - sx) * (k + 1) / n, sy + (ey - sy) * (k + 1) / n), fill=COL['seam'], width=7)
        mx, my = (sx + ex) / 2, (sy + ey) / 2; txt = f'seam \u2192 P01-{nb}'; f = font(30, True)
        tb = dr.textbbox((0, 0), txt, font=f); tw, th = tb[2] - tb[0] + 16, tb[3] - tb[1] + 12
        lab_ = Image.new('RGB', (tw, th), (255, 255, 255)); ImageDraw.Draw(lab_).text((8, 6 - tb[1]), txt, font=f, fill=COL['seam'])
        if side in ('W', 'E'):   # vertical seams: the label runs along the line, inside the piece
            lab_ = lab_.rotate(90 if side == 'W' else -90, expand=True); xx = int(sx + 10) if side == 'W' else int(sx - 10 - lab_.size[0]); crop.paste(lab_, (xx, int(my - lab_.size[1] / 2)))
        else:
            yy = int(sy - 12 - th) if side == 'S' else int(sy + 12); crop.paste(lab_, (int(mx - tw / 2), yy))
    # scale every piece to the same size (longest side 1600 px), then a header: id, title, size and legend; locator on the right
    k_ = 1600 / max(crop.size); crop = crop.resize((int(crop.size[0] * k_), int(crop.size[1] * k_)), Image.LANCZOS); W_, H_ = crop.size; HB = 300
    loc = full.resize((int(WPX * 0.115), int(HPX * 0.115))); ld = ImageDraw.Draw(loc); s_ = 0.115
    q0, q1 = px(x0, y1), px(x1, y0); ld.rectangle((q0[0] * s_, q0[1] * s_, q1[0] * s_, q1[1] * s_), outline=COL['seam'], width=5)
    can = Image.new('RGB', (max(W_, 1150), H_ + HB), (251, 248, 242)); can.paste(crop, ((can.size[0] - W_) // 2, HB)); d2 = ImageDraw.Draw(can)
    d2.text((24, 55), f'P01-{pid}', font=font(52, True), fill=COL['seam'], anchor='lm'); d2.text((24, 125), DESC[pid][0], font=font(36, True), fill=COL['text'], anchor='lm')
    d2.text((24, 190), f'{x1 - x0:.1f} m x {y1 - y0:.1f} m  |  1 grid square = 1 m  |  north up', font=font(28), fill=COL['text'], anchor='lm')
    d2.text((24, 245), 'red dashed = cut seams | hatched = solid rock | beige = floor', font=font(26), fill=(110, 90, 78), anchor='lm')
    can.paste(loc, (can.size[0] - loc.size[0] - 16, (HB - loc.size[1]) // 2)); d2.rectangle((can.size[0] - loc.size[0] - 16, (HB - loc.size[1]) // 2, can.size[0] - 16, (HB + loc.size[1]) // 2), outline=(60, 60, 60), width=2)
    return can

def roof_image():
    """Roof piece: reflected ceiling plan (looking up, drawn north-up as from above) with the dome heights and the sky hole."""
    inside, tun, room, rock = masks(); img = np.zeros((HPX, WPX, 3), np.uint8); img[:] = COL['paper']; img[rock > 0] = COL['rock']; img[room > 0] = (214, 196, 184)
    yy, xx = np.mgrid[0:HPX, 0:WPX]; X = X0 + xx / PPM; Y = Y1 - yy / PPM; dd = np.maximum(abs(X - 12), abs(Y - 12)) - 2
    for lim, colr in ((6, (204, 184, 170)), (3, (190, 166, 150))): img[(dd < lim) & (inside > 0)] = colr
    a, b_, c, d_ = FT['SF-HOLE']['core']; hole = (X > a - 0.25) & (X < c + 0.25) & (Y > b_ - 0.25) & (Y < d_ + 0.25); img[hole] = (236, 244, 248)
    cv2.polylines(img, [pxa(O)], True, COL['wall'], 6, cv2.LINE_AA); pil = Image.fromarray(img); dr = ImageDraw.Draw(pil)
    def lab(x, y, s, sz=34, col=COL['text'], bold=True):
        p = px(x, y); f = font(sz, bold); bb = dr.textbbox(p, s, font=f, anchor='mm'); dr.rectangle((bb[0] - 6, bb[1] - 4, bb[2] + 6, bb[3] + 4), fill=(251, 248, 242)); dr.text(p, s, font=f, fill=col, anchor='mm')
    lab(12, 12.4, 'SKY HOLE 4 x 4', 34, COL['sky']); lab(12, 11.6, 'crazed rim; 3.5 m shaft up to daylight', 22, COL['sky'], False)
    lab(12, 16.6, 'dome +8 m within 3 m of the hole', 26, bold=False); lab(12, 18.9, '+7 m', 26, bold=False); lab(6.0, 18.6, '+6 m at the walls', 26, bold=False)
    lab(21.3, 12.0, 'R01 tunnel roof', 22, bold=False); lab(21.3, 11.4, '(not in this kit)', 20, bold=False)
    can = Image.new('RGB', (WPX, HPX + 200), (251, 248, 242)); can.paste(pil, (0, 200)); d2 = ImageDraw.Draw(can)
    d2.text((24, 60), 'P01-ROOF  the cave ceiling over the whole room', font=font(40, True), fill=COL['text'], anchor='lm')
    d2.text((24, 130), 'roof plan: heights above the floor  |  1 grid square = 1 m  |  north up  |  the outer edge sits on the wall tops', font=font(28), fill=COL['text'], anchor='lm')
    return can

# ------------------------------------------------------------------ material reference board (crops of the plate art)
SWATCH = [('M1 red fired-clay wall strata with gold kintsugi seams', (2420, 150, 2752, 1080)),
          ('M2 layered clay ledges and gold veins', (1660, 560, 2010, 880)),
          ('M3 mended porcelain floor plates, gold seams', (720, 1220, 1560, 1536)),
          ('M4 shard heap: porcelain shards over grit', (1950, 1000, 2350, 1220)),
          ('M5 clay bench top and face (sandy, eroded)', (600, 890, 1050, 1080)),
          ('M6 roof underside: sculpted clay lobes', (380, 0, 1350, 340)),
          ('M7 crazed pale clay at the sky hole (ignore roots)', (1540, 50, 1900, 230)),
          ('M8 arched tunnel mouth in clay (R01)', (2010, 580, 2470, 1010))]
def material_board():
    art = Image.open(ART).convert('RGB'); cells = []
    for name, box in SWATCH:
        c = art.crop(box); c.thumbnail((560, 400)); cell = Image.new('RGB', (580, 470), (240, 236, 230)); cell.paste(c, ((580 - c.size[0]) // 2, 10 + (400 - c.size[1]) // 2))
        d = ImageDraw.Draw(cell); d.text((290, 440), name, font=font(19, True), fill=(50, 36, 30), anchor='mm'); cells.append(cell)
    board = Image.new('RGB', (4 * 580 + 50, 2 * 470 + 120), (250, 247, 242)); d = ImageDraw.Draw(board)
    d.text((25, 45), 'Material reference: The Shard Fall (Dark Craft, Area 2). Materials and surface character only.', font=font(30, True), fill=(50, 36, 30), anchor='lm')
    for k, cell in enumerate(cells): board.paste(cell, (10 + (k % 4) * 590, 90 + (k // 4) * 480))
    return board

STYLE = ('Dark-fantasy handmade-craft world at grand scale: fired red clay and cream porcelain glued back together with gold kintsugi seams; '
         'ancient, ruined and heavy, never cute.')
def prompt_for(pid, title, desc, view, seams, size, roof=False):
    seam_txt = ', '.join(f"{OPP[s]} (joins P01-{s_n})" for s, s_n in seams) if seams else ''
    if roof:
        return ('Image 1 is the material reference board: take only its materials and surface character. Image 2 is the roof plan of this piece '
                '(north up, 1 grid square = 1 m, heights above the floor).\n\n'
                f'Make a fresh render of one modular structural piece of a cave level, P01-ROOF: {desc}\n\n'
                f'{STYLE}\n\nShow it as a single game-ready 3D environment kit piece, seen from below at a three-quarter angle so the sculpted underside '
                'and the hole are visible, floating on a plain mid-grey studio background with soft even lighting. Its outer edge is a clean cut where it '
                'sits on the wall tops. No props or dressing (no roots, cobwebs, candles), no characters, no text or labels.')
    return ('Image 1 is the material reference board: take only its materials and surface character, not its composition. Image 2 is this '
            "piece's part of the level's 2D floor plan (north up, 1 grid square = 1 m): build exactly that footprint; dark outline = cave wall face, "
            'hatched brown = solid rock behind it, beige = walkable floor, red dashed lines = straight cut seams to the neighbouring pieces.\n\n'
            f'Make a fresh render of one modular structural chunk of a cave level, P01-{pid}, {title} ({size}): {desc}\n\n{STYLE}\n\n'
            f'Show it as a single game-ready 3D environment kit piece in a three-quarter view from the {view}, about 35 degrees above the floor, '
            f'on a plain mid-grey studio background with soft even lighting. The seams on its {seam_txt} sides are flat vertical cut faces '
            'showing a clean cross-section of clay rock and floor. ' + ('' if pid == 'C' else 'Walls rise about 6 m and end in a flat cut top (the ceiling is a separate piece). ') +
            'Structure only: no props or dressing (no candles, fungus, dolls, roots, cobwebs, brass wire, loose shards), no characters, no text or labels.')

def main():
    full = draw_map(); full.save(os.path.join(OUT, 'Plate01_Map.png'))
    idx = draw_map(sky=True); d = ImageDraw.Draw(idx)
    for x in XS[1:-1]: d.line((px(x, 0)[0], 0, px(x, 0)[0], HPX), fill=COL['seam'], width=8)
    for y in YS[1:-1]: d.line((0, px(0, y)[1], WPX, px(0, y)[1]), fill=COL['seam'], width=8)
    pieces = []
    for (i, j), pid in NAMES.items():
        x0, x1, y0, y1 = piece_bounds(i, j); c = px((x0 + x1) / 2, (y0 + y1) / 2); f = font(64, True)
        bb = d.textbbox(c, f'P01-{pid}', font=f, anchor='mm'); d.rectangle((bb[0] - 10, bb[1] - 6, bb[2] + 10, bb[3] + 6), fill=(255, 255, 255)); d.text(c, f'P01-{pid}', font=f, fill=COL['seam'], anchor='mm')
        title, desc, view, sides = DESC[pid]; seams = [(s, neighbour(i, j, s)) for s in sides if neighbour(i, j, s)]
        size = f'{x1 - x0:.1f} m x {y1 - y0:.1f} m footprint'
        im = piece_image(full, i, j, pid); fn = f'P01-{pid}_map.png'; im.save(os.path.join(OUT, 'pieces', fn))
        pr = prompt_for(pid, title, desc, view, seams, size); open(os.path.join(OUT, 'prompts', f'P01-{pid}.txt'), 'w').write(pr)
        pieces.append({'id': f'P01-{pid}', 'title': title, 'bounds_m': {'x': [x0, x1], 'y': [y0, y1]}, 'size_m': [round(x1 - x0, 2), round(y1 - y0, 2)],
                       'seams': {OPP[s]: f'P01-{n}' for s, n in seams}, 'view': f'from the {view}, 35 degrees up', 'description': desc,
                       'map': f'pieces/{fn}', 'prompt': f'prompts/P01-{pid}.txt'})
    d.text((24, 40), 'Plate 01 Shard Fall: 2D map in structural pieces (+ roof P01-ROOF)', font=font(40, True), fill=COL['text'], anchor='lm')
    idx.save(os.path.join(OUT, 'Plate01_Map_Pieces_Index.png'))
    rdesc = ('the cave ceiling over the whole room as one piece: a low domed shell of crumbling red-brown clay whose underside is sculpted into heavy '
             'lobes and hollows, 6 m above the floor at the walls, rising to 7 m and then 8 m near the centre. In the middle, above the arrival heap, a '
             'ragged 4 x 4 m hole with a pale crazed (fine crackle) clay edge rises as a 3.5 m shaft of stacked crazed clay layers, tapering, to daylight. '
             'Footprint about 19 x 19 m.')
    roof_image().save(os.path.join(OUT, 'pieces', 'P01-ROOF_map.png')); pr = prompt_for('ROOF', '', rdesc, '', [], '', roof=True)
    open(os.path.join(OUT, 'prompts', 'P01-ROOF.txt'), 'w').write(pr)
    pieces.append({'id': 'P01-ROOF', 'title': 'the cave ceiling and sky hole', 'bounds_m': {'x': [X0, X1], 'y': [Y0, Y1]}, 'seams': {'all round': 'sits on the wall tops of every wall piece'},
                   'view': 'from below, three-quarter', 'description': rdesc, 'map': 'pieces/P01-ROOF_map.png', 'prompt': 'prompts/P01-ROOF.txt'})
    material_board().save(os.path.join(OUT, 'Material_Reference.jpg'), quality=92)
    json.dump({'plate': 1, 'room': 'Shard Fall', 'map_source': 'paper/shapes.json (same geometry as Foundation/Plan/Plan_Detail.png and the paper map sheet S1)',
               'map_frame_m': {'x': [X0, X1], 'y': [Y0, Y1]}, 'seams_m': {'x': XS[1:-1], 'y': YS[1:-1]}, 'material_reference': 'Material_Reference.jpg',
               'scope': 'structure only: floor, walls, bench, lip, heap, alcove, outcrop, R01 arch mouth, roof and sky hole. No dressing, no background.',
               'pieces': pieces}, open(os.path.join(OUT, 'pieces.json'), 'w'), indent=1)
    print(json.dumps({'pieces': [p['id'] for p in pieces], 'map_px': [WPX, HPX]}))

if __name__ == '__main__':
    main()
