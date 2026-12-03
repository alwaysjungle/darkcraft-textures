#!/usr/bin/env python3
"""The exact smallest distance between two triangle meshes, and the two points where it is reached. Pure numpy.
For two triangle sets that do not cross, the smallest distance between them is reached at a vertex of one and a point on a triangle
of the other, or between an edge of one and an edge of the other; where an edge of one passes through a triangle of the other the
meshes cross, and the distance is 0. So: every vertex of each against every triangle of the other (closest point on a triangle:
the projection onto its plane when that falls inside, else the nearest point on its three sides), every edge against every edge
(closest points of two segments), and every edge against every triangle of the other (segment through triangle).
Used by plate01_prop_shading.py (the builder keeps the coded props' contacts with it) and by road step 5's props_contact.py.
    mesh_gap(V1, F1, V2, F2) -> (distance, point on mesh 1, point on mesh 2)
    near(boxes, box, reach) -> which boxes come within reach of box
"""
import numpy as np

EPS = 1e-30

def _seg_closest(P, U, V):
    d = V - U; t = np.clip(((P - U) * d).sum(-1) / np.maximum((d * d).sum(-1), EPS), 0.0, 1.0)
    return U + d * t[..., None]

def point_tri(P, A, B, C):
    """For each row: the point of triangle (A, B, C) nearest to P (all (k, 3)), and its distance."""
    n = np.cross(B - A, C - A); nn = (n * n).sum(1); ok = nn > 1e-24
    Pp = P - n * (((P - A) * n).sum(1) / np.where(ok, nn, 1.0))[:, None]
    inside = ok & ((np.cross(B - A, Pp - A) * n).sum(1) >= 0) & ((np.cross(C - B, Pp - B) * n).sum(1) >= 0) & ((np.cross(A - C, Pp - C) * n).sum(1) >= 0)
    Q = np.where(inside[:, None], Pp, A); D = np.where(inside, np.linalg.norm(P - Pp, axis=1), np.inf)
    for U, V in ((A, B), (B, C), (C, A)):
        q = _seg_closest(P, U, V); d = np.linalg.norm(P - q, axis=1); m = d < D; Q[m] = q[m]; D[m] = d[m]
    return Q, D

def seg_seg(P1, Q1, P2, Q2):
    """For each row: the closest points of segments P1-Q1 and P2-Q2 (Ericson, Real-Time Collision Detection 5.1.9), and their distance."""
    d1, d2, r = Q1 - P1, Q2 - P2, P1 - P2
    a, e, f = (d1 * d1).sum(1), (d2 * d2).sum(1), (d2 * r).sum(1); c, b = (d1 * r).sum(1), (d1 * d2).sum(1); den = a * e - b * b
    s = np.where(den > EPS, np.clip((b * f - c * e) / np.where(den > EPS, den, 1.0), 0, 1), 0.0)
    t = (b * s + f) / np.where(e > EPS, e, 1.0)
    s = np.where(t < 0, np.clip(-c / np.where(a > EPS, a, 1.0), 0, 1), np.where(t > 1, np.clip((b - c) / np.where(a > EPS, a, 1.0), 0, 1), s)); t = np.clip(t, 0, 1)
    s = np.where(a <= EPS, 0.0, s); t = np.where(a <= EPS, np.clip(f / np.where(e > EPS, e, 1.0), 0, 1), t)
    C1, C2 = P1 + d1 * s[:, None], P2 + d2 * t[:, None]
    return C1, C2, np.linalg.norm(C1 - C2, axis=1)

def seg_tri(P, Q, A, B, C):
    """For each row: whether segment P-Q passes through triangle (A, B, C) (Moller-Trumbore), and where."""
    D = Q - P; e1, e2 = B - A, C - A; h = np.cross(D, e2); a = (e1 * h).sum(1); ok = np.abs(a) > 1e-20; f = 1.0 / np.where(ok, a, 1.0)
    s = P - A; u = f * (s * h).sum(1); q = np.cross(s, e1); v = f * (D * q).sum(1); t = f * (e2 * q).sum(1)
    return ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t >= 0) & (t <= 1), P + D * t[:, None]

def edges(F):
    E = np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), axis=1); return np.unique(E, axis=0)

def _pairs(n, m, chunk=400000):
    """Row index pairs (i over n, j over m), in chunks of at most chunk pairs."""
    step = max(1, chunk // max(m, 1))
    for i0 in range(0, n, step):
        i = np.arange(i0, min(n, i0 + step)); yield np.repeat(i, m), np.tile(np.arange(m), len(i))

def mesh_gap(V1, F1, V2, F2):
    """The smallest distance between triangle meshes (V1, F1) and (V2, F2), with the point on each where it is reached."""
    V1, V2 = np.asarray(V1, np.float64), np.asarray(V2, np.float64); F1, F2 = np.asarray(F1, np.int64), np.asarray(F2, np.int64)
    best = [np.inf, None, None]
    def take(d, p1, p2):
        k = int(np.argmin(d))
        if d[k] < best[0]: best[:] = [float(d[k]), p1[k], p2[k]]
    E1, E2 = edges(F1), edges(F2)
    for flip, (Va, Fa, Ea, Vb, Fb) in enumerate(((V1, F1, E1, V2, F2), (V2, F2, E2, V1, F1))):
        used = np.unique(Fa)
        for i, j in _pairs(len(used), len(Fb)):   # vertices of one against triangles of the other
            P = Va[used[i]]; Q, d = point_tri(P, Vb[Fb[j, 0]], Vb[Fb[j, 1]], Vb[Fb[j, 2]]); take(d, *((Q, P) if flip else (P, Q)))
        for i, j in _pairs(len(Ea), len(Fb)):   # edges of one through triangles of the other: the meshes cross
            hit, X = seg_tri(Va[Ea[i, 0]], Va[Ea[i, 1]], Vb[Fb[j, 0]], Vb[Fb[j, 1]], Vb[Fb[j, 2]])
            if hit.any(): k = int(np.argmax(hit)); best[:] = [0.0, X[k], X[k]]; return tuple(best)
    for i, j in _pairs(len(E1), len(E2)):   # edges against edges
        C1, C2, d = seg_seg(V1[E1[i, 0]], V1[E1[i, 1]], V2[E2[j, 0]], V2[E2[j, 1]]); take(d, C1, C2)
    return tuple(best)

def box(V):
    V = np.asarray(V, np.float64); return V.min(0), V.max(0)

def box_gap(b1, b2):
    return float(np.linalg.norm(np.maximum(0.0, np.maximum(b2[0] - b1[1], b1[0] - b2[1]))))

def near(boxes, b, reach):
    """The indices of boxes (a list of (min, max)) that come within reach of box b."""
    return [i for i, x in enumerate(boxes) if box_gap(x, b) <= reach]

if __name__ == '__main__':   # a check against brute force on random triangles
    rng = np.random.default_rng(3); worst = 0.0
    for trial in range(300):
        V1 = rng.normal(size=(6, 3)); V2 = rng.normal(size=(6, 3)) + rng.normal(size=3) * rng.uniform(0, 4); F1 = np.array([[0, 1, 2], [3, 4, 5]]); F2 = F1.copy()
        d, p1, p2 = mesh_gap(V1, F1, V2, F2)
        uv = np.array([(u, v) for u in np.linspace(0, 1, 41) for v in np.linspace(0, 1, 41) if u + v <= 1])
        S = lambda V, F: np.vstack([V[f[0]] + np.outer(uv[:, 0], V[f[1]] - V[f[0]]) + np.outer(uv[:, 1], V[f[2]] - V[f[0]]) for f in F])
        A, B = S(V1, F1), S(V2, F2); bf = min(np.linalg.norm(A[i] - B, axis=1).min() for i in range(len(A)))
        assert d <= bf + 1e-9, (trial, d, bf); assert abs(np.linalg.norm(p1 - p2) - d) < 1e-9 or d == 0.0
        worst = max(worst, bf - d)
    print('ok: never above the sampled brute force; largest amount below it', round(worst, 4), '(the brute force samples a 41-step grid)')
