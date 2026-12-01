#!/usr/bin/env python3
"""The Mended Deep (DarkCraft Area 2): paper level design sheets, drawn from one data set.

  python3 DarkCraft/area2/tools/paper_map.py      # writes paper/sheet_1_S1.png, sheet_2_S2.png, sheet_3_graph.png,
                                                  # paper/MendedDeep_paper_map.pdf, paper/ledger.json, paper/tables.md
Method: the paper-level-design skill (registered plans and sections, stable N/R/CP/V/E/T/H/S IDs, route and state ledger).
Geometry contract: origin = SW corner of S1; x east, y north, z up; units u (DarkCraft engine units: the doll is 1.2 tall,
eye 1.0); z 0 = the surface (lift-house floor); grid 5 u; revision r1, draft geometry. No stairs anywhere: every change of
height uses one of eight distinct vertical or sloped methods (VT01-VT08).
"""
import json, os
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle, FancyBboxPatch, Polygon, Circle
from matplotlib.backends.backend_pdf import PdfPages

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'paper')
BG, CARD, GRID, INK, MUTE = '#f6f4ee', '#fdfbf6', '#ece6da', '#2b2622', '#6e665e'
BROWN, TEAL, PURP, BLUE, RED, GREEN, GOLD = '#5b3a2e', '#1f5f6b', '#5c4a7a', '#3f86a6', '#9b3b2e', '#3c6e47', '#b8862b'
ROOMF, ROOME, MASS = '#eadfd6', '#a38a7a', '#e8dfd6'
SANS, SERIF = 'DejaVu Sans', 'DejaVu Serif'

# ---------------------------------------------------------------- data (one source for drawings, tables and ledger)
NODES = {  # id: (x, y, z, slice, level, name)
 'N01': (12, 12, -60, 'S1', 'main', 'Shard Fall (arrival)'), 'N02': (38, 12, -61, 'S1', 'main', 'Craze Gallery'),
 'N03': (58, 12, -62, 'S1', 'main', 'Listening Hall'), 'N04': (78, 14, -63, 'S1', 'main', 'Junction'),
 'N05': (103, 15, -64, 'S1', 'main', 'Plate Beds (optional)'), 'CP01': (70, 30, -63, 'S1', 'main', 'Mended Chapel'),
 'N06': (78, 40, -63, 'S1', 'main', 'Platter hinge'), 'N07': (68, 59, -69, 'S1', 'main', 'Gallery of Saints'),
 'N08': (70, 57, -76, 'S1', 'lower', 'Undercroft'), 'S01': (55, 57, -76, 'S1', 'lower', 'Reliquary (secret)'),
 'N09': (46, 58, -70, 'S1', 'main', 'Fracture east lip'), 'N10': (27, 58, -71, 'S1', 'main', 'Fracture west lip'),
 'CP02': (13, 63, -71, 'S1', 'main', "Kint's Workshop"), 'N11': (30, 74, -72, 'S1', 'main', 'Drawbridge west (control)'),
 'N12': (46, 74, -72, 'S1', 'main', 'Drawbridge east'), 'N13': (38, 89, -73, 'S1', 'main', 'Joining Room veil'),
 'N14': (54, 88, -74, 'S1', 'main', 'Joining Room (mini-boss)'), 'N15': (74, 100, -80, 'S1', 'main', 'P1 landing'),
 'N16': (76, 120, -81, 'S2', 'main', 'Ringing Gallery'), 'S02': (60, 120, -81, 'S2', 'main', 'Singing geode (secret)'),
 'N17': (76, 138, -82, 'S2', 'main', 'Fork'), 'N18': (46, 139, -82, 'S2', 'main', 'Kennel Cut head'),
 'N19': (104, 141, -82, 'S2', 'main', 'Lacquer Works gallery'), 'N20': (65, 166, -86, 'S2', 'main', 'Cathedral Approach'),
 'CP03': (47, 171, -86, 'S2', 'main', 'The Last Mend'), 'N21': (64, 174, -87, 'S2', 'main', 'Throat veil'),
 'N22': (66, 186, -88, 'S2', 'main', 'The Throat (boss)'), 'N23': (66, 199, -88, 'S2', 'main', 'Lift base'),
 'N24': (66, 199, 0, 'S2', 'top', 'Lift house, the reveal')}

# Links: id, from, to, plan waypoints (x, y, z) from->to, direction ('two'/'one'), kind, note
LINKS = [
 ('R01', 'N01', 'N02', [(12, 12, -60), (26, 12, -60.5), (38, 12, -61)], 'two', 'walk', 'Tunnel 4 wide, 26 u, gentle fall 1 in 26.'),
 ('R02', 'N02', 'N03', [(38, 12, -61), (58, 12, -62)], 'two', 'walk', 'Through the Craze Gallery; the crazed panel VT02a drops 2 into a pocket and steps out east.'),
 ('R03', 'N03', 'N04', [(58, 12, -62), (70, 12, -62.5), (78, 14, -63)], 'two', 'walk', 'Two lanes through the Listening Hall: scree (loud, H03a) or the mended lane (quiet, T01).'),
 ('R04', 'N04', 'N05', [(78, 14, -63), (92, 14, -63.5), (103, 15, -64)], 'two', 'walk', 'Optional east branch to the Plate Beds; dead end.'),
 ('R05', 'N04', 'CP01', [(78, 14, -63), (78, 30, -63), (70, 30, -63)], 'two', 'walk', 'Corridor north, the chapel niche on its west side.'),
 ('R06', 'CP01', 'N06', [(70, 30, -63), (78, 30, -63), (78, 40, -63)], 'two', 'walk', 'Corridor north to the platter hinge.'),
 ('R07', 'N06', 'N07', [(78, 40, -63), (78, 54, -69), (68, 59, -69)], 'two', 'VT01', 'Tilting Platter: lowers under the doll in 3 s; rises with the doll aboard in 4 s after a kick on the pawl.'),
 ('R08', 'N07', 'N08', [(68, 59, -69), (68, 59, -76)], 'one', 'VT02', 'Shatter a crazed panel and drop 7 into the Undercroft (hurts; 3-8 band).'),
 ('R09', 'N08', 'N07', [(78, 62, -76), (78, 62, -69)], 'two', 'VT03', 'Hoist Basket: counterweighted basket through a hatch, 7 up in 5 s; callable from both ends.'),
 ('R10', 'N08', 'S01', [(70, 57, -76), (55, 57, -76)], 'two', 'walk', 'Shatter the crazed west wall; reliquary.'),
 ('R11', 'N07', 'N09', [(68, 59, -69), (56, 58, -69.5), (46, 58, -70)], 'two', 'walk', 'West out of the gallery to the Fracture.'),
 ('R12', 'N09', 'N10', [(46, 58, -70), (44, 58, -70.5), (32, 58, -70.5), (27, 58, -71)], 'two', 'bridge', 'Settling Bridge, 12 long, 2.5 wide; tilts 10 degrees for 3 s every 14 s (H02).'),
 ('R13', 'N10', 'CP02', [(27, 58, -71), (20, 62, -71), (13, 63, -71)], 'two', 'walk', "Kint's Workshop door."),
 ('R14', 'N10', 'N11', [(27, 58, -71), (26, 70, -71.5), (30, 74, -72)], 'two', 'walk', 'North along the west lip to the drawbridge control.'),
 ('R15', 'N11', 'N12', [(30, 74, -72), (46, 74, -72)], 'two', 'shortcut', 'Plate drawbridge, 8 span, raised; lowered from N11 only. Then two-way.'),
 ('R16', 'N12', 'N07', [(46, 74, -72), (58, 74, -71), (60, 66, -69.5), (68, 59, -69)], 'two', 'walk', 'East landing back to the gallery north door.'),
 ('R17', 'N11', 'N13', [(30, 74, -72), (26, 78, -72.5), (26, 89, -73), (38, 89, -73)], 'two', 'walk', 'North to the Joining Room veil.'),
 ('R18', 'N13', 'N14', [(38, 89, -73), (42, 88, -74), (54, 88, -74)], 'veil', 'veil', 'Thread Veil; closes behind the doll until the Twins die.'),
 ('R19', 'N14', 'N15', [(54, 88, -74), (66, 86, -74), (75, 88, -74), (75, 98, -80), (74, 100, -80)], 'one', 'VT04', 'Glaze Chute: glazed slide 10 long, 6 down, 2 s; shard-cushion landing. Opens when the Twins die.'),
 ('R20', 'N15', 'N14', [(70, 94, -80), (70, 92, -74), (66, 86, -74)], 'two', 'VT05', 'Staple Climb: brass mending staples across a cliff crack, rungs 0.25 apart, 6 up.'),
 ('R21', 'N15', 'N16', [(74, 100, -80), (74, 112, -80.5), (76, 120, -81)], 'two', 'walk', 'P1 north into the Ringing Gallery.'),
 ('R22', 'N16', 'S02', [(76, 120, -81), (60, 120, -81)], 'two', 'walk', 'Strike the singing geode three times: it splits open.'),
 ('R23', 'N16', 'N17', [(76, 120, -81), (76, 130, -81.5), (76, 138, -82)], 'two', 'walk', 'North to the fork.'),
 ('R24', 'N17', 'N18', [(76, 138, -82), (60, 138, -82), (46, 139, -82)], 'two', 'walk', 'West: hound howls carry from this lane (cue at the fork).'),
 ('R25', 'N18', 'N20', [(46, 139, -82), (46, 160, -85), (56, 162, -85.5), (65, 166, -86)], 'one', 'VT06', 'Scree Sled: ride a loose plate down 21 of scree (3 down) in 4 s. Walking back up is slow and loud (R25b).'),
 ('R25b', 'N20', 'N18', [(65, 166, -86), (56, 162, -85.5), (46, 160, -85), (46, 139, -82)], 'one', 'walk', 'Walk back up the scree at 2 u/s; every step is loud (H03b).'),
 ('R26', 'N17', 'N19', [(76, 138, -82), (92, 138, -82), (104, 141, -82)], 'two', 'walk', 'East: lamp-glint and the smell of lacquer.'),
 ('R27', 'N19', 'N20', [(104, 141, -82), (108, 146, -82), (108, 158, -86), (104, 164, -86), (90, 166, -86), (65, 166, -86)], 'two', 'VT07', 'Drawer Steps: 12 slabs slide out of the cliff when the gallery lever is pulled; each 0.33 lower, 1.0 deep.'),
 ('R28', 'N20', 'CP03', [(65, 166, -86), (56, 170, -86), (47, 171, -86)], 'two', 'walk', 'The Last Mend.'),
 ('R29', 'CP03', 'N18', [(47, 171, -86), (46, 164, -85.5), (46, 160, -85)], 'two', 'shortcut', 'Cracked geode panel, shattered from the CP03 side only; joins the scree foot.'),
 ('R30', 'N20', 'N21', [(65, 166, -86), (64, 174, -87)], 'two', 'walk', 'To the Throat veil.'),
 ('R31', 'N21', 'N22', [(64, 174, -87), (64, 178, -88), (66, 186, -88)], 'veil', 'veil', 'Thread Veil; closes behind until the Saint dies.'),
 ('R32', 'N22', 'N23', [(66, 186, -88), (66, 199, -88)], 'gate', 'walk', 'The lift gate is sealed with a gold seam; it breaks when the Saint dies.'),
 ('R33', 'N23', 'N24', [(66, 199, -88), (66, 199, 0)], 'two', 'VT08', 'Reliquary Lift: car 4 x 4, rise 88 at 2 u/s (44 s); counterweight of mended platters.'),
]

ROOMS = {  # slice: [(x0, y0, x1, y1, z, label or '', level)]
 'S1': [(4, 4, 20, 20, -60, 'Shard Fall', 'main'), (20, 10, 32, 14, -60, '', 'main'), (32, 6, 46, 18, -61, 'Craze Gallery', 'main'),
        (46, 10, 50, 14, -61, '', 'main'), (50, 4, 66, 20, -62, 'Listening Hall', 'main'), (66, 10, 72, 14, -62, '', 'main'),
        (72, 8, 84, 20, -63, '', 'main'), (84, 12, 92, 16, -63, '', 'main'), (92, 4, 114, 26, -64, 'Plate Beds', 'main'),
        (76, 20, 80, 40, -63, '', 'main'), (62, 26, 76, 34, -63, '', 'main'), (54, 52, 84, 66, -69, 'Gallery of Saints', 'main'),
        (46, 56, 54, 60, -70, '', 'main'), (22, 52, 32, 64, -71, '', 'main'), (6, 56, 20, 70, -71, '', 'main'),
        (24, 64, 28, 89, -72, '', 'main'), (28, 72, 34, 76, -72, '', 'main'), (46, 72, 58, 76, -72, '', 'main'), (56, 66, 60, 76, -71, '', 'main'),
        (28, 87, 42, 91, -73, '', 'main'), (42, 80, 66, 96, -74, 'Joining Room', 'main'), (66, 84, 78, 92, -74, '', 'main'),
        (66, 92, 80, 100, -80, '', 'main'),
        (58, 50, 84, 64, -76, 'Undercroft', 'lower'), (50, 54, 58, 60, -76, '', 'lower')],
 'S2': [(72, 100, 76, 112, -80, '', 'main'), (64, 112, 88, 128, -81, 'Ringing Gallery', 'main'), (56, 116, 64, 124, -81, '', 'main'),
        (74, 128, 78, 134, -81.5, '', 'main'), (68, 134, 84, 142, -82, 'Fork', 'main'), (46, 136, 68, 140, -82, '', 'main'),
        (38, 144, 44, 156, -84, 'kennels', 'main'), (44, 160, 58, 164, -85.5, '', 'main'), (84, 136, 96, 140, -82, '', 'main'),
        (96, 136, 112, 146, -82, 'Lacquer Works', 'main'), (96, 158, 116, 170, -86, '', 'main'), (72, 164, 96, 168, -86, '', 'main'),
        (58, 160, 72, 172, -86, '', 'main'), (40, 166, 54, 178, -86, 'Last Mend', 'main'), (54, 168, 58, 172, -86, '', 'main'),
        (62, 172, 66, 176, -87, '', 'main'), (54, 176, 78, 196, -88, 'The Throat', 'main'), (62, 196, 70, 202, -88, '', 'main')]}

SPECIAL = {  # drawn features: (kind, geometry, label, colour)
 'S1': [('band', (32, 30, 44, 70), 'H05 The Fracture  floor -120', '#dcd3e6'), ('band', (35, 70, 41, 80), '', '#dcd3e6'),
        ('deck', (32, 57, 44, 59.5), 'R12 Settling Bridge', '#c9b48f'), ('deck', (34, 72.5, 42, 75.5), 'R15 drawbridge (raised)', '#c9b48f'),
        ('craze', (36, 10, 40, 14), 'H01a', None), ('craze', (64, 55, 72, 62), 'H01b', None), ('scree', (54, 6, 58, 16), 'H03a scree', None),
        ('ramp', (75.5, 40, 80.5, 54), 'VT01 Tilting Platter', '#d8c7a8'), ('ramp', (73.5, 88, 76.5, 98), 'VT04 Glaze Chute', '#cfe0e6'),
        ('ladder', (70, 92), 'VT05 staples', None), ('ladder', (78, 62), 'VT03 basket', None)],
 'S2': [('craze', (84, 114, 88, 126), 'H01c fault', None), ('scree', (44, 140, 48, 160), 'VT06 Scree Sled', None),
        ('ramp', (106, 146, 110, 158), 'VT07 Drawer Steps', '#d8c7a8'), ('pool', (100, 159, 112, 165), 'T03 lacquer', '#e8d49a'),
        ('spikes', (44, 150, 48, 156), 'H04', None), ('shaft', (63, 196, 69, 202), 'VT08 lift', None), ('pillar', (60, 182), '', None),
        ('pillar', (72, 182), '', None), ('pillar', (66, 190), '', None), ('geode', (64, 120), '', None)]}

# Natural room shapes read back from the reference art (tools/breakdown/*_plan.py). The plan still rules: each shape keeps its
# room's envelope, floor, roof, sky and exits, and lists where the art disagreed.
_SP = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'paper', 'shapes.json')
SHAPES = json.load(open(_SP)) if os.path.exists(_SP) else {}

MARKS = {  # (id, x, y, colour)
 'S1': [('E01', 64, 13, RED), ('E02', 104, 20, RED), ('E03', 60, 57, RED), ('E04', 82, 64, RED), ('E06', 54, 84.6, RED),
        ('T01', 61, 16.6, RED), ('H02', 38, 61, BLUE), ('Kint (NPC)', 13, 59.6, GREEN)],
 'S2': [('E07', 82, 124, RED), ('E08', 41, 150, RED), ('E09', 100, 142, RED), ('E10', 66, 186, RED), ('T02', 96, 166, RED),
        ('H03b', 50.5, 147, BLUE)]}

SECTIONS = {  # straight cuts drawn on plan: label, (x0, y0) -> (x1, y1)
 'S1': [('B', (20, 58), (56, 58)), ('C', (78, 36), (78, 68))],
 'S2': [('E', (66, 172), (66, 206))]}

VIEWS = [('V01', 'S1', (46, 58), (40, 88), 'Glimpse: the raised drawbridge and the Joining Room veil'),
         ('V02', 'S2', (66, 171), (66, 194), 'Geode window: the Saint kneeling at the lift'),
         ('V03', 'S2', (66, 202), (66, 214), 'The doors open north: the green world')]


# ---------------------------------------------------------------- drawing helpers
def card(fig, x, y, w, h, title, sub):
    fig.patches.append(FancyBboxPatch((x, y), w, h, boxstyle='round,pad=0,rounding_size=0.008', transform=fig.transFigure,
                                      fc=CARD, ec='none', zorder=-5))
    fig.text(x + 0.012, y + h - 0.022, title, fontsize=19, fontweight='bold', color=INK, family=SANS, va='top')
    fig.text(x + 0.012, y + h - 0.047, sub, fontsize=12.5, color=MUTE, family=SANS, va='top')
    ax = fig.add_axes([x + 0.03, y + 0.03, w - 0.045, h - 0.095]); ax.set_zorder(2)
    return ax


def gridded(ax, xr, yr, step=10, equal=True, xl='', yl=''):
    ax.set_facecolor(CARD); ax.set_xlim(*xr); ax.set_ylim(*yr)
    if equal: ax.set_aspect('equal', adjustable='box')
    for s in ax.spines.values(): s.set_visible(False)
    import numpy as np
    ax.set_xticks(np.arange(xr[0] - xr[0] % step + (step if xr[0] % step else 0), xr[1] + .01, step))
    ax.set_yticks(np.arange(yr[0] - yr[0] % step + (step if yr[0] % step else 0), yr[1] + .01, step))
    ax.tick_params(colors=MUTE, labelsize=10, length=0)
    ax.grid(True, color=GRID, lw=.8, zorder=0)
    if xl: ax.set_xlabel(xl, color=MUTE, fontsize=10)
    if yl: ax.set_ylabel(yl, color=MUTE, fontsize=10)


def lbl(ax, x, y, t, c=INK, s=11, w='bold', ha='center', va='center', bg=True):
    ax.text(x, y, t, fontsize=s, fontweight=w, color=c, ha=ha, va=va, family=SANS, zorder=9, clip_on=True,
            bbox=dict(fc=CARD, ec='none', pad=1.2, alpha=.9) if bg else None)


def node(ax, x, y, c, label, dx=0, dy=2.4, s=11):
    ax.add_patch(Circle((x, y), .9, fc='white', ec=c, lw=2.2, zorder=8))
    if label: lbl(ax, x + dx, y + dy, label, c, s)


def pt(ax, x, y, c, label, dy=2.2, s=9.5):
    ax.plot([x], [y], 'o', ms=10, mfc='white', mec=c, mew=2, zorder=8)
    if label: lbl(ax, x, y + dy, label, c, s)


def route_line(ax, pts, c, lw=3.2, ls='-', z=6):
    ax.plot([p[0] for p in pts], [p[1] for p in pts], color=c, lw=lw, ls=ls, solid_capstyle='round', zorder=z)


def draw_shape(ax, sh, detail=False):
    """A natural room: the plan envelope (dashed), the natural floor outline, and its raised and cut features."""
    x0, y0, x1, y1 = sh['envelope']
    ax.add_patch(Polygon(sh['outline'], closed=True, fc=ROOMF, ec=ROOME, lw=1.1, zorder=2))
    ax.add_patch(Rectangle((x0, y0), x1 - x0, y1 - y0, fc='none', ec=MUTE, lw=.8, ls=(0, (2, 3)), zorder=2.2))
    for f in sh['features']:
        k = f['kind']
        if k == 'heap':
            for r, h in f['terraces']: ax.add_patch(Circle(f['centre'], r, fc='none', ec=BROWN, lw=.9, zorder=3.2))
            if detail: lbl(ax, f['centre'][0], f['centre'][1] - 2.8, 'heap +1.2', BROWN, 8.5)
        elif k == 'bench':
            (ax_, ay), (bx, by) = f['from'], f['to']; d = f['depth']
            ax.add_patch(Polygon([(ax_, ay), (bx, ay), (bx, by), (bx - d, by), (bx - d, ay - d), (ax_, ay - d)], closed=True,
                                 fc='#e6d9c4', ec=BROWN, lw=.9, hatch='\\\\', zorder=3.1))
            if detail: lbl(ax, (ax_ + bx) / 2 - 1, ay - d / 2, 'bench +0.5', BROWN, 8.5)
        elif k == 'lip':
            (a, b), (c, d) = f['at']; ax.add_patch(Rectangle((a, b), c - a, d - b, fc='#e6d9c4', ec=BROWN, lw=.8, zorder=3.1))
        elif k == 'sky':
            a, b, c, d = f['core']; r = f['rim']
            ax.add_patch(Rectangle((a - r, b - r), c - a + 2 * r, d - b + 2 * r, fc='none', ec=BLUE, lw=.8, ls=':', zorder=3.3))
            ax.add_patch(Rectangle((a, b), c - a, d - b, fc='none', ec=BLUE, lw=1.2, ls='--', zorder=3.3))
            if detail: lbl(ax, (a + c) / 2, d + 1.2, 'sky 4 x 4 (rim 0.5)', BLUE, 8.5)
        elif k in ('alcove', 'outcrop') and detail:
            lbl(ax, sum(f['x']) / 2, sh['envelope'][1] + (-1.2 if k == 'alcove' else 3.2), f"{k} {f.get('depth', f.get('into_room'))}", BROWN, 8.5)
    if detail:
        for m in sh['marks']:
            ax.plot(*m['at'], marker='o' if m['kind'] != 'candle' else '^', ms=5, color=GOLD if m['kind'] in ('candle', 'fungus') else MUTE, zorder=7)


def draw_plan(ax, s, level, xr, yr):
    gridded(ax, xr, yr)
    for x0, y0, x1, y1, z, name, lv in ROOMS[s]:
        if lv == level and name in SHAPES:
            draw_shape(ax, SHAPES[name])
            if name: lbl(ax, (x0 + x1) / 2, y1 - 1.6, name, MUTE, 9.5, 'normal', bg=False)
        elif lv == level:
            ax.add_patch(Rectangle((x0, y0), x1 - x0, y1 - y0, fc=ROOMF, ec=ROOME, lw=1.1, zorder=2))
            if name: lbl(ax, (x0 + x1) / 2, y1 - 1.6, name, MUTE, 9.5, 'normal', bg=False)
        elif level == 'main' and lv == 'lower':
            ax.add_patch(Rectangle((x0, y0), x1 - x0, y1 - y0, fc='none', ec=TEAL, lw=1, ls=(0, (4, 3)), zorder=3))
    for kind, g, name, col in SPECIAL[s]:
        if kind == 'band':
            ax.add_patch(Rectangle((g[0], g[1]), g[2] - g[0], g[3] - g[1], fc=col, ec='#8f7fae', lw=1, hatch='///', zorder=1.5))
            if name: lbl(ax, (g[0] + g[2]) / 2, g[1] + 3, name, PURP, 10)
        elif kind in ('deck', 'ramp', 'pool'):
            if level != 'main': continue
            ax.add_patch(Rectangle((g[0], g[1]), g[2] - g[0], g[3] - g[1], fc=col, ec=BROWN, lw=1.2, zorder=4))
        elif kind == 'craze' and level == 'main':
            ax.add_patch(Rectangle((g[0], g[1]), g[2] - g[0], g[3] - g[1], fc='#f3ead6', ec=GOLD, lw=1.4, hatch='x', zorder=3.5))
            lbl(ax, (g[0] + g[2]) / 2, g[1] - 1.6, name, GOLD, 9.5)
        elif kind == 'scree' and level == 'main':
            ax.add_patch(Rectangle((g[0], g[1]), g[2] - g[0], g[3] - g[1], fc='#efe7dc', ec=MUTE, lw=1, hatch='..', zorder=3.5))
        elif kind == 'spikes' and level == 'main':
            ax.add_patch(Rectangle((g[0], g[1]), g[2] - g[0], g[3] - g[1], fc='none', ec=BLUE, lw=1.3, ls=':', zorder=5))
        elif kind == 'shaft':
            ax.add_patch(Rectangle((g[0], g[1]), g[2] - g[0], g[3] - g[1], fc='white', ec=INK, lw=1.4, zorder=4))
            ax.plot([g[0], g[2]], [g[1], g[3]], color=INK, lw=.8, zorder=4); ax.plot([g[0], g[2]], [g[3], g[1]], color=INK, lw=.8, zorder=4)
            ax.add_patch(Rectangle((60, 194), 12, 12, fc='none', ec=MUTE, lw=1, ls=(0, (2, 2)), zorder=4))
            lbl(ax, 66, 209.5, 'Lift house above, z 0 (N24)', MUTE, 9.5, 'normal')
        elif kind == 'pillar':
            ax.add_patch(Rectangle((g[0] - 1, g[1] - 1), 2, 2, fc='#cbb8e0', ec=PURP, lw=1.2, zorder=4))
        elif kind == 'geode':
            ax.add_patch(Circle(g, 1.3, fc='#cbb8e0', ec=PURP, lw=1.2, zorder=4))
        elif kind == 'ladder' and level == 'main':
            x, y = g
            for d in (-.7, .7): ax.plot([x + d, x + d], [y - 2, y + 2], color=INK, lw=1.4, zorder=6)
            for k in range(5): ax.plot([x - .7, x + .7], [y - 2 + k, y - 2 + k], color=INK, lw=1, zorder=6)
    # routes
    for rid, a, b, pts, d, kind, note in LINKS:
        if NODES[a][3] != s and NODES[b][3] != s: continue
        la, lb = NODES[a][4], NODES[b][4]
        if level == 'lower' and not (la == 'lower' or lb == 'lower'): continue
        if level == 'main' and la == 'lower' and lb == 'lower': continue
        c = TEAL if (la == 'lower' and lb == 'lower') else BROWN
        ls = (0, (5, 3)) if kind == 'shortcut' else (0, (1.5, 2)) if rid == 'R25b' else '-'
        if kind in ('VT02', 'VT03') and level == 'main': c, ls = TEAL, (0, (3, 2))
        if rid == 'R25b': continue
        route_line(ax, pts, PURP if kind == 'shortcut' else c, 3.0 if kind != 'shortcut' else 2.4, ls)
        if d == 'one':
            p, q = pts[-2], pts[-1]
            ax.annotate('', xy=(q[0], q[1]), xytext=((p[0] + q[0]) / 2, (p[1] + q[1]) / 2),
                        arrowprops=dict(arrowstyle='-|>', color=c, lw=2, mutation_scale=18), zorder=7)
        mid = pts[len(pts) // 2] if len(pts) > 2 else ((pts[0][0] + pts[1][0]) / 2, (pts[0][1] + pts[1][1]) / 2)
        if level == 'main' or (la == 'lower' and lb == 'lower'):
            lbl(ax, mid[0] + 1.5, mid[1] + 1.5, rid, PURP if kind == 'shortcut' else c, 9.5, 'normal')
    for nid, (x, y, z, sl, lv, name) in NODES.items():
        if sl != s or (lv != level and not (level == 'main' and lv == 'top')): continue
        c = TEAL if lv == 'lower' else GREEN if nid.startswith('CP') else PURP if nid.startswith('S0') else BROWN
        node(ax, x, y, c, nid)
    for mid_, x, y, c in MARKS[s]:
        if level == 'main': lbl(ax, x, y, mid_, c, 10)
    for k, (x0, y0), (x1, y1) in SECTIONS[s]:
        if level != 'main': continue
        ax.plot([x0, x1], [y0, y1], color=MUTE, lw=1, ls=(0, (4, 3)), zorder=5)
        lbl(ax, x0 - 1.5 if x0 != x1 else x0 - 2.5, y0 - (0 if y0 == y1 else 1.5), k, MUTE, 11)
        lbl(ax, x1 + 1.5 if x0 != x1 else x1 - 2.5, y1 + (0 if y0 == y1 else 1.5), k + '′', MUTE, 11)
    for vid, sl, a, b, t in VIEWS:
        if sl == s and level == 'main' and vid != 'V03':
            ax.plot([a[0], b[0]], [a[1], b[1]], color=BLUE, lw=1.2, ls=(0, (4, 3)), zorder=5)
            lbl(ax, (a[0] + b[0]) / 2 + 2.5, (a[1] + b[1]) / 2, vid, BLUE, 9.5)


def section(ax, xs, zs, xr, zr, xl, fill_to=None, c=TEAL):
    gridded(ax, xr, zr, step=5 if xr[1] - xr[0] < 60 else 10 if xr[1] - xr[0] < 160 else 30, equal=False, xl=xl, yl='Elevation z (u)')
    ax.fill_between(xs, zs, fill_to if fill_to is not None else zr[0], color=MASS, zorder=1)
    ax.plot(xs, zs, color=c, lw=2.6, zorder=6)


def legend(fig, x, y, rows, notes):
    fig.text(x, y, 'Reading the drawing', fontsize=19, fontweight='bold', color=INK, family=SANS, va='top')
    yy = y - 0.032
    for a, b, c in rows:
        fig.text(x, yy, a, fontsize=13.5, color=c, family=SANS, va='top'); fig.text(x + 0.11, yy, b, fontsize=13.5, color=c, family=SANS, va='top'); yy -= 0.021
    yy -= 0.012
    for n in notes:
        fig.text(x, yy, n, fontsize=12.5, color=MUTE, family=SANS, va='top'); yy -= 0.019


def header(fig, title, sub):
    fig.patch.set_facecolor(BG)
    fig.text(.02, .985, title, fontsize=40, family=SERIF, color=INK, va='top')
    fig.text(.021, .948, sub, fontsize=14.5, fontweight='bold', color=MUTE, family=SANS, va='top')
    fig.text(.98, .978, 'Draft geometry  r1', fontsize=13, color=MUTE, family=SANS, ha='right', va='top')


# ---------------------------------------------------------------- sheet 1: S1
def sheet1():
    fig = plt.figure(figsize=(24, 24), dpi=100)
    header(fig, 'The Mended Deep, S1: The Shard Galleries', 'PAPER LEVEL DESIGN  /  COORDINATED PLANS AND SECTIONS  /  ORIGINAL GAME MAP')
    ax = card(fig, .02, .40, .60, .53, 'Plan, main level   z -60 to -80', 'Grid 5 u (10 u labelled)  •  North is up  •  Origin SW corner  •  Dashed teal = Undercroft below')
    draw_plan(ax, 'S1', 'main', (0, 118), (0, 102))
    lbl(ax, 74, 101, 'P1 to S2', BROWN, 10)
    ax2 = card(fig, .64, .64, .34, .29, 'Lower plan   z -76 (Undercroft)', 'Same grid and origin  •  Reached only by VT02 drop')
    draw_plan(ax2, 'S1', 'lower', (46, 88), (46, 68))
    lbl(ax2, 68, 62.5, 'gallery floor above at -69', MUTE, 9.5, 'normal')
    lbl(ax2, 80, 60, 'VT03 basket up', TEAL, 9.5)
    ax2.annotate('', xy=(68, 57), xytext=(68, 60.5), arrowprops=dict(arrowstyle='-|>', color=TEAL, lw=1.8))
    lbl(ax2, 64, 61, 'VT02 lands', TEAL, 9.5)
    # Section A-A': developed route profile along the critical path
    axA = card(fig, .64, .40, .34, .22, 'A–A′  Developed route profile, N01 to P1', 'Distance along the path (u)  •  Elevation z (u)  •  Vertical scale exaggerated')
    path = ['R01', 'R02', 'R03', 'R05', 'R06', 'R07', 'R11', 'R12', 'R14', 'R17', 'R18', 'R19']
    xs, zs, d, marks = [], [], 0.0, []
    for rid in path:
        pts = next(l for l in LINKS if l[0] == rid)[3]
        for i, p in enumerate(pts):
            if i: d += ((p[0] - pts[i - 1][0]) ** 2 + (p[1] - pts[i - 1][1]) ** 2) ** .5
            if not xs or i: xs.append(d); zs.append(p[2])
        marks.append((rid, d))
    # craze pocket dip on R02 (2 down, 4 long)
    section(axA, xs, zs, (0, max(xs) + 4), (-84, -56), 'Distance along the critical path (u)')
    pd = {'N01': 0}
    acc = 0
    for rid, dd in marks:
        b = next(l for l in LINKS if l[0] == rid)[2]; pd[b] = dd
    for i, n in enumerate(['N01', 'N04', 'N06', 'N07', 'N09', 'N10', 'N13', 'N14', 'N15']):
        dd, z = pd[n], NODES[n][2]; pt(axA, dd, z, TEAL, f'{n} {z:g}', dy=2.4 if i % 2 == 0 else -2.6, s=9)
    for t, dd, z in (('VT01 platter 6 down / 14', pd['N06'] + 7, -70.5), ('R12 bridge', pd['N09'] + 8, -73.5), ('VT04 chute 6 down', pd['N14'] + 22, -82)):
        lbl(axA, dd, z, t, BROWN, 9)
    # Section B-B': the Settling Bridge across the Fracture, y = 58
    axB = card(fig, .02, .03, .47, .35, 'B–B′  The Settling Bridge (y = 58, looking north)', 'Horizontal x (u)  •  Elevation z (u)  •  Vertical scale 1:1 above -90, break below')
    gridded(axB, (18, 58), (-96, -60), step=5, equal=False, xl='x (u)', yl='z (u)')
    axB.fill_between([18, 32, 32], [-71, -71, -71], -96, color=MASS, zorder=1)
    axB.fill_between([44, 44, 58], [-70, -70, -70], -96, color=MASS, zorder=1)
    axB.add_patch(Polygon([(32, -71), (32, -96), (34, -96), (33.5, -80)], fc=MASS, ec='none'))
    axB.plot([18, 32], [-71, -71], color=BROWN, lw=2.6); axB.plot([44, 58], [-70, -70], color=BROWN, lw=2.6)
    axB.add_patch(Rectangle((32, -71), 12, .5, fc='#c9b48f', ec=BROWN, lw=1.4, zorder=6))
    import math
    t = math.tan(math.radians(10)) * 12
    axB.plot([32, 44], [-70.5 - t / 2, -70.5 + t / 2], color=BROWN, lw=1.4, ls=(0, (4, 3)), zorder=6)
    lbl(axB, 38, -67.5, 'Deck -70.5, 12 long, 2.5 wide (plates interlocked)', BROWN, 10)
    lbl(axB, 38, -74.5, 'Settle: tilts 10 degrees for 3 s every 14 s (dashed)', BLUE, 10)
    lbl(axB, 38, -88, 'H05 Fracture: open to -120 (fall kills)', PURP, 10.5)
    axB.plot([33, 43], [-95, -95], color=PURP, lw=1, ls=(0, (2, 2)))
    for n in ('N10', 'N09'):
        x, z = NODES[n][0], NODES[n][2]; pt(axB, x, z, BROWN, f'{n} {z:g}', dy=2)
    lbl(axB, 25, -64, 'west lip -71', MUTE, 9.5, 'normal'); lbl(axB, 51, -64, 'east lip -70', MUTE, 9.5, 'normal')
    # Section C-C': platter, gallery and Undercroft, x = 78
    axC = card(fig, .51, .03, .23, .35, 'C–C′  Platter and Undercroft (x = 78)', 'Horizontal y (u)  •  z (u)  •  1:1')
    gridded(axC, (36, 68), (-80, -58), step=5, equal=False, xl='y (u)', yl='z (u)')
    axC.fill_between([36, 40], [-63, -63], -80, color=MASS); axC.fill_between([52, 66], [-69, -69], -70, color=MASS)
    axC.fill_between([40, 50], [-70, -70], -80, color=MASS); axC.fill_between([50, 64], [-76, -76], -80, color=MASS)
    axC.fill_between([64, 68], [-62, -62], -80, color=MASS); axC.fill_between([50, 52], [-70, -70], -80, color=MASS)
    axC.plot([36, 40], [-63, -63], color=BROWN, lw=2.6); axC.plot([52, 66], [-69, -69], color=BROWN, lw=2.6); axC.plot([50, 64], [-76, -76], color=TEAL, lw=2.6)
    axC.plot([40, 54], [-63, -63], color=BROWN, lw=1.6, ls=(0, (4, 3)))
    axC.plot([40, 54], [-63, -69], color=BROWN, lw=3)
    lbl(axC, 49, -62, 'level (held, dashed)', MUTE, 9, 'normal'); lbl(axC, 49.5, -65.2, 'lowered 43%', BROWN, 9)
    axC.plot([62, 62], [-76, -69], color=TEAL, lw=2.4); axC.add_patch(Rectangle((61, -76), 2, .4, fc=TEAL))
    lbl(axC, 59.5, -72.5, 'VT03', TEAL, 9)
    lbl(axC, 57, -73, 'headroom 6', MUTE, 9, 'normal')
    pt(axC, 40, -63, BROWN, 'N06 hinge -63', dy=2); pt(axC, 57, -69, BROWN, 'N07 -69', dy=1.6); pt(axC, 56, -76, TEAL, 'N08 -76', dy=-1.8)
    legend(fig, .755, .35, [('Solid brown', 'Main route, S1', BROWN), ('Solid teal', 'Undercroft (lower)', TEAL),
                            ('Dash purple', 'R15 drawbridge shortcut', PURP), ('Dash blue', 'V01 glimpse', BLUE),
                            ('Gold cross-hatch', 'H01 crazed floor', GOLD), ('Violet hatch', 'H05 the Fracture', PURP),
                            ('Red / green', 'E T threats / CP refuges', RED)],
           ['No stairs. Height changes use VT01-VT05:', 'platter, crazed drop, hoist basket,', 'glaze chute, staple climb.',
            'Read with tables.md: nodes, links,', 'vertical travel, threats, ledger, traces.', 'Timing and camera are blockout tests.'])
    return fig


# ---------------------------------------------------------------- sheet 2: S2
def sheet2():
    fig = plt.figure(figsize=(24, 24), dpi=100)
    header(fig, 'The Mended Deep, S2: The Geode Throat', 'PAPER LEVEL DESIGN  /  COORDINATED PLANS AND SECTIONS  /  ORIGINAL GAME MAP')
    ax = card(fig, .02, .30, .50, .63, 'Plan   z -80 to -88, lift to z 0', 'Grid 5 u (10 u labelled)  •  North is up  •  Same origin as S1')
    draw_plan(ax, 'S2', 'main', (30, 120), (98, 212))
    lbl(ax, 74, 99.5, 'P1 from S1', BROWN, 10)
    # D-D': the fork, two developed profiles
    axD = card(fig, .54, .62, .44, .31, 'D–D′  The fork: two developed profiles, N17 to N20', 'Distance along each branch (u)  •  Elevation z (u)  •  Vertical scale exaggerated')
    gridded(axD, (0, 100), (-88, -80), step=10, equal=False, xl='Distance from N17 (u)', yl='z (u)')
    def prof(rids):
        xs, zs, d = [0], [-82], 0.0
        for rid in rids:
            pts = next(l for l in LINKS if l[0] == rid)[3]
            for i in range(1, len(pts)):
                d += ((pts[i][0] - pts[i - 1][0]) ** 2 + (pts[i][1] - pts[i - 1][1]) ** 2) ** .5; xs.append(d); zs.append(pts[i][2])
        return xs, zs
    w, e = prof(['R24', 'R25']), prof(['R26', 'R27'])
    axD.fill_between(e[0], e[1], -88, color=MASS, zorder=1)
    axD.plot(*w, color=BROWN, lw=2.6, zorder=6); axD.plot(*e, color=TEAL, lw=2.6, zorder=6)
    lbl(axD, 2, -86.4, f'Brown, west (Kennel Cut): {w[0][-1]:.0f} u, VT06 sled down 3, one-way; hounds, scree noise', BROWN, 10, ha='left')
    lbl(axD, 2, -87.3, f'Teal, east (Lacquer Works): {e[0][-1]:.0f} u, VT07 drawer steps down 4, two-way; press, lacquer', TEAL, 10, ha='left')
    pt(axD, 30, -82, BROWN, 'N18 -82', dy=.6); pt(axD, 29, -82, TEAL, '', dy=0); lbl(axD, 29, -81.2, 'N19 -82', TEAL, 9.5)
    pt(axD, w[0][-1], -86, BROWN, 'N20 -86', dy=.6); pt(axD, e[0][-1], -86, TEAL, 'N20 -86', dy=.6)
    # E-E': the Throat and the lift
    axE = card(fig, .54, .03, .44, .57, 'E–E′  The Throat and the Reliquary Lift (x = 66)', 'Horizontal y (u)  •  Elevation z (u)  •  1:1')
    gridded(axE, (168, 212), (-96, 8), step=10, equal=False, xl='y (u)', yl='z (u)')
    axE.fill_between([168, 172], [-86, -86], -96, color=MASS); axE.fill_between([172, 176], [-87, -87], -96, color=MASS)
    axE.fill_between([176, 196], [-88, -88], -96, color=MASS); axE.fill_between([196, 202], [-89.5, -89.5], -96, color=MASS)
    axE.fill_between([202, 212], [-88, -88], -96, color=MASS)
    for y0, y1 in ((194, 196), (202, 206)):
        axE.add_patch(Rectangle((y0, -88), y1 - y0, 88, fc=MASS, ec='none', zorder=1))
    axE.plot([168, 172, 172, 176, 196], [-86, -86, -87, -87, -88], color=BROWN, lw=2.6)
    axE.add_patch(Rectangle((176, -88), 20, 18, fc='none', ec=MUTE, lw=1, ls=(0, (3, 3))))
    lbl(axE, 186, -73, 'arena roof -74 (clear 14)', MUTE, 9, 'normal')
    for z, t, ls in ((-88, 'car at base -88 (start)', '-'), (0, 'car at top 0 (end)', (0, (4, 3)))):
        axE.add_patch(Rectangle((197, z), 4, 3, fc='#d8c7a8' if ls == '-' else 'none', ec=BROWN, lw=1.6, ls=ls, zorder=6))
        lbl(axE, 199, z + 4.2, t, BROWN, 9)
    axE.add_patch(Rectangle((201.2, -6), .8, 4, fc=INK, zorder=6)); axE.add_patch(Rectangle((201.2, -86), .8, 4, fc='none', ec=INK, ls=(0, (2, 2)), zorder=6))
    lbl(axE, 205.5, -40, 'counterweight\nplatters', INK, 9, 'normal')
    axE.plot([199, 199], [-88, 0], color=TEAL, lw=1.6, ls=(0, (6, 3)), zorder=5)
    axE.add_patch(Circle((199, 5.5), 1.3, fc='white', ec=INK, lw=1.4, zorder=7)); lbl(axE, 193.5, 6, 'sheave', INK, 9, 'normal')
    axE.add_patch(Rectangle((194, 0), 12, .8, fc=MASS, ec=ROOME, zorder=4)); axE.add_patch(Rectangle((194, 7), 12, .8, fc=MASS, ec=ROOME, zorder=4))
    lbl(axE, 200, 2.2, 'lift house floor 0, headroom 4', MUTE, 9, 'normal')
    axE.annotate('', xy=(211.5, 1.5), xytext=(206, 1.5), arrowprops=dict(arrowstyle='-|>', color=BLUE, lw=2))
    lbl(axE, 208.5, 4, 'V03 doors', BLUE, 9.5)
    lbl(axE, 199, -45, 'VT08\nrise 88\n2 u/s, 44 s\ngate latched\nwhile moving', TEAL, 10)
    lbl(axE, 199, -91.5, 'pit 1.5', MUTE, 9, 'normal')
    for n in ('N21', 'N22', 'N23'):
        y, z = NODES[n][1], NODES[n][2]; pt(axE, y, z, BROWN if n != 'N23' else TEAL, f'{n} {z:g}', dy=3)
    pt(axE, 199, 0, TEAL, '', dy=0); lbl(axE, 191.5, -3, 'N24 0', TEAL, 9.5)
    axE.plot([171, 194], [-84.6, -78], color=BLUE, lw=1.2, ls=(0, (4, 3))); lbl(axE, 181, -79.5, 'V02', BLUE, 9.5)
    legend(fig, .03, .285, [('Solid brown', 'Main route', BROWN), ('Solid teal', 'East branch and lift', TEAL),
                           ('Dash purple', 'R29 shattered-panel shortcut', PURP), ('Dash blue', 'V02, V03 views', BLUE),
                           ('Dotted', 'H04 geode spikes overhead', BLUE), ('Lilac squares', 'Ringing geode pillars', PURP),
                           ('Red / green', 'E T threats / CP refuge', RED)],
           ['No stairs: VT06 scree sled, VT07 drawer steps, VT08 lift.', 'Geodes ring when struck; blind enemies turn to the sound.',
            'Lift timing and camera are blockout tests.'])
    return fig


# ---------------------------------------------------------------- sheet 3: route graph
def sheet3():
    fig = plt.figure(figsize=(24, 24), dpi=100)
    header(fig, 'The Mended Deep: route graph and states', 'DIRECTED GRAPH  /  NODES AT PLAN POSITION  /  GATES, ONE-WAY MOVES AND SHORTCUTS')
    ax = card(fig, .02, .03, .50, .88, 'Directed route graph, both slices', 'Nodes sit at their plan x, y  •  Arrowheads = one-way  •  Labels name the verb  •  Lock icons = state gates')
    gridded(ax, (0, 120), (0, 212), step=10)
    ax.add_patch(Rectangle((0, 0), 120, 100, fc='#f3ece2', ec='none', zorder=0.5)); ax.add_patch(Rectangle((0, 100), 120, 112, fc='#eef0ee', ec='none', zorder=0.5))
    lbl(ax, 116, 3, 'S1 The Shard Galleries', MUTE, 12, ha='right'); lbl(ax, 116, 103, 'S2 The Geode Throat', MUTE, 12, ha='right')
    col = {'walk': BROWN, 'bridge': BROWN, 'veil': RED, 'gate': RED, 'shortcut': PURP}
    GP = {'N08': (88, 50), 'S01': (58, 47), 'N24': (74, 207), 'N09': (48, 54), 'N10': (24, 54)}
    gp = lambda n: GP.get(n, NODES[n][:2])
    for rid, a, b, pts, d, kind, note in LINKS:
        (x0, y0), (x1, y1) = gp(a), gp(b)
        c = col.get(kind, TEAL)
        off = .8 if rid in ('R25b', 'R20', 'R09') else 0
        style = '-|>' if d in ('one', 'veil', 'gate') else '<|-|>'
        ax.annotate('', xy=(x1 + off, y1 + off), xytext=(x0 + off, y0 + off),
                    arrowprops=dict(arrowstyle=style, color=c, lw=2.2 if kind != 'shortcut' else 2, ls='--' if kind in ('shortcut',) or rid == 'R25b' else '-',
                                    mutation_scale=18, shrinkA=9, shrinkB=9), zorder=5)
        mx, my = (x0 + x1) / 2 + off, (y0 + y1) / 2 + off
        t = rid + ('' if kind in ('walk', 'bridge') else ' ' + kind)
        if kind == 'veil': t = rid + ' veil'
        if kind == 'gate': t = rid + ' seam gate'
        lbl(ax, mx + 1.2, my, t, c, 10.5, 'normal')
    for nid, (x, y, z, sl, lv, name) in NODES.items():
        x, y = gp(nid)
        c = GREEN if nid.startswith('CP') else PURP if nid.startswith('S0') else TEAL if lv == 'lower' else BROWN
        ax.add_patch(Circle((x, y), 1.4, fc='white', ec=c, lw=2.4, zorder=8))
        lbl(ax, x, y - 3.2, f'{nid} {name}', c, 10.5)
    fig.patches.append(FancyBboxPatch((.54, .03), .44, .88, boxstyle='round,pad=0,rounding_size=0.008', transform=fig.transFigure, fc=CARD, ec='none', zorder=-5))
    fig.text(.552, .888, 'Route and state ledger, special links', fontsize=19, fontweight='bold', color=INK, family=SANS, va='top')
    fig.text(.552, .863, 'Verb and cost  \u2022  requires  \u2022  changes  \u2022  reset  \u2022  fallback', fontsize=12.5, color=MUTE, family=SANS, va='top')
    rows = [('R07 VT01 Tilting Platter', 'N06 \u2194 N07. Lowers under the doll in 3 s; rises 4 s after a kick on the pawl. Requires nothing. Returns level when empty. Fallback: none needed; an enemy aboard rides it too.'),
            ('R08 VT02 crazed drop', 'N07 \u2192 N08, one-way, 7 down (hurts). Requires a heavy attack on H01b. Panel stays broken. Fallback: R09.'),
            ('R09 VT03 Hoist Basket', 'N08 \u2194 N07, 7, 5 s. Call chain at both ends; parks at the top on reload. Never strands: callable from below.'),
            ('R12 Settling Bridge', 'N09 \u2194 N10. Tilts 10 degrees for 3 s every 14 s (H02). Mid-crossing: walk on, no roll; 6 u to either end. Cycle restarts on rest.'),
            ('R15 drawbridge', 'N11 \u2192 N12, then two-way. Lowered from N11 only (drawbridge). Persists through death and rest. Fallback: R12.'),
            ('R18 veil, the Twins', 'N13 \u2192 N14. Closes behind until twins_dead. Death: CP02, 62 u runback (R13 + R14 + R17), no trap.'),
            ('R19 VT04 Glaze Chute', 'N14 \u2192 N15, one-way slide 6 down in 2 s. Requires twins_dead. Fallback back up: R20.'),
            ('R20 VT05 Staple Climb', 'N15 \u2194 N14, 6, rungs 0.25. Requires twins_dead (the crack is sealed with gold until then).'),
            ('R25 VT06 Scree Sled', 'N18 \u2192 N20, one-way, 3 down in 4 s; loud (wakes E08). Fallback back: R25b, walk up scree at 2 u/s.'),
            ('R27 VT07 Drawer Steps', 'N19 \u2194 N20. Lever at N19 slides 12 slabs out (steps_out); they stay out. Fallback: west branch.'),
            ('R29 shattered panel', 'CP03 \u2192 N18, opened from CP03 only (panel_open), then two-way. Trip improved: CP03 back to the fork and S1.'),
            ('R31 veil, the Saint', 'N21 \u2192 N22. Closes behind until saint_dead. Death: CP03, 27 u runback (R28 + R30), no enemy, trap or drop.'),
            ('R32 + R33 VT08 lift', 'N22 \u2192 N23 \u2192 N24. The gold seam on the gate breaks when the Saint dies. Car parks at the base; gate latched while moving; 44 s.')]
    yy = .835
    import textwrap
    for h, b in rows:
        fig.text(.552, yy, h, fontsize=13, fontweight='bold', color=BROWN, family=SANS, va='top'); yy -= .018
        for line in textwrap.wrap(b, 78):
            fig.text(.552, yy, line, fontsize=12, color=INK, family=SANS, va='top'); yy -= .0165
        yy -= .008
    fig.text(.552, yy - .005, 'Verifier: verify_routes.py over ledger.json; result in tables.md.', fontsize=12, color=GREEN, family=SANS, va='top')
    notes = ['State flags: drawbridge (R15), twins_dead (R18, R19, R20), steps_out (R27), panel_open (R29), saint_dead (R31, R32, R33), bound pin cushion cp.',
             'Death returns the doll to the bound pin cushion (CP01, CP02, CP03; N01 before any). Bosses stay dead; ordinary enemies and traps reset.',
             'ledger.json encodes this graph for scripts/verify_routes.py (paper-level-design skill). Result in tables.md.']
    fig.text(.552, .06, 'Death returns the doll to the bound pin cushion (N01 before any). Bosses stay dead;', fontsize=12, color=MUTE, family=SANS)
    fig.text(.552, .044, 'ordinary enemies and traps reset; opened shortcuts, panels and slabs persist.', fontsize=12, color=MUTE, family=SANS)
    return fig


# ---------------------------------------------------------------- ledger for the route verifier
def ledger():
    E, R = [], []
    def e(i, a, b, when=None, set_=None, rec=False):
        r = {'id': i, 'from': a, 'to': b}
        if when: r['when'] = when
        if set_: r['set'] = set_
        (R if rec else E).append(r)
    for rid, a, b, pts, d, kind, note in LINKS:
        if kind == 'shortcut':
            flag = 'drawbridge' if rid == 'R15' else 'panel_open'
            e(rid, a, b, {flag: True}); e(rid + '_back', b, a, {flag: True})
            e(rid + '_open', a, a, {flag: False}, {flag: True})
        elif kind == 'veil':
            boss = 'twins_dead' if rid == 'R18' else 'saint_dead'
            e(rid, a, b); e(rid + '_back', b, a, {boss: True})
            e(rid + '_fight', b, b, {boss: False}, {boss: True})
        elif kind == 'gate':
            e(rid, a, b, {'saint_dead': True}); e(rid + '_back', b, a)
        elif rid in ('R19', 'R20'):
            e(rid, a, b, {'twins_dead': True})
        elif rid == 'R27':
            e(rid, a, b, {'steps_out': True}); e(rid + '_back', b, a, {'steps_out': True})
            e(rid + '_lever', a, a, {'steps_out': False}, {'steps_out': True})
        elif d == 'one':
            e(rid, a, b)
        else:
            e(rid, a, b); e(rid + '_back', b, a)
    for cp in ('CP01', 'CP02', 'CP03'):
        e(cp + '_rest', cp, cp, None, {'cp': cp})
    risky = [n for n in NODES if not n.startswith('CP')]
    for n in risky:
        for cp, loc in (('none', 'N01'), ('CP01', 'CP01'), ('CP02', 'CP02'), ('CP03', 'CP03')):
            e(f'death_{n}_{cp}', n, loc, {'cp': cp}, rec=True)
    return {'locations': list(NODES), 'variables': {'drawbridge': [False, True], 'twins_dead': [False, True], 'steps_out': [False, True],
            'panel_open': [False, True], 'saint_dead': [False, True], 'cp': ['none', 'CP01', 'CP02', 'CP03']},
            'starts': [{'location': 'N01', 'values': {'drawbridge': False, 'twins_dead': False, 'steps_out': False, 'panel_open': False,
                                                       'saint_dead': False, 'cp': 'none'}}],
            'edges': E, 'recovery_edges': R, 'goals': [{'location': 'N24', 'when': {'saint_dead': True}}]}


def tables():
    L = ['## Nodes (from tools/paper_map.py)', '', '| ID | slice | x | y | z | level | place |', '|---|---|---:|---:|---:|---|---|']
    for k, (x, y, z, s, lv, name) in NODES.items(): L.append(f'| {k} | {s} | {x} | {y} | {z:g} | {lv} | {name} |')
    L += ['', '## Links', '', '| ID | from | to | direction | verb | plan length (u) | rise (u) | construction |', '|---|---|---|---|---|---:|---:|---|']
    for rid, a, b, pts, d, kind, note in LINKS:
        ln = sum(((pts[i][0] - pts[i - 1][0]) ** 2 + (pts[i][1] - pts[i - 1][1]) ** 2) ** .5 for i in range(1, len(pts)))
        L.append(f'| {rid} | {a} | {b} | {d} | {kind} | {ln:.0f} | {pts[-1][2] - pts[0][2]:+g} | {note} |')
    return '\n'.join(L) + '\n'


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    figs = [('sheet_1_S1.png', sheet1()), ('sheet_2_S2.png', sheet2()), ('sheet_3_graph.png', sheet3())]
    with PdfPages(os.path.join(OUT, 'MendedDeep_paper_map.pdf')) as pdf:
        for name, f in figs:
            f.savefig(os.path.join(OUT, name), dpi=100, facecolor=BG); pdf.savefig(f, facecolor=BG); plt.close(f)
    json.dump(ledger(), open(os.path.join(OUT, 'ledger.json'), 'w'), indent=1)
    open(os.path.join(OUT, 'tables.md'), 'w').write(tables())
    print('written:', ', '.join(n for n, _ in figs), 'MendedDeep_paper_map.pdf ledger.json tables.md')
