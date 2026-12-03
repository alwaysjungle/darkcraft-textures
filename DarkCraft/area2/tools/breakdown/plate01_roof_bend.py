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
it has the roof come down onto its own face.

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


def _room_inside(xy):
    """Signed distance into the room from the plan's wall line, m (plate01_map_pieces outline)."""
    import cv2
    HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
    argv = sys.argv; sys.argv = sys.argv[:1]
    try: import plate01_map_pieces as MP
    finally: sys.argv = argv
    poly = (np.array(MP.O) * 100).astype(np.float32)
    return np.array([cv2.pointPolygonTest(poly, (float(x * 100), float(y * 100)), True) / 100 for x, y in xy])


# ------------------------------------------------------------------ the bend
def bend_roof(RV, RF, pieces, wall, outward=None):
    """RV, RF: the roof's world vertices (plan metres, z up) and triangles. pieces: {pid: (V, F)} of the other pieces in world space,
    the wall already at its true proportions. Returns (new RV, report). The wall's outward direction defaults to OUTWARD[wall]."""
    outward = outward or OUTWARD[wall]; Rm, Rb = _frame(outward)
    rot = lambda V: np.c_[V[:, :2] @ Rm.T, V[:, 2]]; back = lambda V: np.c_[V[:, :2] @ Rb.T, V[:, 2]]
    WV, WF = pieces[wall]; W = rot(WV); R = rot(RV)
    # the grid: the wall's extent along it, plus the fades; across it, from 5 m in front of the wall's body to 5 m behind it
    xlo, xhi = W[:, 0].min() - TAPER - 1.0, W[:, 0].max() + TAPER + 1.0; ylo, yhi = W[:, 1].min() - 5.0, W[:, 1].max() + 5.0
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
    line = np.where(own, first_y, np.nan); line[:i0] = np.nan; line[i1 + 1:] = np.nan
    end0, end1 = float(np.nanmedian(line[i0:i0 + int(0.5 / CELL)])), float(np.nanmedian(line[max(i0, i1 - int(0.5 / CELL)):i1 + 1]))
    yw = line.copy(); yw[:i0] = np.fmax(end0, np.where(np.isnan(first_y[:i0]), end0, first_y[:i0])); yw[i1 + 1:] = np.fmax(end1, np.where(np.isnan(first_y[i1 + 1:]), end1, first_y[i1 + 1:]))
    good = ~np.isnan(yw); yw = np.interp(xs, xs[good], yw[good]); yw = _gauss(yw, SMOOTH_LINE / CELL, axis=0)
    # the wall's top near its face (over its span; held past the ends), and the fade
    T = np.full(nx, np.nan); Tw = tops[wall]
    for i in range(i0, i1 + 1):
        m = (ys >= yw[i]) & (ys <= yw[i] + BAND)
        if np.any(~np.isnan(Tw[m, i])): T[i] = np.nanmax(Tw[m, i])
    good = ~np.isnan(T); T = _gauss(np.interp(xs, xs[good], T[good]), SMOOTH_LINE / CELL, axis=0)
    ss = lambda t: np.clip(t, 0, 1) ** 2 * (3 - 2 * np.clip(t, 0, 1))
    a = np.where(xs < span[0], ss((xs - (span[0] - TAPER)) / TAPER), np.where(xs > span[1], 1 - ss((xs - span[1]) / TAPER), 1.0))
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
    new = back(R2_)
    # the report: the bend along the wall; the roof's surfaces in the room before and after
    on = (xs >= span[0]) & (xs <= span[1])
    rep = {'wall': wall, 'outward': list(outward), 'span_along_m': [round(span[0], 2), round(span[1], 2)], 'fade_m': TAPER,
           'S': {'arc_down_radius_m': R1, 'arc_back_radius_m': R2, 'angle_deg': round(math.degrees(PHI), 1), 'tuck_m': TUCK},
           'wall_top_m_p5_p50_p95': [round(float(v_), 3) for v_ in np.percentile(T[on], [5, 50, 95])],
           'drop_at_face_m_p5_p50_p95': [round(float(v_), 3) for v_ in np.percentile(Df[on], [5, 50, 95])],
           'hinge_in_front_of_face_m_max': round(float(uh.max()), 3), 'roof_vertices_moved': int(act.sum()), 'roof_vertices': int(len(RV)),
           'roof_thickness_in_bend_m_p99_max': [round(float(np.percentile(n[act], 99)), 3), round(float(n[act].max()), 3)] if act.any() else None}
    return new, rep, {'xs': xs, 'ys': ys, 'yw': yw, 'yh': yh, 'T': T, 'Df': Df, 'a': a, 'TOP': TOP, 'U': U, 'frame': (Rm, Rb), 'act': act, 'grid': (xlo, ylo, nx, ny), 'span': span}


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
            'triangles_moved': int(moved.sum()), 'triangles_turned_over': int(flip.sum()), 'triangles_turned_over_in_the_room': int(flip_vis.sum())}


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
