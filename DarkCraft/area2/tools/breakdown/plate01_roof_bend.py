#!/usr/bin/env python3
"""Plate 01 (road steps 6-12): a wall piece back at true proportions, and the roof's rim bent down onto its top.

The kit's walls were stretched up to reach the roof: P01-N stood 1.94 times taller than its model (height scale over the mean of its
two plan scales), which smeared its strata. A wall at true proportions has a height scale at most 1.2 times its plan scale
(true_z_scale), so it is shorter than the roof's underside above it. The roof's rim is then bent down onto the wall's top, as the
painting's ceiling curves down into its walls (bend_roof).

The bend is an S-bend in the vertical plane across the wall. From a hinge line in front of the wall's face, going outward: an arc down
(radius R1) to the angle PHI, a straight run at PHI that reaches the wall's face at the drop Df, then an arc back to level (radius R2)
behind the face, inside the wall's body, and level outward from there. The roof's underside is the bent sheet: a point at distance w
outward from the hinge along the underside lands at arc length w along the S, and a point a height n above the underside (the
roof's thickness, its lumps) lands at n along the S's normal. So the underside keeps its length across the wall (its texture is not
stretched), and the roof's other surfaces move with it. Df puts the underside at the face TUCK below the wall's top, so the wall's top
ends inside the roof's shell. The hinge is where the S's horizontal run, less the part behind the face, puts it; with PHI 80 degrees the
cove's whole visible part stays within 1.5 m of the face, so the plan's room height (6 m once 1.5 m in from the wall line) is kept.

Along the wall the bend is full over the wall's own span (where the wall is the first thing met going outward from the room), and fades
to nothing over TAPER metres past each end (a smoothstep). Past an end, the bend follows the wall's face line extended or the neighbour's
face, whichever is farther out: a neighbour that stands in front of the wall's line hides the fade in its body; one that stands behind
it has the roof come down onto its own face, and onto its own top where that top is lower than the roof's underside there by more than
TUCK (else the fade would leave the roof hanging over it). Where that run onto the neighbour's top starts at the span's end (within NEXT
cells), the bend stays full along the run and fades past its end (P01-S's rim comes down along P01-SE's south back rim, x 15.2-19.7, at
full strength); a run that reaches the grid's end goes on past it (the grid is widened EXTEND m there, at most EXTEND_MAX, and the bend done
again). Past the end of that run the face line holds the run's own line (the neighbour's face over the run's last 0.5 m) where the line
there would step back in toward the room: a step across the columns shears the S and folds the roof (road step 7).

The fade is a smoothstep, or its square (which falls off faster from the full bend and slower to nothing): of the two, the one whose bend
folds fewer roof triangles (P01-N, step 6: the smoothstep, 32 against 80; P01-S, step 7: its square). Both bends are made and counted.

Where the roof's own outer edge stops short of the face line (P01-S's east end: the roof's south-east corner is cut back on a diagonal,
x 20.5-22.4, so past P01-SE's run there is no roof out to the face line), the S brings that edge down only as far as it has turned by
there, and the rest of the face's drop is a droop straight down, the skirt (road step 7). Each such edge point (a roof cell with no roof
outward of it or to either side, SKIRT_MARGIN to SKIRT_WINDOW in from the face line, where the bend is not faded out) carries the drop
it still needs and lends it to the roof around it through a smoothstep cone that falls to nothing SKIRT_ZONE away; a vertex droops by
the most any cone lends it. A maximum of cones is no steeper than its steepest cone (drop times 1.5 over SKIRT_ZONE: at most 1.14 here),
however the drop changes from one edge point to the next, so the droop runs smoothly along an edge that cuts across the wall's axis (a
drop per column of the grid would step there and fold the roof), and a droop straight down keeps every point's plan place, so it cannot
turn the roof's shell inside out.

Where the roof's outer edge runs past the face line but not far enough for the S (road step 8, P01-W: the roof's west edge is notched over
P01-W's north end, in to x 1.3 at y 15.3, and the S runs out of underside 0.3-0.5 m short of the face's drop), the roof would stop at or
above the wall's top. Over the wall's own span, each such edge point (behind the face line, with less underside from the hinge than the
R1 phi + L the S needs to reach the face, and ending less than half the tuck below the wall's top) carries the drop it still needs, and
lends it along the wall through a smoothstep that falls to nothing REACH_ALONG away; a column droops by the most any edge point lends it.
This reach droop is held across the S, from the hinge outward, so it adds no length to the S's steep run (a droop that changed across it
would stretch the run's underside by its slope), and falls to nothing REACH_RAMP in front of the hinge, where the ceiling only tilts. A
vertex droops by the larger of the skirt and the reach droop. P01-N's and P01-S's bends find no such edge point.

Behind the face line the S pulls the roof's rim in: the underside keeps its length through the S, so the rim ends up to 1.7 m short of
where it ended before the bend. Over P01-W, whose top runs 2-2.5 m back from its face to the kit's west edge, that left the back of the
wall's top with no roof over it (road step 8). So over the walls in COVER_WALLS, each roof vertex that the S pulled in and left behind the
face line (out of sight from the room: in the wall's body or over its top) goes back toward its own plan place before the bend, by the
share ss(u / span) of its pull-in, u being how far behind the face line the S put it. Only its distance outward changes: it keeps its
place along the wall and its height from the S, and it goes back by at most its pull-in, so it never passes its own place before the
bend. A vertex that the S pushed outward (the roof's upper surface where the S turns steeply) stays where the S put it. The span is, per
column, COVER_SHARE times how far behind the face line the S leaves the rim's end (so the end comes nearly all the way back), held to
COVER_SPAN and smoothed along the wall: a running minimum over COVER_ALONG either side (a short rim's span is not lengthened by its
neighbours') and then a Gaussian of COVER_ALONG (a span that stepped from column to column would shear the rim). P01-N's and P01-S's rims
are not let back out: their bends are as at steps 6 and 7.

The let-back is held inside the wall's back face (road step 8). Behind P01-W's face the rim runs inside the wall's body, below its top,
and letting it back out carried its end through the body's back face, outside the level: up to 0.2 m past it, 3.7-4.3 m up, along 4 m
of the wall. So a vertex let back that has wall at its height outward of where the S put it (a cell of the wall's 0.05 m height field
whose top is at least BACK_TOP above the vertex) goes back at most to BACK_IN short of the far edge of the outermost such cell: its room.
A let-back that would leave it less than BACK_SOFT of that room, or go past it, is pressed into the last BACK_SOFT before it (room less
BACK_SOFT e^(t - 1), t being the room it would leave, in BACK_SOFTs): it keeps its order with the vertices behind it, and none reaches
the back face. A vertex with no wall at its height outward of it is over the wall's top, and is not held.

The face line is held near the plan's wall line (road step 7, P01-S). The cove reaches 1.5 m in front of the face, so a face standing
more than IN_MAX in from the plan's wall line would bring the roof down over the open floor, where the plan keeps the room 6 m high.
Where the first part of the wall met stands IN_MAX to IN_FAR in from the line (an overhang, a ledge), the face is taken at the first part
of the wall over the band at IN_MAX in from the line or farther out. Where it stands farther in than IN_FAR, it is not the room's wall but a
part standing in the open floor (P01-S's east side wall, which road step 14 folds into the wall line), and the face line runs across it
from the faces on either side: the wall's own, or past an end of its span the face line there (so at P01-S's east end the roof comes
down along the side wall's top onto P01-SE, not over the open yard between them).

Everything is computed on height fields (CELL metres) in a frame where the wall faces the room's -y side (its outward direction is +y):
each piece's top (the highest surface over a cell centre), and the roof's underside (the lowest roof surface above 0.5 m), smoothed
(SMOOTH_UNDERSIDE) as the bend's reference. numpy, scipy and OpenCV (no Blender), so the same code runs in the kit builder
(plate01_tripo_kit.py, KIT_TRUE_WALLS) and outside it, on the exported GLBs:
    python3 plate01_roof_bend.py KIT_DIR P01-N OUT.json       (the bend that P01-N at true proportions would get, measured; no file changed)
"""
import json, math, os, sys
import numpy as np

LIMIT = 1.2            # the largest height-to-width stretch (road plan v3, steps 6-12)
CELL = 0.05            # height-field cell, m
TUCK = 0.30            # the roof's underside at the face sits this far below the wall's top
R1, R2, PHI = 1.2, 1.6, math.radians(80)   # the S: arc down, arc back (larger than the roof's thickness in the bend, up to 1.19 m, so it does not fold)
TAPER = 3.0            # the fade past each end of the wall's span, m
SMOOTH_UNDERSIDE = 0.6 # the reference underside: Gaussian sigma, m
SMOOTH_LINE = 0.6      # the face line and the wall top along the wall: Gaussian sigma, m (less turns roof triangles over where the line steps)
BAND = 0.6             # the wall's face is where it rises past its top less this (the face near the top, where the roof meets it)
IN_MAX = 1.25          # the face line at most this far in from the plan's wall line, m (the cove's 1.5 m less the 0.25 m the 80 deg run gains to 6 m)
IN_FAR = 2.0           # a first face farther in from the plan's wall line than this stands in the open floor: no face of the room's wall there, m
NEXT = 10              # past an end, a run onto the neighbour's top that starts within this many cells of the span's end carries the full bend on
EXTEND, EXTEND_MAX = 6.0, 12.0   # the grid widened past an end where that run reaches the grid's end, m; at most
FADES = ('smoothstep', 'smoothstep squared')   # the fade past the full bend: the one that folds fewer roof triangles is kept
SKIRT_ZONE = 2.0       # the skirt (a droop where the roof's edge stops short of the face line): its width in from the edge, m
SKIRT_WINDOW = 5.0     # the roof's edge is short of the face line from SKIRT_MARGIN to this far in from it, m
SKIRT_MARGIN = 0.05
REACH_RAMP = 2.0       # the reach droop (behind the face line, over the wall's span): its fall-off in front of the hinge, m
REACH_ALONG = 3.0      # and along the wall, m
COVER_WALLS = ('P01-W',)   # the walls whose rim is let back out behind the face line (road step 8)
COVER_SHARE = 1.2      # the span over which a vertex goes back: this times how far behind the face line the S leaves the rim's end
COVER_SPAN = (0.3, 0.8)  # held between these, m (and to the S's arc back in plan, R2 sin phi)
COVER_ALONG = 0.5      # and smoothed along the wall: a running minimum over this either side, then a Gaussian of this sigma, m
BACK_IN = 0.10         # the let-back held at least this far short of where the wall's body ends at the vertex's height, m
BACK_TOP = 0.05        # wall at a vertex's height: a cell of the wall's height field whose top is at least this above it, m
BACK_SOFT = 0.10       # a let-back that would come within this of its room, or pass it, is pressed into the last BACK_SOFT, m
OUTWARD = {'P01-N': (0.0, 1.0), 'P01-S': (0.0, -1.0), 'P01-W': (-1.0, 0.0), 'P01-E': (1.0, 0.0)}   # wall pieces with one wall: outward direction


def true_z_scale(scale_xyz, limit=LIMIT):
    """The height scale for a stretch of at most `limit`: limit times the mean plan scale, rounded down to the 3 decimals kit.json keeps
    (so the scorecard's height_to_width_scale, from those 3 decimals, is at most the limit)."""
    sx, sy, sz = scale_xyz; s_xy = math.sqrt(sx * sy)
    return min(sz, math.floor(limit * s_xy * 1000) / 1000)


def stretch(scale_xyz):
    sx, sy, sz = scale_xyz; return sz / math.sqrt(sx * sy)


# ------------------------------------------------------------------ the S
def curve(Df):
    """For a drop Df at the face: (phi, L, u_h): the S's angle, its straight run, and the hinge's distance in front of the face."""
    Df = np.asarray(Df, float); k1 = R1 * (1 - math.cos(PHI))
    phi = np.where(Df >= k1, PHI, np.arccos(np.clip(1 - Df / R1, -1, 1)))
    L = np.where(Df >= k1, (Df - k1) / math.sin(PHI), 0.0)
    return phi, L, R1 * np.sin(phi) + L * np.cos(phi)


def s_bend(w, n, phi, L, g=0.0):
    """w: distance outward from the hinge along the level underside; n: height above it; g: added to the height past the S (the
    underside's own rise or fall there, so the roof keeps its shape beyond the bend). -> (h, v): distance outward from the hinge and
    height relative to it. w <= 0 is unchanged. The underside (n = 0) keeps its length."""
    w, n, phi, L, g = np.broadcast_arrays(*(np.asarray(a, float) for a in (w, n, phi, L, g)))
    A1, A2 = R1 * phi, R2 * phi
    th = np.clip(w, 0, None) / R1
    h = (R1 + n) * np.sin(th); v = -R1 + (R1 + n) * np.cos(th)                       # arc down, centre below the underside
    h1, v1 = R1 * np.sin(phi), -R1 * (1 - np.cos(phi)); t2 = w - A1
    m = w > A1; h = np.where(m, h1 + t2 * np.cos(phi) + n * np.sin(phi), h); v = np.where(m, v1 - t2 * np.sin(phi) + n * np.cos(phi), v)
    h2, v2 = h1 + L * np.cos(phi), v1 - L * np.sin(phi); t3 = w - A1 - L; th3 = phi - t3 / R2
    cx, cz = h2 + R2 * np.sin(phi), v2 + R2 * np.cos(phi)                                     # arc back, centre above the underside
    m = w > A1 + L; h = np.where(m, cx - (R2 - n) * np.sin(th3), h); v = np.where(m, cz - (R2 - n) * np.cos(th3), v)
    t4 = w - A1 - L - A2; m = w > A1 + L + A2
    h = np.where(m, cx + t4, h); v = np.where(m, cz - R2 + n + g, v)                          # outward, as the underside ran there
    m = w <= 0; h = np.where(m, w, h); v = np.where(m, n, v)
    return h, v


# ------------------------------------------------------------------ height fields
def hits(P, F, x0, y0, cell, nx, ny):
    """(row, column, z) for every triangle over every cell centre it covers (vertical lines through the centres)."""
    A, B, C = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
    lo = np.minimum(np.minimum(A, B), C); hi = np.maximum(np.maximum(A, B), C)
    i0 = np.ceil((lo[:, 0] - x0) / cell - 0.5).astype(int); i1 = np.floor((hi[:, 0] - x0) / cell - 0.5).astype(int)
    j0 = np.ceil((lo[:, 1] - y0) / cell - 0.5).astype(int); j1 = np.floor((hi[:, 1] - y0) / cell - 0.5).astype(int)
    ok = (i1 >= i0) & (j1 >= j0) & (i1 >= 0) & (j1 >= 0) & (i0 < nx) & (j0 < ny); w = (i1 - i0 + 1) * (j1 - j0 + 1); out = []
    for size in np.unique(w[ok]):
        sel = np.where(ok & (w == size))[0]; di = (i1 - i0 + 1)[sel]; a, b, c = A[sel], B[sel], C[sel]
        for k in range(size):
            ii = i0[sel] + k % di; jj = j0[sel] + k // di; px = x0 + (ii + 0.5) * cell; py = y0 + (jj + 0.5) * cell
            v0x, v0y = c[:, 0] - a[:, 0], c[:, 1] - a[:, 1]; v1x, v1y = b[:, 0] - a[:, 0], b[:, 1] - a[:, 1]; v2x, v2y = px - a[:, 0], py - a[:, 1]
            den = v0x * v1y - v1x * v0y; good = np.abs(den) > 1e-14; d_ = np.where(good, den, 1.0)
            u = np.where(good, (v2x * v1y - v1x * v2y) / d_, -1.0); v = np.where(good, (v0x * v2y - v2x * v0y) / d_, -1.0)
            inn = good & (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9) & (ii >= 0) & (ii < nx) & (jj >= 0) & (jj < ny)
            out.append(np.c_[jj[inn], ii[inn], (a[:, 2] + u * (c[:, 2] - a[:, 2]) + v * (b[:, 2] - a[:, 2]))[inn]])
    return np.vstack(out) if out else np.zeros((0, 3))


def top_of(H, ny, nx):
    G = np.full((ny, nx), np.nan); h = H[np.argsort(H[:, 2])]; G[h[:, 0].astype(int), h[:, 1].astype(int)] = h[:, 2]; return G


def first_above(H, ny, nx, z_from):
    G = np.full((ny, nx), np.nan); h = H[H[:, 2] > z_from]; h = h[np.argsort(-h[:, 2])]; G[h[:, 0].astype(int), h[:, 1].astype(int)] = h[:, 2]; return G


def _gauss(a, sigma_cells, axis=None):
    from scipy.ndimage import gaussian_filter, gaussian_filter1d
    return gaussian_filter1d(a, sigma_cells, mode='nearest') if axis == 0 else gaussian_filter(a, sigma_cells, mode='nearest')


def _fill_nearest(G):
    from scipy.ndimage import distance_transform_edt
    m = np.isnan(G)
    if not m.any(): return G
    idx = distance_transform_edt(m, return_distances=False, return_indices=True); return G[tuple(idx)]


def _frame(outward):
    """The rotation (2x2) that turns the wall's outward direction to +y, and back."""
    ox, oy = outward; a = math.atan2(ox, oy)   # rotate by +a: (ox, oy) -> (0, 1)
    c, s = math.cos(a), math.sin(a); Rm = np.array([[c, -s], [s, c]]); return Rm, Rm.T


def _outline():
    """The plan's wall line: the room's outline polygon (plate01_map_pieces.O), plan metres."""
    HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
    argv = sys.argv; sys.argv = sys.argv[:1]
    try: import plate01_map_pieces as MP
    finally: sys.argv = argv
    return np.array(MP.O, float)


def _room_inside(xy):
    """Signed distance into the room from the plan's wall line, m (plate01_map_pieces outline)."""
    import cv2
    poly = (_outline() * 100).astype(np.float32)
    return np.array([cv2.pointPolygonTest(poly, (float(x * 100), float(y * 100)), True) / 100 for x, y in xy])


def _plan_line(xs, Rm, y_body):
    """Per column x of the frame, the y where the plan's wall line crosses it, the crossing nearest y_body (the wall's body); nan where
    the line does not cross the column."""
    O = _outline() @ Rm.T; a, b = O, np.roll(O, -1, 0); out = np.full(len(xs), np.nan)
    for i, x in enumerate(xs):
        c = [p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0]) for p, q in zip(a, b) if (p[0] - x) * (q[0] - x) <= 0 and p[0] != q[0]]
        if c: out[i] = min(c, key=lambda v: abs(v - y_body))
    return out


def _turn(w, phi, L):
    """The S's turn down from level (radians) at distance w outward from the hinge along the underside."""
    A1, A2 = R1 * phi, R2 * phi
    return np.where(w <= 0, 0.0, np.where(w <= A1, w / R1, np.where(w <= A1 + L, phi, np.where(w <= A1 + L + A2, phi - (w - A1 - L) / R2, 0.0))))


# ------------------------------------------------------------------ the bend
def bend_roof(RV, RF, pieces, wall, outward=None):
    """RV, RF: the roof's world vertices (plan metres, z up) and triangles. pieces: {pid: (V, F)} of the other pieces in world space,
    the wall already at its true proportions. Returns (new RV, report, aux). The wall's outward direction defaults to OUTWARD[wall].
    The bend is made with each fade in FADES; the one that folds fewer roof triangles is returned (the first on a tie)."""
    outward = outward or OUTWARD[wall]; best, counts = None, {}
    for fade in FADES:
        new, rep, aux = _bend(RV, RF, pieces, wall, outward, fade)
        counts[fade] = int(_folded(RV, new, RF, aux['act'], aux['theta'], aux['frame'][0]).sum())
        if best is None or counts[fade] < counts[best[0]]: best = (fade, new, rep, aux)
    fade, new, rep, aux = best
    rep['fade'] = {'kept': fade, 'triangles_folded_by_fade': counts, 'rule': 'of the fades in FADES, the one whose bend folds fewer roof triangles'}
    return new, rep, aux


def _folded(P0, P1, RF, act, theta, Rm):
    """Per triangle: moved by the bend and folded: its normal after against its normal before turned by the S at the triangle (about the
    wall's axis), in the wall's frame."""
    rot = lambda V: np.c_[V[:, :2] @ Rm.T, V[:, 2]]; Q0, Q1 = rot(P0), rot(P1)
    m0 = np.cross(Q0[RF[:, 1]] - Q0[RF[:, 0]], Q0[RF[:, 2]] - Q0[RF[:, 0]]); m1 = np.cross(Q1[RF[:, 1]] - Q1[RF[:, 0]], Q1[RF[:, 2]] - Q1[RF[:, 0]])
    tt = theta[RF].mean(1); c_, s_ = np.cos(tt), np.sin(tt); m0r = np.c_[m0[:, 0], c_ * m0[:, 1] + s_ * m0[:, 2], -s_ * m0[:, 1] + c_ * m0[:, 2]]
    cosr = (m0r * m1).sum(1) / np.maximum(np.linalg.norm(m0r, axis=1) * np.linalg.norm(m1, axis=1), 1e-12)
    return act[RF].any(1) & (cosr < 0)


def _bend(RV, RF, pieces, wall, outward, fade, extend=(0.0, 0.0)):
    """The bend with one fade (FADES); extend: the grid widened past each end, m."""
    Rm, Rb = _frame(outward)
    rot = lambda V: np.c_[V[:, :2] @ Rm.T, V[:, 2]]; back = lambda V: np.c_[V[:, :2] @ Rb.T, V[:, 2]]
    WV, WF = pieces[wall]; W = rot(WV); R = rot(RV)
    # the grid: the wall's extent along it, plus the fades; across it, from 5 m in front of the wall's body to 5 m behind it
    xlo, xhi = W[:, 0].min() - TAPER - 1.0 - extend[0], W[:, 0].max() + TAPER + 1.0 + extend[1]; ylo, yhi = W[:, 1].min() - 5.0, W[:, 1].max() + 5.0
    nx, ny = int((xhi - xlo) / CELL), int((yhi - ylo) / CELL); xs = xlo + (np.arange(nx) + 0.5) * CELL; ys = ylo + (np.arange(ny) + 0.5) * CELL
    tops = {}
    for pid, (V, F) in pieces.items():
        Q = rot(V); box = (Q[:, 0].max() > xlo) & (Q[:, 0].min() < xhi) & (Q[:, 1].max() > ylo) & (Q[:, 1].min() < yhi)
        if box: tops[pid] = top_of(hits(Q, F, xlo, ylo, CELL, nx, ny), ny, nx)
    names = sorted(tops); stack = np.stack([np.where(np.isnan(tops[p]), -np.inf, tops[p]) for p in names]); TOP = stack.max(0)
    owner = np.where(np.isfinite(TOP), stack.argmax(0), -1); TOP = np.where(np.isfinite(TOP), TOP, np.nan)
    U = first_above(hits(R, RF, xlo, ylo, CELL, nx, ny), ny, nx, 0.5); Us = _gauss(_fill_nearest(U), SMOOTH_UNDERSIDE / CELL)
    t_wall = float(W[:, 2].max()); band = t_wall - BAND; wi = names.index(wall)
    # the first thing over the band met going outward, per column, from the room side (the wall body's front, less 3 m)
    y_start = float(np.percentile(W[W[:, 2] > band, 1], 2)) - 3.0
    first_y = np.full(nx, np.nan); first_own = np.full(nx, -1)
    for i in range(nx):
        j = np.where((ys > y_start) & (TOP[:, i] > band))[0]
        if j.size: first_y[i] = ys[j[0]]; first_own[i] = owner[j[0], i]
    # held near the plan's wall line: a face IN_MAX to IN_FAR in from it is taken at IN_MAX in or farther out; one farther in has no face
    line_y = _plan_line(xs, Rm, float(np.median(W[W[:, 2] > band, 1]))); held = np.zeros(nx, bool); no_face = np.zeros(nx, bool)
    for i in range(nx):
        if np.isnan(first_y[i]) or np.isnan(line_y[i]): continue
        depth = line_y[i] - first_y[i]   # how far into the room from the plan's wall line the first face stands
        if depth > IN_FAR: no_face[i] = True
        elif depth > IN_MAX:
            j = np.where((ys >= line_y[i] - IN_MAX) & (TOP[:, i] > band))[0]
            if j.size: first_y[i] = ys[j[0]]; first_own[i] = owner[j[0], i]; held[i] = True
    own = first_own == wi
    if not own.any(): raise ValueError(f'{wall}: no column where it is the first wall met')
    runs, i = [], 0   # the wall's span: its longest run of columns
    while i < nx:
        if own[i]:
            k = i
            while k + 1 < nx and own[k + 1]: k += 1
            runs.append((i, k)); i = k + 1
        else: i += 1
    i0, i1 = max(runs, key=lambda r: r[1] - r[0]); span = (float(xs[i0] - CELL / 2), float(xs[i1] + CELL / 2))
    # the face line: the wall's own face over its span; past its ends, its line extended or the neighbour's face, whichever is farther out
    # (the span's columns with no face of their own are left open here: the interpolation below fills them from the faces on either side,
    # past an end of the span from the face line there)
    face = own & ~no_face; face[:i0] = False; face[i1 + 1:] = False; fi = np.where(face)[0]
    if not fi.size: raise ValueError(f'{wall}: no column of its span has a face of its own')
    line = np.where(face, first_y, np.nan)
    end0 = float(np.median(line[fi[fi < fi[0] + int(0.5 / CELL)]])); end1 = float(np.median(line[fi[fi >= max(fi[0], fi[-1] - int(0.5 / CELL))]]))   # its face's first and last 0.5 m
    yw = line.copy(); yw[:i0] = np.fmax(end0, np.where(np.isnan(first_y[:i0]), end0, first_y[:i0])); yw[i1 + 1:] = np.fmax(end1, np.where(np.isnan(first_y[i1 + 1:]), end1, first_y[i1 + 1:]))
    nb_top = np.full(nx, np.nan)   # past the ends, where the neighbour's face is the face line: the neighbour's top near its face
    for i in list(range(0, i0)) + list(range(i1 + 1, nx)):
        if not np.isnan(first_y[i]) and abs(first_y[i] - yw[i]) < 1e-9 and first_own[i] != wi:
            col = TOP[(ys >= yw[i]) & (ys <= yw[i] + BAND), i]
            if np.any(~np.isnan(col)): nb_top[i] = np.nanmax(col)
    yw_raw = yw.copy()
    good = ~np.isnan(yw); yw = np.interp(xs, xs[good], yw[good]); yw = _gauss(yw, SMOOTH_LINE / CELL, axis=0)
    # the wall's top near its face (over its span; held past the ends, or the neighbour's top where it is under the roof), and the fade
    T = np.full(nx, np.nan); Tw = tops[wall]
    for i in range(i0, i1 + 1):
        m = (ys >= yw[i]) & (ys <= yw[i] + BAND)
        if np.any(~np.isnan(Tw[m, i])): T[i] = np.nanmax(Tw[m, i])
    good = ~np.isnan(T); T = np.interp(xs, xs[good], T[good])
    z_face = np.array([np.interp(yw[i], ys, Us[:, i]) for i in range(nx)])
    under = ~np.isnan(nb_top) & (nb_top < z_face - TUCK); T = np.where(under, np.fmax(T, nb_top), T)
    # past an end, where the rim comes down onto the neighbour's top from the span's end on, the bend stays full along that run and fades
    # past it; a run that reaches the grid's end goes on past it, so the grid is widened there and the bend done again
    k0, k1 = i0, i1
    if under[max(i0 - NEXT, 0):i0].any():
        k0 = int(np.where(under[max(i0 - NEXT, 0):i0])[0].max()) + max(i0 - NEXT, 0)
        while k0 - 1 >= 0 and under[k0 - 1]: k0 -= 1
    if under[i1 + 1:i1 + 1 + NEXT].any():
        k1 = int(np.where(under[i1 + 1:i1 + 1 + NEXT])[0].min()) + i1 + 1
        while k1 + 1 < nx and under[k1 + 1]: k1 += 1
    more = (EXTEND if k0 == 0 and k0 < i0 else 0.0, EXTEND if k1 == nx - 1 and k1 > i1 else 0.0)
    if (more[0] or more[1]) and max(extend) + EXTEND <= EXTEND_MAX:
        return _bend(RV, RF, pieces, wall, outward, fade, (extend[0] + more[0], extend[1] + more[1]))
    full = (float(xs[k0] - CELL / 2), float(xs[k1] + CELL / 2))
    # past the end of that run the face line holds the run's own line (the neighbour's face over the run's last 0.5 m) where the line
    # there would step back in toward the room (to the wall's own line extended): a step across the columns shears the S and folds it
    hold = [None, None]
    if k1 > i1:
        h1 = float(np.nanmedian(yw_raw[max(k1 - int(0.5 / CELL), i1 + 1):k1 + 1])); yw_raw[k1 + 1:] = np.fmax(yw_raw[k1 + 1:], h1); hold[1] = h1
    if k0 < i0:
        h0 = float(np.nanmedian(yw_raw[k0:min(k0 + int(0.5 / CELL), i0 - 1) + 1])); yw_raw[:k0] = np.fmax(yw_raw[:k0], h0); hold[0] = h0
    if hold[0] is not None or hold[1] is not None:
        good = ~np.isnan(yw_raw); yw = _gauss(np.interp(xs, xs[good], yw_raw[good]), SMOOTH_LINE / CELL, axis=0)
    T = _gauss(T, SMOOTH_LINE / CELL, axis=0)
    ss = lambda t: np.clip(t, 0, 1) ** 2 * (3 - 2 * np.clip(t, 0, 1))
    a = np.where(xs < full[0], ss((xs - (full[0] - TAPER)) / TAPER), np.where(xs > full[1], 1 - ss((xs - full[1]) / TAPER), 1.0))
    if fade == FADES[1]: a = a ** 2
    yh = yw - 1.5
    for _ in range(5):   # the hinge's underside height and the hinge, from the drop (each moves the other a little)
        zh = np.array([np.interp(yh[i], ys, Us[:, i]) for i in range(nx)]); Df = a * np.clip(zh - (T - TUCK), 0, None); phi, L, uh = curve(Df); yh = yw - uh
    ye = yh + R1 * phi + L + R2 * phi; ze = np.array([np.interp(ye[i], ys, Us[:, i]) for i in range(nx)])   # where the S ends, on the level underside
    # the roof's vertices: column and row by linear interpolation
    fx = np.clip((R[:, 0] - xlo) / CELL - 0.5, 0, nx - 1); c0 = np.floor(fx).astype(int); c1 = np.minimum(c0 + 1, nx - 1); tx = fx - c0
    fy = np.clip((R[:, 1] - ylo) / CELL - 0.5, 0, ny - 1); r0 = np.floor(fy).astype(int); r1 = np.minimum(r0 + 1, ny - 1); ty = fy - r0
    lerp = lambda A: A[c0] * (1 - tx) + A[c1] * tx
    zref = (Us[r0, c0] * (1 - tx) + Us[r0, c1] * tx) * (1 - ty) + (Us[r1, c0] * (1 - tx) + Us[r1, c1] * tx) * ty
    inx = (R[:, 0] > xlo) & (R[:, 0] < xhi)   # past the grid outward, the edge row's reference holds (the level run)
    yh_v, zh_v, phi_v, L_v, a_v, ze_v = lerp(yh), lerp(zh), lerp(phi), lerp(L), lerp(a), lerp(ze)
    w = R[:, 1] - yh_v; act = inx & (a_v > 1e-6) & (w > 0); n = R[:, 2] - zref
    h, v = s_bend(w[act], n[act], phi_v[act], L_v[act], (zref - ze_v)[act])
    R2_ = R.copy(); R2_[act, 1] = yh_v[act] + h; R2_[act, 2] = zh_v[act] + v
    # the skirt (the docstring): a droop straight down where the roof's outer edge stops short of the face line
    from scipy import ndimage
    from scipy.spatial import cKDTree
    cov = ndimage.binary_fill_holes(~np.isnan(U)); pad = np.pad(cov, 1, constant_values=True)
    jj, ii = np.where(cov & (~pad[2:, 1:-1] | ~pad[1:-1, :-2] | ~pad[1:-1, 2:]))   # roof cells with no roof outward of them (+y) or to a side
    ey_all, ii_all = ys[jj], ii
    ey = ey_all; short_e = (ey < yw[ii] - SKIRT_MARGIN) & (ey >= yw[ii] - SKIRT_WINDOW) & (a[ii] > 1e-3)
    ii, ey = ii[short_e], ey[short_e]
    we = ey - yh[ii]; ve = np.where(we > 0, s_bend(np.clip(we, 0, None), 0.0, phi[ii], L[ii])[1], 0.0)   # the S's own drop at the edge
    t_e = np.clip(Df[ii] + ve, 0, None); keep = t_e > 1e-3; E_xy = np.stack([xs[ii][keep], ey[keep]], 1); t_e = t_e[keep]
    # the reach droop: over the wall's span, an edge behind the face line whose underside still runs out before the face (the S needs
    # R1 phi + L of it from the hinge to the face) droops by the drop it still needs
    bi = (ii_all >= i0) & (ii_all <= i1) & (ey_all >= yw[ii_all] - SKIRT_MARGIN)
    rb_i, rb_y = ii_all[bi], ey_all[bi]; wb = rb_y - yh[rb_i]
    tb = np.clip(Df[rb_i] + s_bend(np.clip(wb, 0, None), 0.0, phi[rb_i], L[rb_i])[1], 0, None); kb = (wb < R1 * phi[rb_i] + L[rb_i]) & (tb > TUCK / 2)
    rb_i, rb_y, tb = rb_i[kb], rb_y[kb], tb[kb]; Dr = np.zeros(nx)
    for i_, t_ in zip(rb_i, tb): Dr = np.fmax(Dr, t_ * (1 - ss(np.abs(xs - xs[i_]) / REACH_ALONG)))
    sk = np.zeros(len(R))
    if len(E_xy):
        near = cKDTree(E_xy).query_ball_point(R[:, :2], SKIRT_ZONE)
        for vi, lst in enumerate(near):
            if lst: sk[vi] = float(np.max(t_e[lst] * (1 - ss(np.hypot(*(E_xy[lst] - R[vi, :2]).T) / SKIRT_ZONE))))
    # held across the S (from the hinge outward: it adds no length to the S's steep run) and falling off in front of the hinge over
    # REACH_RAMP and along the wall over REACH_ALONG; a vertex droops by the larger of the skirt and this
    rd = np.where(inx, lerp(Dr) * ss((R[:, 1] - (yh_v - REACH_RAMP)) / REACH_RAMP), 0.0)
    R2_[:, 2] -= np.fmax(sk, rd); act = act | (sk > 1e-6) | (rd > 1e-6)
    # the rim let back out (the docstring): behind the face line each vertex the S pulled in goes back toward its own plan place
    cvr = None
    if wall in COVER_WALLS:
        from scipy.ndimage import minimum_filter1d
        u_ = R2_[:, 1] - lerp(yw); pull = R[:, 1] - R2_[:, 1]; back_ = inx & act & (pull > 1e-6)
        col = np.clip(np.rint((R[:, 0] - xlo) / CELL - 0.5).astype(int), 0, nx - 1); u_end = np.full(nx, -np.inf)
        np.maximum.at(u_end, col[back_], u_[back_])   # per column: how far behind the face line the S leaves the rim's end
        span_c = np.clip(np.where(np.isfinite(u_end), COVER_SHARE * u_end, np.inf), COVER_SPAN[0], np.minimum(R2 * np.sin(phi) + 1e-6, COVER_SPAN[1]))
        span_c = np.maximum(_gauss(minimum_filter1d(span_c, size=2 * int(round(COVER_ALONG / CELL)) + 1), COVER_ALONG / CELL, axis=0), COVER_SPAN[0])
        back_ &= u_ > 0; g_ = ss(u_[back_] / lerp(span_c)[back_]); d_ = pull[back_] * g_
        # held inside the wall's back face (the docstring): a vertex with wall at its height outward of it goes back at most to its room
        Tw = tops[wall]; vb = np.nonzero(back_)[0]; yS = R2_[vb, 1]; zb = R2_[vb, 2]
        jb = np.clip(np.floor((yS - ylo) / CELL).astype(int), 0, ny - 1); held = np.zeros(len(vb), bool); passed = np.zeros(len(vb), bool)
        for k in range(len(vb)):
            jj = np.nonzero(Tw[jb[k]:, col[vb[k]]] >= zb[k] + BACK_TOP)[0]
            if not jj.size: continue   # no wall at its height outward of it: over the wall's top
            room = max(ylo + (jb[k] + int(jj[-1]) + 1) * CELL - BACK_IN - yS[k], 0.0); t_ = (room - d_[k]) / BACK_SOFT
            if t_ < 1: passed[k] = d_[k] > room; held[k] = True; d_[k] = max(room - BACK_SOFT * math.exp(t_ - 1), 0.0)
        g_ = d_ / pull[back_]; R2_[back_, 1] += d_
        on_ = a > 1e-3
        cvr = {'what': 'behind the face line, each roof vertex the S pulled in goes back toward its own plan place before the bend (the docstring)',
               'share': COVER_SHARE, 'span_limits_m': list(COVER_SPAN), 'along_m': COVER_ALONG,
               'span_m_min_p50_max': [round(float(v_), 3) for v_ in np.percentile(span_c[on_], [0, 50, 100])] if on_.any() else None,
               'roof_vertices_let_back': int(back_.sum()), 'of_them_all_the_way_back': int((g_ >= 1 - 1e-9).sum()),
               'pull_in_m_max': round(float(pull[back_].max()), 3) if back_.any() else 0.0, 'let_back_m_max': round(float((pull[back_] * g_).max()), 3) if back_.any() else 0.0,
               'held_inside_the_back_face': {'back_in_m': BACK_IN, 'top_margin_m': BACK_TOP, 'soft_m': BACK_SOFT, 'vertices_held': int(held.sum()),
                                             'of_them_that_would_have_passed_their_room': int(passed.sum())}}
    theta = np.zeros(len(R)); theta[act] = _turn(w[act], phi_v[act], L_v[act])   # the S's turn at each vertex, about the wall's axis
    new = back(R2_)
    # the report: the bend along the wall; the roof's surfaces in the room before and after
    on = (xs >= span[0]) & (xs <= span[1])
    rep = {'wall': wall, 'outward': list(outward), 'span_along_m': [round(span[0], 2), round(span[1], 2)], 'fade_m': TAPER,
           'S': {'arc_down_radius_m': R1, 'arc_back_radius_m': R2, 'angle_deg': round(math.degrees(PHI), 1), 'tuck_m': TUCK},
           'wall_top_m_p5_p50_p95': [round(float(v_), 3) for v_ in np.percentile(T[on], [5, 50, 95])],
           'drop_at_face_m_p5_p50_p95': [round(float(v_), 3) for v_ in np.percentile(Df[on], [5, 50, 95])],
           'hinge_in_front_of_face_m_max': round(float(uh.max()), 3), 'roof_vertices_moved': int(act.sum()), 'roof_vertices': int(len(RV)),
           'roof_thickness_in_bend_m_p99_max': [round(float(np.percentile(n[act], 99)), 3), round(float(n[act].max()), 3)] if act.any() else None}
    # along the wall in plan coordinates: span_along_m is in this frame (x along the wall); the plan axis it runs on, and the runs of columns
    axv = np.array([1.0, 0.0]) @ Rb.T; k_ax = int(np.argmax(np.abs(axv))); sg = float(np.sign(axv[k_ax])); ax_name = 'xy'[k_ax]
    acv = np.array([0.0, 1.0]) @ Rb.T; k_ac = int(np.argmax(np.abs(acv))); sg_ac = float(np.sign(acv[k_ac])); ac_name = 'xy'[k_ac]   # across it, outward
    def runs_plan(m_):
        out, i_ = [], 0
        while i_ < nx:
            if m_[i_]:
                k2 = i_
                while k2 + 1 < nx and m_[k2 + 1]: k2 += 1
                out.append(sorted([round(sg * float(xs[i_] - CELL / 2), 2), round(sg * float(xs[k2] + CELL / 2), 2)])); i_ = k2 + 1
            else: i_ += 1
        return sorted(out)
    rep['span_plan_' + ax_name + '_m'] = sorted([round(sg * span[0], 2), round(sg * span[1], 2)])
    rep['face_line'] = {'what': f'runs of columns along the wall, as plan {ax_name} (m)',
                        'held_in_from_the_plan_wall_line': runs_plan(held), 'held_at_most_m': IN_MAX,
                        'no_face_of_its_own': runs_plan(no_face), 'no_face_past_m': IN_FAR,
                        'onto_the_neighbours_top': runs_plan(under),
                        'neighbours_top_m_min_max': [round(float(nb_top[under].min()), 3), round(float(nb_top[under].max()), 3)] if under.any() else None,
                        'face_line_held_past_the_run_onto_the_neighbours_top_at_plan_' + ac_name + '_m': [None if h_ is None else round(sg_ac * float(h_), 2) for h_ in hold]}
    rep['full_plan_' + ax_name + '_m'] = sorted([round(sg * full[0], 2), round(sg * full[1], 2)]); rep['grid_widened_m'] = list(extend)
    rep['skirt'] = {'what': 'the droop where the roof edge stops short of the face line (the docstring)', 'edge_points': int(len(E_xy)),
                    'edge_points_plan_' + ax_name + '_m': sorted([round(sg * float(E_xy[:, 0].min()), 2), round(sg * float(E_xy[:, 0].max()), 2)]) if len(E_xy) else None,
                    'drop_still_needed_at_the_edge_m_max': round(float(t_e.max()), 3) if len(E_xy) else 0.0, 'width_m': SKIRT_ZONE,
                    'roof_vertices_drooped': int((sk > 1e-6).sum()), 'droop_at_vertices_m_max': round(float(sk.max()), 3)}
    if cvr is not None: rep['rim_let_back_out'] = cvr
    rep['reach_droop'] = {'what': 'over the span, the droop where an edge behind the face line still runs out of underside before the face (the docstring)',
                          'edge_points': int(len(tb)), 'edge_points_plan_' + ax_name + '_m': sorted([round(sg * float(xs[rb_i].min()), 2), round(sg * float(xs[rb_i].max()), 2)]) if len(tb) else None,
                          'drop_still_needed_at_the_edge_m_max': round(float(tb.max()), 3) if len(tb) else 0.0, 'ramp_m': REACH_RAMP, 'along_m': REACH_ALONG,
                          'roof_vertices_drooped': int((rd > 1e-6).sum()), 'droop_at_vertices_m_max': round(float(rd.max()), 3)}
    return new, rep, {'xs': xs, 'ys': ys, 'yw': yw, 'yh': yh, 'T': T, 'Df': Df, 'a': a, 'TOP': TOP, 'U': U, 'frame': (Rm, Rb), 'act': act, 'theta': theta,
                      'grid': (xlo, ylo, nx, ny), 'span': span, 'full': full, 'line_y': line_y, 'held': held, 'no_face': no_face, 'under': under, 'skirt': sk, 'reach_droop': rd}


def measure(RV0, RV1, RF, pieces, wall, aux):
    """What the bend did, in plan space: the roof's underside triangles' edge lengths where they are in the room (over the room's
    outline, widened 0.6 m, and above every piece's top there), turned-over triangles, the ceiling 1.5 m and more in from the wall line,
    and the roof's underside against the wall's top along its face."""
    Rm, Rb = aux['frame']; rot = lambda V: np.c_[V[:, :2] @ Rm.T, V[:, 2]]
    xlo, ylo, nx, ny = aux['grid']; TOP = aux['TOP']; TOPf = np.where(np.isnan(TOP), -9.0, TOP)
    A0, B0, C0 = (RV0[RF[:, k]] for k in range(3)); A1, B1, C1 = (RV1[RF[:, k]] for k in range(3))
    n0 = np.cross(B0 - A0, C0 - A0); n1 = np.cross(B1 - A1, C1 - A1)
    moved = aux['act'][RF].any(1); down = n0[:, 2] < 0
    cosf = (n0 * n1).sum(1) / np.maximum(np.linalg.norm(n0, axis=1) * np.linalg.norm(n1, axis=1), 1e-12)
    Q = rot(RV1); ii = np.clip(((Q[:, 0] - xlo) / CELL).astype(int), 0, nx - 1); jj = np.clip(((Q[:, 1] - ylo) / CELL).astype(int), 0, ny - 1)
    ingrid = (Q[:, 0] > xlo) & (Q[:, 0] < xlo + nx * CELL) & (Q[:, 1] > ylo) & (Q[:, 1] < ylo + ny * CELL)
    idx = np.where(aux['act'] | (np.isin(np.arange(len(RV1)), RF[moved].ravel())))[0]
    inside = np.full(len(RV1), -9.0); inside[idx] = _room_inside(RV1[idx, :2])
    in_room = ingrid & (Q[:, 2] > TOPf[jj, ii] + 0.02) & (inside > -0.6)
    E = np.r_[RF[:, [0, 1]], RF[:, [1, 2]], RF[:, [2, 0]]]; tri = np.r_[np.arange(len(RF))] ; tri3 = np.r_[tri, tri, tri]
    sel = (down & moved)[tri3]; vis = sel & in_room[E[:, 0]] & in_room[E[:, 1]]
    r = np.linalg.norm(RV1[E[:, 0]] - RV1[E[:, 1]], axis=1) / np.maximum(np.linalg.norm(RV0[E[:, 0]] - RV0[E[:, 1]], axis=1), 1e-12)
    flip = moved & (cosf < 0); flip_vis = flip & in_room[RF].all(1)
    # folded: the normal after disagrees with the normal before turned by the S's own turn at the triangle, about the wall's axis. The S
    # turns the surface down through 80 degrees, so 'turned over' (the normal after against the normal before) also counts triangles that
    # only turned with the surface; a folded one lies back over its neighbours
    P0, P1 = rot(RV0), rot(RV1); m0 = np.cross(P0[RF[:, 1]] - P0[RF[:, 0]], P0[RF[:, 2]] - P0[RF[:, 0]]); m1 = np.cross(P1[RF[:, 1]] - P1[RF[:, 0]], P1[RF[:, 2]] - P1[RF[:, 0]])
    tt = aux['theta'][RF].mean(1); c_, s_ = np.cos(tt), np.sin(tt); m0r = np.c_[m0[:, 0], c_ * m0[:, 1] + s_ * m0[:, 2], -s_ * m0[:, 1] + c_ * m0[:, 2]]
    cosr = (m0r * m1).sum(1) / np.maximum(np.linalg.norm(m0r, axis=1) * np.linalg.norm(m1, axis=1), 1e-12)
    fold = moved & (cosr < 0); fold_vis = fold & in_room[RF].all(1)
    fold_near = int((_room_inside(RV1[RF[fold]].mean(1)[:, :2]) > -0.6).sum()) if fold.any() else 0
    pct = lambda x, q: [round(float(v_), 3) for v_ in np.percentile(x, q)] if len(x) else None
    # the roof's underside after the bend (the lowest roof surface above 0.5 m) on the grid: the ceiling over the room, and at the face
    xs, ys = aux['xs'], aux['ys']; R1v = rot(RV1); U0, U1 = aux['U'], first_above(hits(R1v, RF, xlo, ylo, CELL, nx, ny), ny, nx, 0.5)
    XX, YY = np.meshgrid(xs, ys); cells = np.c_[XX.ravel(), YY.ravel()] @ Rb.T; sub = np.zeros((ny, nx), bool); sub[::2, ::2] = True
    ins = np.full((ny, nx), np.nan); ins[sub] = _room_inside(cells[sub.ravel()])
    deep = sub & (ins >= 1.5) & (TOPf < 1.6)
    ceil = lambda Ug: {'cells': int(deep.sum()), 'roof_underside_m_min_p1': [round(float(np.nanmin(Ug[deep])), 2), round(float(np.nanpercentile(Ug[deep], 1)), 2)], 'no_roof_cells': int(np.isnan(Ug[deep]).sum())}
    on = (xs >= aux['span'][0]) & (xs <= aux['span'][1]); g = []
    for i in np.where(on)[0]:
        m = (ys >= aux['yw'][i] - 0.05) & (ys <= aux['yw'][i] + 0.25); col = U1[m, i]
        if np.any(~np.isnan(col)): g.append(float(np.nanmin(col)) - float(aux['T'][i]))
    return {'ceiling_1_5_m_or_more_in_from_the_wall_line': {'what': 'grid cells over open floor (every piece top under 1.6 m) at least 1.5 m inside the plan wall line, every other cell of the grid', 'before': ceil(U0), 'after': ceil(U1)},
            'roof_underside_at_the_face_minus_wall_top_m_p5_p50_p95_max': pct(np.array(g), [5, 50, 95, 100]), 'face_columns': len(g),
            'what': 'the roof before and after the bend, where it is in the room: over the plan outline widened 0.6 m and above every piece top there',
            'underside_edges_moved_in_the_room': int(vis.sum()), 'their_length_after_over_before_p1_p50_p99_max': pct(r[vis], [1, 50, 99, 100]),
            'underside_edges_moved_anywhere_length_ratio_p1_p50_p99': pct(r[sel], [1, 50, 99]),
            'triangles_moved': int(moved.sum()), 'triangles_turned_over': int(flip.sum()), 'triangles_turned_over_in_the_room': int(flip_vis.sum()),
            'triangles_folded': int(fold.sum()), 'triangles_folded_in_the_room': int(fold_vis.sum()), 'triangles_folded_within_0_6_m_of_the_outline_or_inside': fold_near,
            'folded_what': 'a moved triangle whose normal after points against its normal before turned by the S at the triangle (about the wall axis)'}


if __name__ == '__main__':
    HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
    import plate01_kit_watertight as WT, plate01_normal_breaks as NB
    kit_dir, wall, dest = sys.argv[1:4]; kit = json.load(open(os.path.join(kit_dir, 'kit.json')))

    def load(path):
        J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, off = [], [], 0
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
                M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(F + off); off += len(P)
        return np.vstack(Ps), np.vstack(Fs)
    pieces = {}
    for pid in kit['pieces']:
        if pid in ('P01-ROOF', 'P01-DRESSING', 'P01-FLOOR'): continue
        pieces[pid] = load(os.path.join(kit_dir, pid + '.glb'))
    s = kit['pieces'][wall]['scale_xyz']; sz = true_z_scale(s); k = sz / s[2]; V, F = pieces[wall]; V = V.copy(); V[:, 2] *= k; pieces[wall] = (V, F)
    RV, RF = load(os.path.join(kit_dir, 'P01-ROOF.glb')); RV1, rep, aux = bend_roof(RV, RF, pieces, wall)
    rep['wall_scale'] = {'z_before': s[2], 'z': sz, 'stretch_before': round(stretch(s), 3), 'stretch': round(stretch([s[0], s[1], sz]), 4)}
    rep['measure'] = measure(RV, RV1, RF, pieces, wall, aux)
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps(rep, indent=1))
