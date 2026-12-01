"""Plate 01 Shard Fall, step 11: the looping north-up route GIF over the rendered floor.

Base: Views/Review/North_Up_Map_base.png (orthographic, north up, centred on (14, 12), 24 u across). Draws the approach
(the doll falls through the crazed sky hole onto the heap at N01), the outbound leg east through the R01 portal toward N02,
and the return leg (R01_back) in a different colour and dash. Labels the approach, exit, direction of travel, the
turn-back point and the respawn; this plate has no gates, pickups or shortcuts.

    python3 plate01_route_gif.py -> Views/Review/North_Up_Route.gif, North_Up_Route_map.png
"""
import os, math, json
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__)); RV = os.path.join(os.path.dirname(os.path.dirname(HERE)), 'breakdown', 'plate01', 'Views', 'Review')
cam = json.load(open(os.path.join(RV, 'review_cameras.json')))['map_camera']; CX, CY = cam['centre_xy']; SC = cam['ortho_scale_u']
base = Image.open(os.path.join(RV, 'North_Up_Map_base.png')).convert('RGB'); S = 760; base = base.resize((S, S), Image.LANCZOS)
def px(x, y): return ((x - (CX - SC / 2)) / SC * S, ((CY + SC / 2) - y) / SC * S)
try: FONT = ImageFont.truetype('DejaVuSans.ttf', 15); BIG = ImageFont.truetype('DejaVuSans-Bold.ttf', 17)
except Exception: FONT = BIG = ImageFont.load_default()
OUT_LEG = [(12.0, 12.0), (14.0, 12.0), (16.5, 12.0), (19.0, 12.0), (20.0, 12.0), (23.0, 12.0), (25.8, 12.0)]
RET_LEG = [(25.8, 12.7), (23.0, 12.7), (20.0, 12.7), (17.0, 12.7), (14.5, 12.7), (12.4, 12.5)]
GOLD, CYAN, WHITE = (255, 200, 60), (90, 220, 255), (236, 230, 220)

def poly_len(P): return sum(math.dist(a, b) for a, b in zip(P, P[1:]))
def along(P, t):
    L = poly_len(P) * t
    for a, b in zip(P, P[1:]):
        d = math.dist(a, b)
        if L <= d: f = L / d; return (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f), (b[0] - a[0], b[1] - a[1])
        L -= d
    return P[-1], (P[-1][0] - P[-2][0], P[-1][1] - P[-2][1])

def dashed(dr, P, col, w, dash=None):
    Q = [px(*p) for p in P]
    if not dash: dr.line(Q, fill=col, width=w); return
    for a, b in zip(Q, Q[1:]):
        d = math.dist(a, b); n = max(1, int(d / dash))
        for k in range(0, n, 2): t0, t1 = k / n, min(1, (k + 1) / n); dr.line([(a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0), (a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1)], fill=col, width=w)

def arrow(dr, p, v, col, size=11):
    x, y = px(*p); ang = math.atan2(-v[1], v[0]); tip = (x + math.cos(ang) * size, y + math.sin(ang) * size)
    l = (x + math.cos(ang + 2.5) * size, y + math.sin(ang + 2.5) * size); r = (x + math.cos(ang - 2.5) * size, y + math.sin(ang - 2.5) * size); dr.polygon([tip, l, r], fill=col)

def static_layer():
    im = base.copy(); dr = ImageDraw.Draw(im, 'RGBA')
    dr.rectangle([px(10, 14), px(14, 10)], outline=(143, 199, 255, 220), width=2)       # sky hole core
    dashed(dr, OUT_LEG, GOLD + (230,), 5); dashed(dr, RET_LEG, CYAN + (230,), 4, dash=12)
    for t in (0.18, 0.45, 0.72, 0.93): p, v = along(OUT_LEG, t); arrow(dr, p, v, GOLD)
    for t in (0.2, 0.5, 0.8): p, v = along(RET_LEG, t); arrow(dr, p, v, CYAN)
    x, y = px(12, 12); dr.ellipse([x - 9, y - 9, x + 9, y + 9], outline=WHITE, width=3); dr.text((x - 52, y + 12), 'N01 heap', fill=WHITE, font=BIG)
    dr.text(px(9.3, 15.6), 'APPROACH: falls through the', fill=(143, 199, 255), font=FONT); dr.text(px(9.3, 15.0), 'crazed sky hole onto the heap', fill=(143, 199, 255), font=FONT)
    x, y = px(20, 12); dr.line([x, y - 26, x, y + 26], fill=GOLD, width=3); dr.text((x - 40, y - 52), 'EXIT  R01 portal', fill=GOLD, font=BIG)
    dr.text(px(21.0, 10.8), 'R01 -> N02 (26 u, falls 1 in 26)', fill=GOLD, font=FONT)
    dr.text(px(21.0, 14.2), 'turn back: R01_back -> N01', fill=CYAN, font=FONT)
    dr.rectangle([8, S - 92, S - 8, S - 8], fill=(18, 16, 15, 215))
    dr.line([20, S - 74, 70, S - 74], fill=GOLD, width=5); dr.text((80, S - 84), 'outbound: N01 -> R01 -> N02', fill=WHITE, font=FONT)
    dashed(dr, [((CX - SC / 2) + (20 / S) * SC, (CY + SC / 2) - (S - 50) / S * SC), ((CX - SC / 2) + (70 / S) * SC, (CY + SC / 2) - (S - 50) / S * SC)], CYAN + (255,), 4, dash=10)
    dr.text((80, S - 60), 'return: R01_back -> N01', fill=WHITE, font=FONT)
    dr.text((20, S - 34), 'No gates, pickups or shortcuts here. Death before CP01 respawns at N01.', fill=(200, 190, 175), font=FONT)
    dr.text((12, 10), 'Plate 01 Shard Fall: north-up route (1 u = 1 m)   N ^', fill=WHITE, font=BIG)
    return im

def main():
    st = static_layer(); frames = []
    for k in range(56):
        im = st.copy(); dr = ImageDraw.Draw(im, 'RGBA')
        if k < 8:   # the drop: the doll falls through the sky hole onto the heap
            x, y = px(12, 12); r = 26 - k * 2.6; dr.ellipse([x - r, y - r, x + r, y + r], outline=(143, 199, 255, 200), width=3); dr.ellipse([x - 6, y - 6, x + 6, y + 6], fill=WHITE)
        elif k < 32:
            t = (k - 8) / 23; p, _ = along(OUT_LEG, t)
            for j in range(1, 6):
                q, _ = along(OUT_LEG, max(0, t - j * 0.025)); a, b = px(*q); dr.ellipse([a - 7 + j, b - 7 + j, a + 7 - j, b + 7 - j], fill=GOLD + (200 - j * 35,))
            a, b = px(*p); dr.ellipse([a - 8, b - 8, a + 8, b + 8], fill=GOLD, outline=(0, 0, 0)); 
        elif k < 36:
            a, b = px(25.8, 12.35); dr.ellipse([a - 9, b - 9, a + 9, b + 9], outline=WHITE, width=3); dr.text((a - 120, b + 14), 'turn-back point', fill=WHITE, font=FONT)
        else:
            t = (k - 36) / 19; p, _ = along(RET_LEG, t)
            for j in range(1, 6):
                q, _ = along(RET_LEG, max(0, t - j * 0.025)); a, b = px(*q); dr.ellipse([a - 7 + j, b - 7 + j, a + 7 - j, b + 7 - j], fill=CYAN + (200 - j * 35,))
            a, b = px(*p); dr.ellipse([a - 8, b - 8, a + 8, b + 8], fill=CYAN, outline=(0, 0, 0))
        frames.append(im)
    pal = frames[0].quantize(colors=200, method=Image.Quantize.MEDIANCUT)
    q = [f.quantize(palette=pal, dither=Image.Dither.NONE) for f in frames]
    out = os.path.join(RV, 'North_Up_Route.gif'); q[0].save(out, save_all=True, append_images=q[1:], duration=[260] * 8 + [90] * 24 + [400] * 4 + [90] * 20, loop=0, optimize=True)
    st.save(os.path.join(RV, 'North_Up_Route_map.png'))
    g = Image.open(out); print(json.dumps({'gif': out, 'frames': g.n_frames, 'size': g.size, 'bytes': os.path.getsize(out)}))

if __name__ == '__main__':
    main()
