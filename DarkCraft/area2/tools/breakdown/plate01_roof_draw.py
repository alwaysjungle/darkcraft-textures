#!/usr/bin/env python3
"""Plate 01 (road step 9 on): the roof's rim drawn out over a wall that stands back from it, as rigid as possible (rule 8).

P01-NE at true proportions (road step 9) stands 5.54 m high where it stood 7.21 m, under a roof whose underside is 6.3-7.2 m high over
it. Its east arm's face (x 22.18-22.38, y 16.4-21.5) stands 0.1-1.7 m east of the roof's east edge (widest at y 16.5, where the edge is
at x 20.52): the roof stops short of the wall, so the S-bend of plate01_roof_bend.py, which bends a rim that runs past the wall's face
down onto it, has no roof to bend there, and a droop of the edge alone opens the bay between the edge and the face to the sky. South of
it, P01-E's face (x 20.18-21.02, y 14.5-16.4) stands 0.66-1.1 m east of the roof's edge, a slot open to the sky. So the roof's rim
is drawn out east over the wall and down onto its top, and the roof follows it as rigidly as it can (an as-rigid-as-possible
deformation, Sorkine and Alexa 2007), from the roof's own surface: no surface is added or cut.

The roof is welded by position (its UV seams split it into 116 pieces; welded it is one closed shell) and deformed as one:
  handles: per plan row (CELL m), the rim strip (the roof's vertices within RIM_STRIP of its plan outline, east of x 17 and at most
    RIM_STRIP + 1 m in from the row's east edge, smoothed along the rows over EDGE_SMOOTH) moves whole, east by DX(y) and down by DZ(y):
      rows where the wall (P01-NE) is the first wall met going east over its top less BAND: DX = its face + OVER - the edge, DZ = the
        edge's underside - (its top - TUCK);
      rows of its north arm (north of the last such row up to NORTH_ARM_Y): DX holds the last such row's edge, DZ to its top - TUCK;
      rows where a wall in CHANNEL (P01-E) is met first: DX = that face + OVER - the edge, DZ 0 (its top stands above the roof);
    along the rows DX and DZ are envelopes of slope SLOPE_X and SLOPE_Z (no row's draw or drop short of its need, and none steeper along
    the rim than that), the draw held inside the first wall's body (to its far side less BACK_IN, that far side the farthest over
    BACK_ALONG of rows, so a sliver of a wall's end does not cap a row), then a Gaussian of ALONG_SMOOTH (the edge's underside is lumpy
    from row to row, and a drop that steps folds the rim).
  held where they are: the roof west of HOLD_X or south of HOLD_Y (P01-W's and P01-S's bends act there), and within HOLE_PAD of the sky
    hole (the largest opening the roof's plan cover surrounds: the plan keeps it where it is).
  the rest as rigid as possible: each vertex's one-ring weighted 1 where players see it (the underside, vertex normal z below VIS_NZ,
    less than NEAR_OUT outside the plan line, not inside a wall's body) and HIDDEN_WEIGHT elsewhere (the roof's top, its parts inside
    walls), so the ceiling players see keeps its shape and the hidden parts take up the strain; cotangent weights clamped to COT.
  the ceiling over the room held up: a vertex FLOOR_IN or more inside the plan line and below FLOOR_BELOW m does not drop below the
    lower of its own height and FLOOR_Z (a stiff spring, FLOOR_SPRING times the solve's median diagonal, on the vertices that would; the
    set solved again until it holds); and a weak spring (ANCHOR times the median diagonal) holds the vertices ANCHOR_IN or more inside
    (ramped in over ANCHOR_RAMP) toward their own heights, so the drop at the rim does not sag the ceiling over the floor (the plan's room
    is 6 m high once in from the walls).
  ITERS rounds of the local step (each vertex's best rotation of its one-ring) and the global solve.
  a triangle the solve turned over (its normal against its rest normal): each of its corners that is not held takes the mean move of its
    one-ring neighbours, round after round (up to UNFOLD_ROUNDS), until none is turned over.
The deformed shell is unwelded back onto the roof's own vertices (each takes its welded vertex's place), so its UVs are as they were.

The rule runs on the unbent roof before the S-bends of plate01_roof_bend.py (P01-N, P01-S, P01-W), which then bend the drawn roof; all
of them see the walls at true proportions. numpy and scipy (no Blender), so the same code runs in the kit builder (plate01_tripo_kit.py,
KIT_TRUE_WALLS) and outside it, on the exported GLBs:
    python3 plate01_roof_draw.py KIT_DIR P01-NE OUT.json      (the draw P01-NE at true proportions would get, measured; no file changed)
"""
import json, os, sys
import numpy as np
from scipy import ndimage, sparse
from scipy.sparse.linalg import splu
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import plate01_roof_bend as RB

WALLS = ('P01-NE',)    # the walls whose roof rim is drawn out over them (rule 8)
CHANNEL = ('P01-E',)   # rows where one of these is the first wall met are drawn out onto its face too (its top stands above the roof)
X0, Y0, CELL = 10.0, 11.0, 0.05   # the per-row grid: x 10-24.5, y 11-24.5
NX, NY = int(14.5 / CELL), int(13.5 / CELL)
XS = X0 + (np.arange(NX) + 0.5) * CELL; YS = Y0 + (np.arange(NY) + 0.5) * CELL
EDGE_FROM = 18.0       # the roof's east edge per row: where its plan cover ends going east from this x
FACE_FROM = 19.0       # the first wall met per row: going east from this x
FACE_Y_MAX = 21.75     # rows up to this y (P01-NE's east arm; its north arm runs y 22-23.2)
NORTH_ARM_Y = 23.2     # the north arm's rows: up to this y
OVER = 0.15            # the drawn edge stands this far past the wall's face (inside its body), m
TUCK = RB.TUCK         # the drawn rim's underside this far below the wall's top (0.3 m), so the top ends inside the roof's shell
BAND = RB.BAND         # a wall cell is one whose top is above the wall's top less this (0.6 m): its face near the top
SLOPE_X, SLOPE_Z = 0.5, 0.5   # the draw's and the drop's envelope slopes along the rows, m per m
BACK_IN, BACK_ALONG = 0.10, 1.0   # the draw held this far inside the wall body's far side, that far side the farthest over this many m of rows
ALONG_SMOOTH = 0.5     # DX and DZ: a Gaussian along the rows of this sigma, m
RIM_STRIP = 0.45       # the handles: the roof's vertices within this of its plan outline, m
EDGE_SMOOTH = 0.3      # the edge used to pick them: a Gaussian along the rows of this sigma, m
RIM_X_MIN = 17.0       # and east of this x
HOLD_X, HOLD_Y = 4.0, 8.0   # held: the roof west of this x or south of this y
HOLE_PAD = 0.45        # held: within this of the sky hole, m
VIS_NZ, NEAR_OUT = -0.3, 2.5   # seen: the underside (vertex normal z below VIS_NZ) less than NEAR_OUT m outside the plan line
HIDDEN_WEIGHT = 0.05   # the one-ring weight of a vertex players do not see
COT = (1e-3, 5.0)      # cotangent weights clamped to this
FLOOR_IN, FLOOR_BELOW, FLOOR_Z, FLOOR_SPRING = 1.4, 7.6, 6.1, 50.0
ANCHOR, ANCHOR_IN, ANCHOR_RAMP = 0.02, 1.5, 1.0
ITERS = 40
UNFOLD_ROUNDS, UNFOLD_GROW = 30, 10   # the unfold: at most this many rounds; after UNFOLD_GROW rounds the ring round a turned triangle moves too


# ------------------------------------------------------------------ height fields
def roof_edge(RV, RF):
    """The roof's underside (lowest roof surface above 0.5 m) per cell, its plan cover (holes filled), and per row its east edge going
    east from EDGE_FROM (nan where the row has no roof there)."""
    U = RB.first_above(RB.hits(RV, RF, X0, Y0, CELL, NX, NY), NY, NX, 0.5); cov = ndimage.binary_fill_holes(~np.isnan(U))
    i_s = int((EDGE_FROM - X0) / CELL); edge = np.full(NY, np.nan)
    for j in range(NY):
        if not cov[j, i_s]: continue
        k = np.where(~cov[j, i_s:])[0]; edge[j] = XS[i_s + k[0] - 1] + CELL / 2 if k.size else XS[-1] + CELL / 2
    return U, cov, edge


def first_walls(pieces, wall):
    """Per row: the first cell going east from FACE_FROM whose top (of any piece) is above WALL's top less BAND: its x (the face), its
    owner, the highest top within BAND behind it, and the far side of that run of cells (the body's back)."""
    tops = {p: RB.top_of(RB.hits(*pieces[p], X0, Y0, CELL, NX, NY), NY, NX) for p in pieces if p not in ('P01-ROOF', 'P01-DRESSING', 'P01-FLOOR')}
    names = sorted(tops); st = np.stack([np.where(np.isnan(tops[p]), -np.inf, tops[p]) for p in names]); TOP = st.max(0); own = st.argmax(0)
    bz = np.nanmax(tops[wall]) - BAND
    face = np.full(NY, np.nan); top = np.full(NY, np.nan); back = np.full(NY, np.nan); who = [None] * NY
    for j in range(NY):
        if YS[j] >= FACE_Y_MAX: continue
        k = np.where((XS > FACE_FROM) & (TOP[j] > bz))[0]
        if not k.size: continue
        k0 = k1 = k[0]
        while k1 + 1 < NX and TOP[j, k1 + 1] > bz: k1 += 1
        face[j] = XS[k0] - CELL / 2; back[j] = XS[k1] + CELL / 2; top[j] = float(np.max(TOP[j, k0:k0 + int(BAND / CELL) + 1])); who[j] = names[own[j, k0]]
    return face, top, back, who


def envelope(need, k):
    """Per row, the largest of need_j - k |y - y_j|: at least the need on every row, and no steeper along the rows than k."""
    return np.clip(np.max(need[None, :] - k * np.abs(YS[:, None] - YS[None, :]), axis=1), 0, None)


def targets(RV, RF, pieces, wall):
    """Per row: the draw DX and the drop DZ of the rim strip, and the rows that carry one."""
    U, cov, edge = roof_edge(RV, RF); face, top, back, who = first_walls(pieces, wall)
    ue = np.full(NY, np.nan)
    for j in range(NY):
        if not np.isnan(edge[j]):
            i = int(round((edge[j] - CELL / 2 - X0) / CELL)); ue[j] = np.nanmin(U[j, max(i - 4, 0):i + 1])   # the underside at the edge
    is_w = np.array([w == wall for w in who]); is_c = np.array([w in CHANNEL for w in who])
    wtop = np.nanmax(top[is_w])
    dx = np.zeros(NY); dz = np.zeros(NY)
    ok = is_w & ~np.isnan(edge); dx[ok] = np.clip(face[ok] + OVER - edge[ok], 0, None); dz[ok] = np.clip(ue[ok] - (top[ok] - TUCK), 0, None)
    jn = np.where(ok)[0].max(); last_x = edge[jn] + dx[jn]
    north = (YS > YS[jn]) & (YS <= NORTH_ARM_Y) & ~np.isnan(edge)
    dx[north] = np.clip(last_x - edge[north], 0, None); dz[north] = np.clip(ue[north] - (wtop - TUCK), 0, None)
    oc = is_c & ~np.isnan(edge); dx[oc] = np.maximum(dx[oc], np.clip(face[oc] + OVER - edge[oc], 0, None))
    DX = envelope(dx, SLOPE_X); DZ = envelope(dz, SLOPE_Z); rows = (DX > 1e-3) | (DZ > 1e-3)
    bk = ndimage.maximum_filter1d(np.nan_to_num(back, nan=-np.inf), size=int(round(BACK_ALONG / CELL)), mode='nearest')
    DX = np.where(np.isfinite(bk) & ~np.isnan(edge), np.minimum(DX, np.clip(bk - BACK_IN - edge, 0, None)), DX)
    DX = RB._gauss(DX, ALONG_SMOOTH / CELL, axis=0); DZ = RB._gauss(DZ, ALONG_SMOOTH / CELL, axis=0)
    r = lambda m: [round(float(YS[m].min()), 2), round(float(YS[m].max()), 2)] if m.any() else None
    return edge, DX, DZ, rows, {'rows_y': r(rows), 'wall_rows_y': r(ok), 'north_arm_rows_y': r(north), 'channel_rows_y': r(oc),
                                'wall_top_m': round(float(wtop), 3), 'need_draw_m_max': round(float(dx.max()), 3), 'need_drop_m_max': round(float(dz.max()), 3),
                                'draw_m_max': round(float(DX.max()), 3), 'drop_m_max': round(float(DZ.max()), 3)}


def _plan_cover(Vw, Fw, c=0.025):
    nx, ny = int(25.0 / c), int(27.0 / c)
    cov = ~np.isnan(RB.top_of(RB.hits(Vw, Fw, 0.0, 0.0, c, nx, ny), ny, nx))
    ii = np.clip((Vw[:, 0] / c).astype(int), 0, nx - 1); jj = np.clip((Vw[:, 1] / c).astype(int), 0, ny - 1)
    return cov, ii, jj, c


def rim_dist(Vw, Fw):
    """Per vertex, its plan distance in from the edge of the roof's plan cover (the sky hole's edge included), m."""
    cov, ii, jj, c = _plan_cover(Vw, Fw); return (ndimage.distance_transform_edt(cov) * c)[jj, ii]


def hole_rim(Vw, Fw, pad):
    """Vertices within PAD of the sky hole: the largest open area that the roof's plan cover surrounds."""
    cov, ii, jj, c = _plan_cover(Vw, Fw, 0.05)
    holes = ndimage.binary_fill_holes(cov) & ~cov; lab, n = ndimage.label(holes)
    hole = lab == (np.argmax(np.bincount(lab.ravel())[1:]) + 1); jh, ih = np.nonzero(hole)
    near = (ndimage.distance_transform_edt(~hole) * c)[jj, ii] <= pad
    return near, {'cells': int(hole.sum()), 'x': [round(ih.min() * c, 2), round((ih.max() + 1) * c, 2)], 'y': [round(jh.min() * c, 2), round((jh.max() + 1) * c, 2)]}


# ------------------------------------------------------------------ the deformation
def weld(V, F, tol=1e-5):
    """Vertices at the same place (within tol) made one: (welded vertices, faces on them, each vertex's welded index)."""
    q = np.round(V / tol).astype(np.int64); _, idx, inv = np.unique(q, axis=0, return_index=True, return_inverse=True); inv = inv.ravel()
    return V[idx].copy(), inv[F], inv


def edges_cot(V, F):
    """Undirected edges (i < j) and their cotangent weights, clamped to COT."""
    I, J, W = [], [], []
    for k in range(3):
        i, j, o = F[:, k], F[:, (k + 1) % 3], F[:, (k + 2) % 3]
        a = V[i] - V[o]; b = V[j] - V[o]
        cot = np.einsum('ij,ij->i', a, b) / np.maximum(np.linalg.norm(np.cross(a, b), axis=1), 1e-12)
        I.append(np.minimum(i, j)); J.append(np.maximum(i, j)); W.append(0.5 * cot)
    I = np.concatenate(I); J = np.concatenate(J); W = np.concatenate(W)
    key = I.astype(np.int64) * len(V) + J; u, inv = np.unique(key, return_inverse=True); w = np.bincount(inv.ravel(), W)
    return (u // len(V)).astype(np.int64), (u % len(V)).astype(np.int64), np.clip(w, *COT)


def seen(Vw, Fw, pieces):
    """Per vertex: its one-ring weight (1 seen, HIDDEN_WEIGHT not) and whether players see it."""
    n = np.cross(Vw[Fw[:, 1]] - Vw[Fw[:, 0]], Vw[Fw[:, 2]] - Vw[Fw[:, 0]]); vn = np.zeros_like(Vw)
    for k in range(3): np.add.at(vn, Fw[:, k], n)
    vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
    c, nx, ny = 0.1, 250, 270; T = np.full((ny, nx), -9.0)
    for p in pieces:
        if p in ('P01-ROOF', 'P01-DRESSING', 'P01-FLOOR'): continue
        T = np.fmax(T, np.nan_to_num(RB.top_of(RB.hits(*pieces[p], 0.0, 0.0, c, nx, ny), ny, nx), nan=-9.0))
    ii = np.clip((Vw[:, 0] / c).astype(int), 0, nx - 1); jj = np.clip((Vw[:, 1] / c).astype(int), 0, ny - 1)
    vis = (vn[:, 2] < VIS_NZ) & (RB._room_inside(Vw[:, :2]) > -NEAR_OUT) & ~(T[jj, ii] > Vw[:, 2] + 0.05)
    return np.where(vis, 1.0, HIDDEN_WEIGHT), vis


def arap(Vw, Fw, fixed, handle, P_handle, wv, zfloor, anchor, iters=ITERS):
    """As-rigid-as-possible: the handles at P_handle, the fixed where they are, the rest solved. zfloor: per vertex the lowest z it may
    take (nan: none); anchor: per vertex the weight of its spring to its own height."""
    n = len(Vw); I, J, W = edges_cot(Vw, Fw)
    con = fixed | handle; free = ~con
    a = (wv[I] + wv[J]) * W
    L = sparse.coo_matrix((np.concatenate([-a, -a, a, a]), (np.concatenate([I, J, I, J]), np.concatenate([J, I, I, J]))), shape=(n, n)).tocsr()
    fi = np.where(free)[0]; ci = np.where(con)[0]
    Lff = L[fi][:, fi].tocsc(); Lfc = L[fi][:, ci]; lu = splu(Lff)
    med = float(np.median(Lff.diagonal())); k_floor = FLOOR_SPRING * med
    ka = ANCHOR * med * anchor[fi]; Lz = (Lff + sparse.diags(ka)).tocsc(); lu_z = splu(Lz); za = ka * Vw[fi, 2]
    zt = np.nan_to_num(zfloor[fi], nan=-1e9); act = np.zeros(len(fi), bool)
    P = Vw.copy(); P[handle] = P_handle; E0 = Vw[I] - Vw[J]; R = np.tile(np.eye(3), (n, 1, 1)); hist = []
    for it in range(iters):
        Ri = wv[I, None, None] * R[I] + wv[J, None, None] * R[J]
        t = W[:, None] * np.einsum('kab,kb->ka', Ri, E0)
        b = np.zeros((n, 3)); np.add.at(b, I, t); np.add.at(b, J, -t)
        rhs = b[fi] - Lfc @ P[ci]
        P[fi, 0] = lu.solve(rhs[:, 0]); P[fi, 1] = lu.solve(rhs[:, 1])
        for _ in range(6):   # z: the floor's active set solved again until it holds
            P[fi, 2] = lu_z.solve(rhs[:, 2] + za + np.where(act, k_floor * zt, 0.0))
            new = act | (P[fi, 2] < zt - 1e-3)
            if (new == act).all(): break
            act = new; lu_z = splu((Lz + sparse.diags(np.where(act, k_floor, 0.0))).tocsc())
        E1 = P[I] - P[J]; S = W[:, None, None] * np.einsum('ka,kb->kab', E0, E1)
        Sm = np.zeros((n, 3, 3)); np.add.at(Sm, I, S); np.add.at(Sm, J, S)
        Uu, sv, Vt = np.linalg.svd(Sm)
        Rn = np.einsum('kba,kcb->kac', Vt, Uu); bad = np.linalg.det(Rn) < 0
        if bad.any(): Uu[bad, :, 2] *= -1; Rn[bad] = np.einsum('kba,kcb->kac', Vt[bad], Uu[bad])
        R = Rn
        if it % 10 == 0 or it == iters - 1:
            r = np.linalg.norm(P[I] - P[J], axis=1) / np.maximum(np.linalg.norm(E0, axis=1), 1e-9); m = free[I] & free[J] & (wv[I] == 1.0)
            hist.append({'iter': it, 'seen_edge_ratio_p1_p50_p99_max': [round(float(v), 3) for v in np.percentile(r[m], [1, 50, 99, 100])], 'floor_held': int(act.sum())})
    return P, hist


def unfold(V0, P, F, movable):
    """A triangle turned over (its normal against its rest normal): each of its movable corners takes the mean move of its one-ring
    neighbours, round after round, until none is (after UNFOLD_GROW rounds the ring round it moves too)."""
    I, J, _ = edges_cot(V0, F); n = len(V0)
    A = sparse.coo_matrix((np.ones(2 * len(I)), (np.r_[I, J], np.r_[J, I])), shape=(n, n)).tocsr(); deg = np.maximum(np.asarray(A.sum(1)).ravel(), 1)
    n0 = np.cross(V0[F[:, 1]] - V0[F[:, 0]], V0[F[:, 2]] - V0[F[:, 0]]); P = P.copy(); hist = []
    for r in range(UNFOLD_ROUNDS):
        n1 = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); fl = (n0 * n1).sum(1) < 0; hist.append(int(fl.sum()))
        if not fl.any(): break
        v = np.zeros(n, bool); v[F[fl].ravel()] = True
        if r >= UNFOLD_GROW: v |= (A @ v.astype(float)) > 0
        v &= movable; D = P - V0; P[v] = V0[v] + ((A @ D) / deg[:, None])[v]
    return P, hist


def seen_report(V0, V1, F, vis):
    """Seen underside (every corner seen at rest) that moved: edge length after over before; turned-over triangles, seen and not."""
    n0 = np.cross(V0[F[:, 1]] - V0[F[:, 0]], V0[F[:, 2]] - V0[F[:, 0]]); n1 = np.cross(V1[F[:, 1]] - V1[F[:, 0]], V1[F[:, 2]] - V1[F[:, 0]])
    tv = vis[F].all(1); mv = np.any(np.abs(V1[F] - V0[F]).max(2) > 1e-6, 1)
    E_ = np.r_[F[tv & mv][:, [0, 1]], F[tv & mv][:, [1, 2]], F[tv & mv][:, [2, 0]]]
    r = np.linalg.norm(V1[E_[:, 0]] - V1[E_[:, 1]], axis=1) / np.maximum(np.linalg.norm(V0[E_[:, 0]] - V0[E_[:, 1]], axis=1), 1e-12)
    flip = mv & ((n0 * n1).sum(1) < 0)
    return {'seen_edges_moved': int(len(r)), 'their_length_after_over_before_p1_p50_p99_p999_max': [round(float(v), 3) for v in np.percentile(r, [1, 50, 99, 99.9, 100])],
            'over_1_3': int((r > 1.3).sum()), 'turned_over_seen': int((flip & tv).sum()), 'turned_over_not_seen': int((flip & ~tv).sum())}


def draw_rim(RV, RF, pieces, wall='P01-NE'):
    """RV, RF: the roof (world positions, triangles); pieces: {name: (V, F)} the other pieces as they stand. -> (the roof drawn, report)."""
    edge, DX, DZ, rows, rep_t = targets(RV, RF, pieces, wall)
    Vw, Fw, inv = weld(RV, RF)
    jj = np.clip(((Vw[:, 1] - Y0) / CELL).astype(int), 0, NY - 1); inrow = (Vw[:, 1] >= Y0) & (Vw[:, 1] < Y0 + NY * CELL) & rows[jj]
    es = edge.copy(); ok = ~np.isnan(es); es[ok] = RB._gauss(np.interp(YS, YS[ok], es[ok]), EDGE_SMOOTH / CELL, axis=0)[ok]; e = es[jj]
    handle = inrow & ~np.isnan(e) & (rim_dist(Vw, Fw) <= RIM_STRIP) & (Vw[:, 0] > RIM_X_MIN) & (Vw[:, 0] >= e - RIM_STRIP - 1.0)
    P_h = Vw[handle].copy(); P_h[:, 0] += np.interp(Vw[handle, 1], YS, DX); P_h[:, 2] -= np.interp(Vw[handle, 1], YS, DZ)
    near_hole, rep_h = hole_rim(Vw, Fw, HOLE_PAD)
    fixed = ((Vw[:, 0] < HOLD_X) | (Vw[:, 1] < HOLD_Y) | near_hole) & ~handle
    wv, vis = seen(Vw, Fw, pieces)
    depth = RB._room_inside(Vw[:, :2])
    deep = (depth >= FLOOR_IN) & (Vw[:, 2] < FLOOR_BELOW); zfloor = np.where(deep, np.minimum(Vw[:, 2], FLOOR_Z), np.nan)
    anchor = np.clip((depth - ANCHOR_IN) / ANCHOR_RAMP + 1.0, 0, 1) * (Vw[:, 2] < FLOOR_BELOW)
    Pw, hist = arap(Vw, Fw, fixed, handle, P_h, wv, zfloor, anchor)
    rep_a = seen_report(Vw, Pw, Fw, vis)
    Pw, unf = unfold(Vw, Pw, Fw, ~(fixed | handle))
    RV1 = Pw[inv]
    rep = {'rule': 'rule 8 (plate01_roof_draw.py): the rim drawn out over the wall and down onto its top, as rigid as possible',
           'targets': rep_t, 'welded_vertices': int(len(Vw)), 'of_vertices': int(len(RV)), 'handles': int(handle.sum()), 'held': int(fixed.sum()),
           'free': int((~fixed & ~handle).sum()), 'seen': int(vis.sum()), 'sky_hole': rep_h, 'floor_on': int(deep.sum()), 'solve': hist,
           'after_the_solve': rep_a, 'unfold_turned_over_by_round': unf, 'after_the_unfold': seen_report(Vw, Pw, Fw, vis),
           'moved_m_max': round(float(np.linalg.norm(Pw - Vw, axis=1).max()), 3)}
    return RV1, rep


if __name__ == '__main__':
    import time
    import plate01_kit_watertight as WT, plate01_normal_breaks as NB
    kit_dir, wall, out = sys.argv[1], sys.argv[2], sys.argv[3]

    def load(path):
        J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, off = [], [], 0
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
                M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(F + off); off += len(P)
        return np.vstack(Ps), np.vstack(Fs)
    kit = json.load(open(os.path.join(kit_dir, 'kit.json')))
    pieces = {p: load(os.path.join(kit_dir, p + '.glb')) for p in kit['pieces'] if p not in ('P01-ROOF', 'P01-DRESSING', 'P01-FLOOR')}
    RV, RF = load(os.path.join(kit_dir, 'P01-ROOF.glb')); t = time.time()
    RV1, rep = draw_rim(RV, RF, pieces, wall); rep['seconds'] = round(time.time() - t, 1)
    json.dump(rep, open(out, 'w'), indent=1); print(json.dumps(rep)[:2000])
