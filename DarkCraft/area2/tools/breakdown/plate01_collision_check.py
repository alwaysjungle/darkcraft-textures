#!/usr/bin/env python3
"""Independent check of the Plate 01 collision meshes, without Blender (numpy, scipy and Pillow only).

It reads the GLBs itself (kit/P01-*.glb and kit/collision/P01-*_COL.glb; glTF is Y-up, the kit is Z-up: x, y, z -> x, -z, y)
and measures, with its own code and its own random samples:
  1. surface fit: N area-weighted samples on each render mesh, exact distance to the nearest collision triangle;
  2. the collision files themselves: triangles, vertices, welded or not, open and non-manifold edges, tiny triangles, and how much
     of the collision surface faces the same way as the render surface next to it (two-sided or not, a collision mesh should face out);
  3. walking: the kit's walk grid rule (kit/walk_grid.json, its note) applied to the collision meshes and to the render meshes
     (both without the roof and the dressing, as walk_grid.json), compared with walk_grid.json on the cells a player can reach (the scorecard's flood: from x 12, y 12,
     4-neighbour, steps up under 0.55 m) and on every grid cell under 1.6 m;
  4. sealing: horizontal rays at 0.5, 1.0, 1.5 and 2.0 m from every reachable metre of floor, 32 directions each. Where the render
     surface stops a ray, the collision must stop it too: a leak is a ray that runs on 1 m or more past the render surface (a hole
     in the collision), and the share stopped within 0.25 m of the render surface is reported as well.
For the dressing, the fit is on the whole piece (every object), with a breakdown by kind, and the brass wire frame must block: horizontal
rays across it from both sides, every 5 cm along it and every 5 cm of height, must be stopped before they cross the strands.
Each collision file's topology is reported too: welded or not, open and non-manifold edges, and whether the faces agree across every edge.
Writes a JSON report and a map of the walking comparison (PNG).

    python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py OUT_DIR [--samples 20000] [--seed 7]
"""
import argparse, glob, json, math, os, struct, sys, time
from collections import deque
import numpy as np

KIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'breakdown', 'plate01', 'Map_Pieces', 'kit')
KIT = os.path.normpath(KIT)

# ---------------------------------------------------------------- GLB reading
CT = {5126: np.float32, 5125: np.uint32, 5123: np.uint16, 5121: np.uint8}
NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

def quat_mat(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])

def node_matrix(nd):
    if 'matrix' in nd: return np.array(nd['matrix'], float).reshape(4, 4).T
    M = np.eye(4); R = quat_mat(nd.get('rotation', [0, 0, 0, 1])); S = np.diag(nd.get('scale', [1, 1, 1]))
    M[:3, :3] = R @ S; M[:3, 3] = nd.get('translation', [0, 0, 0]); return M

# the kinds of object in the dressing, by words in their names. Every object of the dressing has collision and its fit is measured on the
# whole piece; the kinds give the breakdown (and the wire frame, its strands and pegs, gets its own blocking test)
DRESSING_KINDS = {'husk': ('doll husk',), 'clay post': ('clay post',), 'wire frame': ('brass wire', 'brass peg'), 'candle': ('candle stub', 'flame'),
                  'fungus': ('amber fungus',), 'roots': ('hanging roots',)}

def read_glb(path, only=None):
    """All triangles of a GLB in kit space (Z-up): V (n, 3) float64, F (m, 3) int64. only: words a node name must contain for its mesh (and those under it) to count."""
    b = open(path, 'rb').read(); assert b[:4] == b'glTF', path
    n = struct.unpack('<I', b[12:16])[0]; J = json.loads(b[20:20 + n]); off = 20 + n + (-n) % 4
    blen = struct.unpack('<I', b[off:off + 4])[0]; BIN = b[off + 8:off + 8 + blen]
    def acc(i):
        a = J['accessors'][i]; bv = J['bufferViews'][a['bufferView']]; dt = np.dtype(CT[a['componentType']]); k = NC[a['type']]
        start = bv.get('byteOffset', 0) + a.get('byteOffset', 0); stride = bv.get('byteStride', 0) or dt.itemsize * k
        raw = np.frombuffer(BIN, np.uint8, count=stride * (a['count'] - 1) + dt.itemsize * k, offset=start)
        out = np.lib.stride_tricks.as_strided(raw, (a['count'], dt.itemsize * k), (stride, 1)).copy().view(dt).reshape(a['count'], k)
        return out
    Vs, Fs, base = [], [], 0
    def walk(ni, parent, keep):
        nd = J['nodes'][ni]; M = parent @ node_matrix(nd); keep = keep or only is None or any(o in nd.get('name', '') for o in only)
        nonlocal base
        if 'mesh' in nd and keep:
            for p in J['meshes'][nd['mesh']]['primitives']:
                if p.get('mode', 4) != 4: continue
                P = acc(p['attributes']['POSITION']).astype(np.float64); P = P @ M[:3, :3].T + M[:3, 3]
                I = acc(p['indices']).ravel().astype(np.int64) if 'indices' in p else np.arange(len(P))
                Vs.append(P); Fs.append(I.reshape(-1, 3) + base); base += len(P)
        for c in nd.get('children', []): walk(c, M, keep)
    for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni, np.eye(4), False)
    V = np.vstack(Vs); F = np.vstack(Fs)
    V = np.stack([V[:, 0], -V[:, 2], V[:, 1]], 1)   # glTF Y-up -> kit Z-up (as Blender's importer)
    return V, F, J

# ---------------------------------------------------------------- geometry helpers
def tri_normals(V, F):
    n = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]); a = np.linalg.norm(n, axis=1)
    return n / np.maximum(a, 1e-20)[:, None], 0.5 * a

def sample_surface(V, F, n, rng):
    N, A = tri_normals(V, F); t = rng.choice(len(F), n, p=A / A.sum()); r1, r2 = rng.random(n), rng.random(n); s = np.sqrt(r1)
    P = (1 - s)[:, None] * V[F[t, 0]] + (s * (1 - r2))[:, None] * V[F[t, 1]] + (s * r2)[:, None] * V[F[t, 2]]
    return P, N[t]

def point_tri_dist(P, A, B, C, chunk=192):
    """Exact distance from each point to the nearest triangle (brute force, chunked); also the index of that triangle."""
    AB, AC = B - A, C - A; Nn = np.cross(AB, AC); nl = np.linalg.norm(Nn, axis=1); ok = nl > 1e-14; Nu = Nn / np.maximum(nl, 1e-20)[:, None]
    d00, d01, d11 = (AB * AB).sum(1), (AB * AC).sum(1), (AC * AC).sum(1); den = d00 * d11 - d01 * d01; den = np.where(np.abs(den) < 1e-30, 1e-30, den)
    E = [(A, B - A), (B, C - B), (C, A - C)]; EL = [np.maximum((e * e).sum(1), 1e-30) for _, e in E]
    best = np.empty(len(P)); arg = np.empty(len(P), np.int64)
    for s in range(0, len(P), chunk):
        p = P[s:s + chunk][:, None, :]; ap = p - A[None]
        hd = (ap * Nu[None]).sum(2); q = ap - hd[..., None] * Nu[None]
        d20, d21 = (q * AB[None]).sum(2), (q * AC[None]).sum(2); v = (d11[None] * d20 - d01[None] * d21) / den[None]; w = (d00[None] * d21 - d01[None] * d20) / den[None]
        inside = ok[None] & (v >= 0) & (w >= 0) & (v + w <= 1); dist = np.where(inside, np.abs(hd), np.inf)
        for (o, e), el in zip(E, EL):
            t = np.clip(((p - o[None]) * e[None]).sum(2) / el[None], 0, 1); c = o[None] + t[..., None] * e[None]
            dist = np.minimum(dist, np.linalg.norm(p - c, axis=2))
        arg[s:s + chunk] = dist.argmin(1); best[s:s + chunk] = dist[np.arange(len(dist)), arg[s:s + chunk]]
    return best, arg

def topology(V, F, weld=1e-5):
    key = np.round(V / weld).astype(np.int64); _, inv = np.unique(key, axis=0, return_inverse=True); inv = inv.ravel(); Fw = inv[F]
    E = np.sort(np.concatenate([Fw[:, [0, 1]], Fw[:, [1, 2]], Fw[:, [2, 0]]]), 1); _, cnt = np.unique(E, axis=0, return_counts=True)
    _, A = tri_normals(V, F)
    H = np.concatenate([Fw[:, [0, 1]], Fw[:, [1, 2]], Fw[:, [2, 0]]]); _, hc = np.unique(H, axis=0, return_counts=True)   # directed edges: two faces using one the same way disagree
    return {'triangles': int(len(F)), 'vertices_in_file': int(len(V)), 'distinct_positions': int(inv.max() + 1),
            'shares_vertices': bool(len(V) <= 1.05 * (inv.max() + 1)), 'open_edges': int((cnt == 1).sum()), 'non_manifold_edges': int((cnt > 2).sum()),
            'edges_used_twice_in_one_direction': int((hc > 1).sum()), 'closed_and_coherently_oriented': bool((cnt == 2).all() and (hc == 1).all()),
            'triangles_under_1_cm2': int((A < 1e-4).sum()), 'collapsed_triangles': int(((Fw[:, 0] == Fw[:, 1]) | (Fw[:, 1] == Fw[:, 2]) | (Fw[:, 2] == Fw[:, 0])).sum())}

# ---------------------------------------------------------------- the kit's walk grid rule
class Caster:
    def __init__(self, V, F, x0, y0, cell, nx, ny):
        self.A, self.B, self.C = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]; self.N, _ = tri_normals(V, F)
        self.x0, self.y0, self.cell, self.nx, self.ny = x0, y0, cell, nx, ny
        T = np.stack([self.A, self.B, self.C], 1); lo, hi = T.min(1), T.max(1); self.lo, self.hi = lo, hi
        i0 = np.ceil((lo[:, 0] - x0) / cell - 0.5).astype(int); i1 = np.floor((hi[:, 0] - x0) / cell - 0.5).astype(int)
        j0 = np.ceil((lo[:, 1] - y0) / cell - 0.5).astype(int); j1 = np.floor((hi[:, 1] - y0) / cell - 0.5).astype(int)
        self.bins = [[] for _ in range(nx * ny)]
        for t in np.nonzero((i1 >= max(i0.min(), 0)) & (j1 >= 0))[0]:
            for j in range(max(j0[t], 0), min(j1[t], ny - 1) + 1):
                for i in range(max(i0[t], 0), min(i1[t], nx - 1) + 1): self.bins[j * nx + i].append(t)
        self.bins = [np.array(b, np.int64) for b in self.bins]

    def column(self, j, i):
        """Heights and normals of every triangle crossing the vertical line through cell (j, i)'s centre."""
        x, y = self.x0 + (i + 0.5) * self.cell, self.y0 + (j + 0.5) * self.cell; t = self.bins[j * self.nx + i]
        if len(t) == 0: return np.zeros(0), np.zeros((0, 3))
        a, b, c = self.A[t], self.B[t], self.C[t]
        d = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1]); ok = np.abs(d) > 1e-14; d = np.where(ok, d, 1)
        u = ((b[:, 0] - x) * (c[:, 1] - y) - (c[:, 0] - x) * (b[:, 1] - y)) / d; v = ((c[:, 0] - x) * (a[:, 1] - y) - (a[:, 0] - x) * (c[:, 1] - y)) / d; w = 1 - u - v
        eps = -1e-9; m = ok & (u >= eps) & (v >= eps) & (w >= eps)
        z = u * a[:, 2] + v * b[:, 2] + w * c[:, 2]
        return z[m], self.N[t[m]]

    def ray(self, o, d, maxd):
        """Nearest hit of a ray (two-sided, as Blender's BVHTree): (distance, triangle normal) or None."""
        near = np.all((self.lo <= np.maximum(o, o + d * maxd) + 1e-6) & (self.hi >= np.minimum(o, o + d * maxd) - 1e-6), axis=1)
        if not near.any(): return None
        a, b, c = self.A[near], self.B[near], self.C[near]; e1, e2 = b - a, c - a; pv = np.cross(d, e2); det = (e1 * pv).sum(1)
        ok = np.abs(det) > 1e-14; inv = 1 / np.where(ok, det, 1); tv = o - a; u = (tv * pv).sum(1) * inv; qv = np.cross(tv, e1)
        v = (qv * d).sum(1) * inv; t = (qv * e2).sum(1) * inv; m = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t >= 0) & (t <= maxd)
        if not m.any(): return None
        k = np.nonzero(m)[0][t[m].argmin()]; return t[k], self.N[np.nonzero(near)[0][k]]

    def grid(self):
        H = np.full((self.ny, self.nx), np.nan)
        for j in range(self.ny):
            for i in range(self.nx):
                z, n = self.column(j, i)
                top = z[(z <= 12.0) & (z >= 12.0 - 30.0)]
                if len(top) == 0: continue
                g = top.max()
                if g > 1.6:
                    k = np.nonzero((z <= 2.2) & (z >= 2.2 - 5.0))[0]
                    if len(k):
                        k = k[z[k].argmax()]; zl, nl = z[k], n[k]
                        above = z[(z >= zl + 0.05) & (z <= zl + 0.05 + 1.8)]
                        if nl[2] > 0.5 and zl < 1.6 and len(above) == 0:
                            x, y = self.x0 + (i + 0.5) * self.cell, self.y0 + (j + 0.5) * self.cell; o = np.array([x, y, zl + 1.0]); n_hit = n_back = 0
                            for a in range(0, 360, 45):
                                d = np.array([math.cos(math.radians(a)), math.sin(math.radians(a)), 0.0]); h = self.ray(o, d, 6.0)
                                if h is not None: n_hit += 1; n_back += float(h[1] @ d) > 0
                            if n_hit == 0 or n_back / n_hit < 0.5: g = zl
                H[j, i] = g
        return H

def reachable(H, cell):
    walk = (H < 1.6) & ~np.isnan(H); seen = np.zeros_like(walk); s = (int(12.0 / cell), int(12.0 / cell)); q = deque([s]); seen[s] = True
    while q:
        j, i = q.popleft()
        for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            a, b = j + dj, i + di
            if 0 <= a < H.shape[0] and 0 <= b < H.shape[1] and walk[a, b] and not seen[a, b] and H[a, b] - H[j, i] < 0.55: seen[a, b] = True; q.append((a, b))
    return walk, seen

def compare(Hc, Hr, walk, seen, tol=0.05):
    d = np.abs(Hc - Hr); okc = (d <= tol)
    return {'reachable_cells': int(seen.sum()), 'reachable_within_5_cm': round(float(okc[seen].mean()), 4), 'reachable_cells_off': int((~okc[seen]).sum()),
            'walkable_cells': int(walk.sum()), 'within_5_cm': round(float(okc[walk].mean()), 4), 'cells_off': int((~okc[walk]).sum())}

# ---------------------------------------------------------------- sealing: horizontal rays against plane slices of the meshes
def slice_segments(V, F, z0):
    """Where the triangles cross the plane z = z0: 2D segments (start, end), one per crossing triangle, and that triangle's |nz|."""
    T = V[F]; s = T[:, :, 2] - z0; m = (s.min(1) < 0) & (s.max(1) > 0); T, s = T[m], s[m]; pts = []
    n = np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]); nz = np.abs(n[:, 2]) / np.maximum(np.linalg.norm(n, axis=1), 1e-20)
    for a, b in ((0, 1), (1, 2), (2, 0)):
        cr = (s[:, a] < 0) != (s[:, b] < 0); t = np.where(cr, s[:, a] / np.where(cr, s[:, a] - s[:, b], 1), np.nan)
        pts.append(np.where(cr[:, None], T[:, a, :2] + t[:, None] * (T[:, b, :2] - T[:, a, :2]), np.nan))
    P = np.stack(pts, 1); good = ~np.isnan(P[:, :, 0]); keep = good.sum(1) >= 2
    first = np.argmax(good, 1); last = 2 - np.argmax(good[:, ::-1], 1); idx = np.arange(len(P))
    S = np.stack([P[idx, first], P[idx, last]], 1)[keep]
    return S, nz[keep]

def ray_hits_2d(O, D, S, maxd=40.0, chunk=64):
    """Nearest hit of each 2D ray (origin O, unit direction D) on segments S: distance (inf where none) and segment index (-1)."""
    out = np.full(len(O), np.inf); arg = np.full(len(O), -1)
    if len(S) == 0: return out, arg
    p, e = S[:, 0], S[:, 1] - S[:, 0]
    for s in range(0, len(O), chunk):
        o, d = O[s:s + chunk, None, :], D[s:s + chunk, None, :]; den = d[..., 0] * e[None, :, 1] - d[..., 1] * e[None, :, 0]
        w = p[None] - o; ok = np.abs(den) > 1e-12; den = np.where(ok, den, 1)
        t = (w[..., 0] * e[None, :, 1] - w[..., 1] * e[None, :, 0]) / den; u = (w[..., 0] * d[..., 1] - w[..., 1] * d[..., 0]) / den
        t = np.where(ok & (t > 1e-6) & (t <= maxd) & (u >= 0) & (u <= 1), t, np.inf); k = t.argmin(1); v = t[np.arange(len(t)), k]
        out[s:s + chunk] = v; arg[s:s + chunk] = np.where(np.isfinite(v), k, -1)
    return out, arg

def sealing(rend, cols, H, seen, cell, x0=0.0, y0=0.0, heights=(0.5, 1.0, 1.5, 2.0), ndir=32, step=4):
    """Rays that the render stops on a wall-like surface (steeper than 45 degrees) must be stopped by the collision too. Rays that meet
    the render on a gentler slope run nearly along it (a 3 cm height offset there moves the hit by decimetres), so they are counted apart."""
    ang = np.radians(np.arange(ndir) * 360.0 / ndir); D1 = np.stack([np.cos(ang), np.sin(ang)], 1)
    res = {'rays': 0, 'render_stops_on_walls': 0, 'leaks_1m': 0, 'within_0_25_m': 0, 'collision_stops_0_25_m_early': 0, 'render_stops_on_slopes': 0, 'slope_rays_running_on_1m': 0}; where = []
    js, is_ = np.nonzero(seen); sel = (js % step == 0) & (is_ % step == 0); js, is_ = js[sel], is_[sel]
    for z0 in heights:
        g = H[js, is_]; ok = g <= z0 - 0.25
        if not ok.any(): continue
        O1 = np.stack([x0 + (is_[ok] + 0.5) * cell, y0 + (js[ok] + 0.5) * cell], 1); O = np.repeat(O1, ndir, 0); D = np.tile(D1, (len(O1), 1))
        R = [slice_segments(V, F, z0) for V, F in rend]; Sr, Nr = np.vstack([r[0] for r in R]), np.concatenate([r[1] for r in R])
        Sc = np.vstack([slice_segments(V, F, z0)[0] for V, F in cols])
        dr, kr = ray_hits_2d(O, D, Sr); dc, _ = ray_hits_2d(O, D, Sc); st = np.isfinite(dr); wall = st & (Nr[np.maximum(kr, 0)] < 0.7071); slope = st & ~wall
        leak = wall & (dc > dr + 1.0); res['rays'] += len(O); res['render_stops_on_walls'] += int(wall.sum()); res['leaks_1m'] += int(leak.sum())
        res['within_0_25_m'] += int((wall & (np.abs(dc - dr) <= 0.25)).sum()); res['collision_stops_0_25_m_early'] += int((wall & (dc < dr - 0.25)).sum())
        res['render_stops_on_slopes'] += int(slope.sum()); res['slope_rays_running_on_1m'] += int((slope & (dc > dr + 1.0)).sum())
        for k in np.nonzero(leak)[0][:400]:
            hp = O[k] + D[k] * dr[k]; where.append([round(float(O[k][0]), 2), round(float(O[k][1]), 2), z0, round(float(hp[0]), 2), round(float(hp[1]), 2), round(float(dr[k]), 2), None if not np.isfinite(dc[k]) else round(float(dc[k]), 2)])
    w = max(res['render_stops_on_walls'], 1); res['leak_share'] = round(res['leaks_1m'] / w, 5); res['within_0_25_m_share'] = round(res['within_0_25_m'] / w, 4)
    res['leaks_from_x_y_z_to_render_hit_x_y_render_m_collision_m'] = where
    return res

# ---------------------------------------------------------------- the wire frame must block
def frame_blocking(Vc, Fc, Pw, step=0.05, reach=0.6):
    """Horizontal rays across the brass wire frame from both sides: every 5 cm along it (between the strands' ends) and every 5 cm of
    height from 5 cm to the top strand. A ray is blocked when the collision stops it before it has crossed the strands' plane by 2 cm."""
    c = Pw.mean(0); X = Pw - c; n = np.linalg.svd(X, full_matrices=False)[2][2]; n = np.array([n[0], n[1], 0.0]); n /= np.linalg.norm(n)
    u = np.cross([0.0, 0.0, 1.0], n); s_ = X @ u; zs = np.arange(0.05, Pw[:, 2].max() + 1e-9, step); ss = np.arange(s_.min() + 0.01, s_.max() - 0.01 + 1e-9, step)
    cast = Caster(Vc, Fc, 0.0, 0.0, 1.0, 1, 1); total = blocked = 0; gaps = []
    for side in (1.0, -1.0):
        for sv in ss:
            for z in zs:
                o = c + u * sv + n * side * reach; o[2] = z; h = cast.ray(o, -side * n, reach + 1.0); total += 1
                if h is not None and h[0] <= reach + 0.02: blocked += 1
                elif len(gaps) < 50: gaps.append([round(float(o[0]), 2), round(float(o[1]), 2), round(float(z), 2), None if h is None else round(float(h[0]), 2)])
    return {'rays': total, 'blocked': blocked, 'share_blocked': round(blocked / max(total, 1), 4), 'along_frame_m': round(float(ss.max() - ss.min()), 2),
            'heights_m': [round(float(zs.min()), 2), round(float(zs.max()), 2)], 'strand_plane_normal_xy': [round(float(n[0]), 3), round(float(n[1]), 3)],
            'unblocked_rays_x_y_z_hit_m': gaps}

# ---------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser(); ap.add_argument('out'); ap.add_argument('--samples', type=int, default=20000); ap.add_argument('--seed', type=int, default=7)
    ap.add_argument('--no-render-grid', action='store_true', help='skip recomputing the render walk grid (the slow part)')
    a = ap.parse_args(); os.makedirs(a.out, exist_ok=True); rng = np.random.default_rng(a.seed); t0 = time.time()
    G = json.load(open(os.path.join(KIT, 'walk_grid.json'))); Hr = np.array([np.nan if v is None else v for v in G['h']], float).reshape(G['ny'], G['nx'])
    rep = {'tool': 'plate01_collision_check.py (numpy; no Blender)', 'samples_per_piece': a.samples, 'seed': a.seed, 'pieces': {}}
    cols, rends = {}, {}
    for cp in sorted(glob.glob(os.path.join(KIT, 'collision', 'P01-*_COL.glb'))):
        pid = os.path.basename(cp)[:-8]; Vc, Fc, _ = read_glb(cp); Vr, Fr, _ = read_glb(os.path.join(KIT, pid + '.glb'))   # the whole piece, every object in it
        cols[pid] = (Vc, Fc); rends[pid] = (Vr, Fr)
        P, Nr = sample_surface(Vr, Fr, a.samples, rng); d, k = point_tri_dist(P, Vc[Fc[:, 0]], Vc[Fc[:, 1]], Vc[Fc[:, 2]])
        Nc, Ac = tri_normals(Vc, Fc)
        # facing: for every collision triangle, the render samples whose nearest collision triangle it is; agree = same side
        agree = (Nc[k] * Nr).sum(1) > 0; fa = np.zeros(len(Fc)); fn = np.zeros(len(Fc)); np.add.at(fa, k, agree); np.add.at(fn, k, 1)
        has = fn > 0; facing = float((Ac[has] * (fa[has] / fn[has] >= 0.5)).sum() / Ac[has].sum())
        rep['pieces'][pid] = {'render_triangles': int(len(Fr)), **topology(Vc, Fc), 'within_0_10_m': round(float((d <= 0.10).mean()), 4),
                              'distance_m_p50_p95_p99_max': [round(float(np.percentile(d, q)), 3) for q in (50, 95, 99)] + [round(float(d.max()), 3)],
                              'collision_area_facing_like_render': round(facing, 4)}
        if pid == 'P01-DRESSING':   # the fit above is on the whole dressing; here the same for each kind of object (its own samples), and the wire frame test
            by = {}; _, Ar = tri_normals(Vr, Fr)
            for kd, words in DRESSING_KINDS.items():
                try: Vk, Fk, _ = read_glb(os.path.join(KIT, pid + '.glb'), words)
                except ValueError: continue
                Pk, _ = sample_surface(Vk, Fk, max(2000, a.samples // 5), rng); dk, _ = point_tri_dist(Pk, Vc[Fc[:, 0]], Vc[Fc[:, 1]], Vc[Fc[:, 2]])
                by[kd] = {'render_triangles': int(len(Fk)), 'area_share': round(float(tri_normals(Vk, Fk)[1].sum() / Ar.sum()), 4), 'samples': int(len(Pk)),
                          'within_0_10_m': round(float((dk <= 0.10).mean()), 4), 'distance_m_p95_max': [round(float(np.percentile(dk, 95)), 3), round(float(dk.max()), 3)],
                          'lowest_point_m': round(float(Vk[:, 2].min()), 2)}
            Vw, Fw_, _ = read_glb(os.path.join(KIT, pid + '.glb'), DRESSING_KINDS['wire frame'])
            rep['pieces'][pid].update({'fit_measured_on': 'the whole dressing: every object in it', 'by_kind': by, 'wire_frame_blocking': frame_blocking(Vc, Fc, Vw)})
        np.save(os.path.join(a.out, pid + '_fit_samples.npy'), np.hstack([P, d[:, None]]).astype(np.float32))
        print(pid, rep['pieces'][pid], f'{time.time() - t0:.0f}s', flush=True)
    rep['all_within_2500'] = all(v['triangles'] <= 2500 for v in rep['pieces'].values())
    rep['fit_pass'] = all(v['within_0_10_m'] >= 0.95 for v in rep['pieces'].values())
    # walking
    def merged(dct):
        Vs, Fs, b = [], [], 0
        for pid, (V, F) in sorted(dct.items()):
            if pid in ('P01-ROOF', 'P01-DRESSING'): continue
            Vs.append(V); Fs.append(F + b); b += len(V)
        return np.vstack(Vs), np.vstack(Fs)
    walk, seen = reachable(Hr, G['cell'])
    Hc = Caster(*merged(cols), G['x0'], G['y0'], G['cell'], G['nx'], G['ny']).grid(); np.save(os.path.join(a.out, 'walk_grid_collision_numpy.npy'), Hc)
    rep['walking_collision_vs_walk_grid_json'] = compare(Hc, Hr, walk, seen)
    rep['walking_pass'] = rep['walking_collision_vs_walk_grid_json']['reachable_within_5_cm'] >= 0.98
    tool = os.path.join(KIT, 'collision', 'walk_grid_from_collision.npy')
    if os.path.exists(tool):
        Ht = np.load(tool); both = ~np.isnan(Ht) & ~np.isnan(Hc)
        rep['collision_grid_numpy_vs_tool'] = {'cells_same_within_1_mm': round(float((np.abs(Hc - Ht)[both] <= 0.001).mean()), 4), 'cells_nan_differs': int((np.isnan(Ht) != np.isnan(Hc)).sum())}
    print('walking', rep['walking_collision_vs_walk_grid_json'], f'{time.time() - t0:.0f}s', flush=True)
    if not a.no_render_grid:
        Hr2 = Caster(*merged(rends), G['x0'], G['y0'], G['cell'], G['nx'], G['ny']).grid(); np.save(os.path.join(a.out, 'walk_grid_render_numpy.npy'), Hr2)
        both = ~np.isnan(Hr2) & ~np.isnan(Hr)
        rep['walk_grid_json_vs_render_now'] = {'cells_same_within_1_cm': round(float((np.abs(Hr2 - Hr)[both] <= 0.01).mean()), 4), 'cells_nan_differs': int((np.isnan(Hr2) != np.isnan(Hr)).sum()),
                                               'reachable_cells_same_within_1_cm': round(float((np.abs(Hr2 - Hr) <= 0.01)[seen].mean()), 4)}
        w2, s2 = reachable(Hr2, G['cell']); rep['walking_collision_vs_render_now'] = compare(Hc, Hr2, w2, s2)
        rep['walking_collision_vs_render_now']['note'] = 'the render walk grid computed here from the shipped render GLBs at full precision (walk_grid.json rounds to 1 cm)'
        print('render grid now vs walk_grid.json', rep['walk_grid_json_vs_render_now'], '| collision vs render now', rep['walking_collision_vs_render_now'], f'{time.time() - t0:.0f}s', flush=True)
    Hs = np.load(os.path.join(a.out, 'walk_grid_render_numpy.npy')) if os.path.exists(os.path.join(a.out, 'walk_grid_render_numpy.npy')) else Hr
    rep['sealing'] = sealing([v for k, v in sorted(rends.items()) if k not in ('P01-ROOF', 'P01-DRESSING')], [v for k, v in sorted(cols.items()) if k not in ('P01-ROOF', 'P01-DRESSING')], Hs, reachable(Hs, G['cell'])[1], G['cell'], G['x0'], G['y0'])
    print('sealing', {k: v for k, v in rep['sealing'].items() if not k.startswith('leaks_from')}, f'{time.time() - t0:.0f}s', flush=True)
    json.dump(rep, open(os.path.join(a.out, 'collision_check.json'), 'w'), indent=1)
    # the map
    try:
        from PIL import Image, ImageDraw
        S = 6; ny, nx = Hr.shape; img = np.zeros((ny, nx, 3), np.uint8); d = np.abs(Hc - Hr)
        img[:] = (25, 25, 30); img[walk] = (70, 70, 80); img[seen & (d <= 0.05)] = (60, 150, 90)
        off = seen & ~(d <= 0.05); img[off & ~np.isnan(Hc) & (Hc < 1.6)] = (240, 170, 40); img[off & (np.isnan(Hc) | (Hc >= 1.6))] = (230, 50, 50)
        img[walk & ~seen & ~(d <= 0.05)] = (120, 60, 160)
        im = Image.fromarray(img[::-1]).resize((nx * S, ny * S), Image.NEAREST); dr = ImageDraw.Draw(im)
        for k, (col, txt) in enumerate([((60, 150, 90), 'reachable, collision ground within 5 cm'), ((240, 170, 40), 'reachable, off by more than 5 cm'),
                                        ((230, 50, 50), 'reachable, blocked on collision'), ((70, 70, 80), 'walkable on the grid but not reachable'),
                                        ((120, 60, 160), 'not reachable and off')]):
            dr.rectangle([8, 8 + 16 * k, 20, 20 + 16 * k], fill=col); dr.text((26, 8 + 16 * k), txt, fill=(235, 235, 235))
        dr.text((8, ny * S - 18), 'north up, 0.25 m cells, x 0-24.25 m, y 0-24.25 m; spawn at x 12, y 12', fill=(200, 200, 200))
        im.save(os.path.join(a.out, 'walk_map.png'))
    except Exception as e: print('map skipped:', e)
    print('done', f'{time.time() - t0:.0f}s', '| fit', rep['fit_pass'], '| walk', rep['walking_pass'])

if __name__ == '__main__': main()
