#!/usr/bin/env python3
"""make_kata.py: builds the two KATA androids (kata_m, kata_f): model files and rig files for the Animation Kit.

    py -3 tools/kata/make_kata.py                 writes assets/characters/kata_{m,f}.glb and assets/rigs/kata_{m,f}.rig.json
    py -3 tools/kata/make_kata.py --out DIR       writes all four files into DIR (for looking at a change first)

Everything is made here from numbers: no modelling program, no downloaded mesh. To change the figure, change the
tables and the part lists below and run it again.

The conventions the Animation Kit needs, and that this file keeps:
  * +Y up, +Z FORWARD (face, toes), +X the figure's LEFT. Bones named Left... are at +X.
  * the rest pose: standing, arms hanging at the sides, palms toward the thighs, thumbs forward.
    The kit bends knees about +X and elbows about -X, so a T-pose would break its limb solver.
  * every joint has a translation only (no rest rotation): a bone's axes are the world's axes at rest.
  * the hand's parent is the forearm and the forearm's parent the upper arm (same for foot, shin, thigh):
    the two-bone solver walks exactly those two steps.
  * a bone's direction is read from its FIRST child, so a main bone's next main bone is added before its helpers.

What is in a figure: an android of HARD parts with machinery at the joints.
  * every shell is rigid on ONE bone: black shells, a warm grey frame, steel machinery, teal lights on the figure's
    left and amber ones on its right. Nothing of a shell bends, so nothing can stretch, pinch or lift off.
  * where two parts meet there is a real joint: a steel ball with a cap that rides a half-way helper (shoulder, hip),
    a hinge barrel with end discs on a half-way helper (elbow, knee, ankle), sleeves on the twist bones that turn
    against each other (upper arm, forearm, shin), plates that slide over each other like a lobster's tail (ribs).
    Shells are cut back on the inside of a bend, so that an elbow or a knee closes 140 degrees without touching.
  * under the shells a thin dark inner layer (bellows and cable bundles), skinned softly over the joints: it is
    what shows in a gap, and it is where the helper bones (elbow, wrist, groin, calf, ...) have skin to move.
  * the belly is a shield-shaped window in a grey frame; inside it the spine: a steel block on each of the nine
    trunk joints.
  * a screen face: a black screen with eyes, lids, brows and a mouth that are small flat pieces moved by 29 face
    bones. A face bone sits 9 cm behind its piece, so a few degrees slide the piece along the screen.
  * 164 body bones and the 29 of the face.
"""
import json
import math
import os
import struct
import sys

import numpy as np

RHO = 0.09          # how far behind the screen a face bone sits (m)


# ---------------------------------------------------------------------------------------------- small maths
def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def pchip(x, y, xq):
    """A monotone cubic through (x, y): no overshoot between the stations. y may have columns. Flat outside."""
    x = np.asarray(x, float)
    y = np.asarray(y, float)
    one = y.ndim == 1
    if one:
        y = y[:, None]
    n = len(x)
    h = np.diff(x)
    d = np.diff(y, axis=0) / h[:, None]
    m = np.zeros_like(y)
    if n == 2:
        m[:] = d[0]
    else:
        for k in range(1, n - 1):
            a, b = d[k - 1], d[k]
            w1, w2 = 2 * h[k] + h[k - 1], h[k] + 2 * h[k - 1]
            ok = (a * b) > 0
            mk = np.zeros_like(a)
            mk[ok] = (w1 + w2) / (w1 / a[ok] + w2 / b[ok])
            m[k] = mk
        m[0], m[-1] = d[0], d[-1]
    q = np.clip(np.asarray(xq, float), x[0], x[-1])
    i = np.clip(np.searchsorted(x, q, side='right') - 1, 0, n - 2)
    t = (q - x[i]) / h[i]
    t2, t3 = t * t, t * t * t
    hi = h[i][:, None]
    out = ((2 * t3 - 3 * t2 + 1)[:, None] * y[i] + (t3 - 2 * t2 + t)[:, None] * hi * m[i]
           + (-2 * t3 + 3 * t2)[:, None] * y[i + 1] + (t3 - t2)[:, None] * hi * m[i + 1])
    return out[:, 0] if one else out


def vertex_normals(P, F):
    fn = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
    N = np.zeros_like(P)
    for k in range(3):
        np.add.at(N, F[:, k], fn)
    return unit(N)


# ---------------------------------------------------------------------------------------------- a lofted tube
class Loft:
    """A tube along a path. A station gives the cross-section at a place u along it:
         u, r_front, r_back, r_left, r_right, n_front, n_back, off_front, off_side
    The section is a superellipse with its own radius toward the front, the back and each side; n is its
    squareness (2 round, 3 boxy). Angle 0 is the front axis, 90 degrees the side axis. Bumps add muscle."""

    def __init__(self, pu, pp, stations, front=(0, 0, 1), side=(1, 0, 0)):
        self.pu = np.asarray(pu, float)
        self.pp = np.asarray(pp, float)
        st = np.asarray(stations, float)
        self.su, self.sv = st[:, 0], st[:, 1:]
        self.front, self.side = np.asarray(front, float), np.asarray(side, float)
        self.bumps = []     # (u0, width_u, angle0, width_angle, height)

    def bump(self, u0, wu, deg, wdeg, amp):
        self.bumps.append((u0, wu, math.radians(deg), math.radians(wdeg), amp))
        return self

    def center(self, u):
        u = np.asarray(u, float)
        c = pchip(self.pu, self.pp, np.clip(u, self.pu[0], self.pu[-1]))
        e = 1e-4 * (self.pu[-1] - self.pu[0])
        d0 = (pchip(self.pu, self.pp, np.array([self.pu[0] + e]))[0] - self.pp[0]) / e
        d1 = (self.pp[-1] - pchip(self.pu, self.pp, np.array([self.pu[-1] - e]))[0]) / e
        lo, hi = u < self.pu[0], u > self.pu[-1]
        c[lo] += (u[lo] - self.pu[0])[:, None] * d0
        c[hi] += (u[hi] - self.pu[-1])[:, None] * d1
        return c

    def frame(self, u):
        e = 1e-3 * (self.pu[-1] - self.pu[0])
        t = unit(self.center(u + e) - self.center(u - e))
        s = unit(self.side - (t @ self.side)[:, None] * t)
        f = np.cross(s, t)
        f[(f @ self.front) < 0] *= -1
        return t, f, s

    def params(self, u):
        return pchip(self.su, self.sv, np.clip(u, self.su[0], self.su[-1]))

    def axis(self, u):
        """the middle of the section at u (the path plus the station's offsets)"""
        v = self.params(u)
        _, f, s = self.frame(u)
        return self.center(u) + v[:, 6:7] * f + v[:, 7:8] * s

    def radius(self, u, th):
        v = self.params(u)
        c, s = np.cos(th), np.sin(th)
        a = np.where(c >= 0, v[:, 0], v[:, 1])
        b = np.where(s >= 0, v[:, 2], v[:, 3])
        n = np.where(c >= 0, v[:, 4], v[:, 5])
        R = (np.abs(c / a) ** n + np.abs(s / b) ** n) ** (-1.0 / n)
        for (u0, wu, t0, wt, amp) in self.bumps:
            dt = (th - t0 + np.pi) % (2 * np.pi) - np.pi
            R = R + amp * np.exp(-((u - u0) / wu) ** 2) * np.exp(-(dt / wt) ** 2)
        return R

    def _pos(self, u, th):
        _, f, s = self.frame(u)
        R = self.radius(u, th)
        return self.axis(u) + R[:, None] * (np.cos(th)[:, None] * f + np.sin(th)[:, None] * s)

    def normal(self, u, th):
        eu, et = 1e-3 * (self.su[-1] - self.su[0]), 1e-3
        n = unit(np.cross(self._pos(u, th + et) - self._pos(u, th - et), self._pos(u + eu, th) - self._pos(u - eu, th)))
        n[np.einsum('ij,ij->i', n, self._pos(u, th) - self.axis(u)) < 0] *= -1
        return n

    def surf(self, u, th, h=0.0):
        """points of the surface at (u, angle), lifted h along the normal"""
        u, th, h = np.broadcast_arrays(np.asarray(u, float), np.asarray(th, float), np.asarray(h, float))
        shp = u.shape
        u, th, h = u.ravel(), th.ravel(), h.ravel()
        P = self._pos(u, th)
        if np.any(h != 0):
            P = P + self.normal(u, th) * h[:, None]
        return P.reshape(shp + (3,))

    def mesh(self, us, nth, cap0=0.0, cap1=0.0, kc=3):
        """rings at the places us, nth points round; a rounded cap of that length closes an end (0 leaves it open).
        Returns points, triangles and each point's u."""
        us = np.asarray(us, float)
        th = np.arange(nth) * 2 * np.pi / nth
        U, TH = np.meshgrid(us, th, indexing='ij')
        rings = list(self.surf(U, TH))
        ru = list(us)
        t, _, _ = self.frame(us[[0, -1]])
        ax = self.axis(us[[0, -1]])
        poles = [None, None]
        for end, (cl, sign) in enumerate(((cap0, -1.0), (cap1, 1.0))):
            if cl <= 0:
                continue
            base = rings[0] if end == 0 else rings[-1]
            c, out = ax[end], t[end] * sign
            extra = []
            for k in range(1, kc + 1):
                phi = k / (kc + 1.0) * math.pi / 2
                extra.append(c + (base - c) * math.cos(phi) + out * cl * math.sin(phi))
            poles[end] = c + out * cl
            if end == 0:
                rings = extra[::-1] + rings
                ru = [us[0]] * kc + ru
            else:
                rings = rings + extra
                ru = ru + [us[-1]] * kc
        P = np.concatenate(rings)
        Uv = np.repeat(np.asarray(ru, float), nth)
        F = []
        nr = len(rings)
        for i in range(nr - 1):
            a = i * nth + np.arange(nth)
            b = i * nth + (np.arange(nth) + 1) % nth
            F.append(np.stack([a, b, b + nth], 1))
            F.append(np.stack([a, b + nth, a + nth], 1))
        for end in (0, 1):
            if poles[end] is None:
                continue
            pi_ = len(P)
            P = np.concatenate([P, poles[end][None]])
            Uv = np.append(Uv, us[0] if end == 0 else us[-1])
            base = 0 if end == 0 else (nr - 1) * nth
            a = base + np.arange(nth)
            b = base + (np.arange(nth) + 1) % nth
            F.append(np.stack([b, a, np.full(nth, pi_)], 1) if end == 0 else np.stack([a, b, np.full(nth, pi_)], 1))
        F = np.concatenate(F)
        vol = np.einsum('ij,ij->i', P[F[:, 0]] - P.mean(0), np.cross(P[F[:, 1]] - P.mean(0), P[F[:, 2]] - P.mean(0))).sum()
        if vol < 0:
            F = F[:, ::-1]
        return P, F, Uv


def plate(loft, u0, u1, deg0, deg1, h=0.005, nu=13, nth=13, p=4.5, taper=0.0, arc=0.0, skew=0.0):
    """A shell plate on a loft: the piece of surface from u0 to u1 and from deg0 to deg1, lifted h, with rounded
    corners (p: 2 an ellipse, 8 nearly a rectangle) and a bevelled rim that goes down into the surface.
    taper narrows it toward u1, arc bows its u edges, skew leans it."""
    uc, du = 0.5 * (u0 + u1), 0.5 * (u1 - u0)
    tc, dt = math.radians(0.5 * (deg0 + deg1)), math.radians(0.5 * (deg1 - deg0))
    rim = [1.05, 1.11]
    a = np.concatenate([[-rim[1], -rim[0]], np.linspace(-1, 1, nu), [rim[0], rim[1]]])
    b = np.concatenate([[-rim[1], -rim[0]], np.linspace(-1, 1, nth), [rim[0], rim[1]]])
    A, B = np.meshgrid(a, b, indexing='ij')
    m = np.maximum(np.abs(A), np.abs(B))
    lp = (np.abs(A) ** p + np.abs(B) ** p) ** (1.0 / p)
    s = np.where(lp > 1e-9, m / np.maximum(lp, 1e-9), 1.0)
    A2, B2 = A * s, B * s
    U = uc + du * (A2 + arc * (B2 * B2 - 0.4))
    TH = tc + dt * B2 * (1.0 - taper * A2) + math.radians(skew) * A2
    H = np.where(m <= 1.0, h, np.where(m <= rim[0], h * 0.62, -0.0025))
    P = loft.surf(U, TH, H).reshape(-1, 3)
    na, nb = len(a), len(b)
    i, j = np.meshgrid(np.arange(na - 1), np.arange(nb - 1), indexing='ij')
    v = (i * nb + j).ravel()
    F = np.concatenate([np.stack([v, v + 1, v + nb + 1], 1), np.stack([v, v + nb + 1, v + nb], 1)])
    mid = (na // 2) * nb + nb // 2
    n0 = loft.normal(np.array([uc]), np.array([tc]))[0]
    if vertex_normals(P, F)[mid] @ n0 < 0:
        F = F[:, ::-1]
    return P, F


def ellipsoid(c, r, nu=10, nv=16):
    th = np.linspace(0, math.pi, nu + 1)[1:-1]
    ph = np.arange(nv) * 2 * math.pi / nv
    T, Ph = np.meshgrid(th, ph, indexing='ij')
    P = np.stack([np.sin(T) * np.cos(Ph), np.cos(T), np.sin(T) * np.sin(Ph)], -1).reshape(-1, 3)
    P = np.concatenate([P, [[0, 1, 0]], [[0, -1, 0]]]) * np.asarray(r) + np.asarray(c)
    F = []
    n = nu - 1
    for i in range(n - 1):
        a = i * nv + np.arange(nv)
        b = i * nv + (np.arange(nv) + 1) % nv
        F += [np.stack([a, b + nv, b], 1), np.stack([a, a + nv, b + nv], 1)]
    a, b = np.arange(nv), (np.arange(nv) + 1) % nv
    F += [np.stack([a, b, np.full(nv, n * nv)], 1), np.stack([(n - 1) * nv + b, (n - 1) * nv + a, np.full(nv, n * nv + 1)], 1)]
    F = np.concatenate(F)
    cm = P.mean(0)
    if np.einsum('ij,ij->i', P[F[:, 0]] - cm, np.cross(P[F[:, 1]] - cm, P[F[:, 2]] - cm)).sum() < 0:
        F = F[:, ::-1]
    return P, F



# ---------------------------------------------------------------------------------------------- hard parts
def band(x, a, b, c, d):
    """1 between b and c, falling smoothly to 0 at a and at d"""
    return smooth(a, b, x) * (1.0 - smooth(c, d, x))


def _val(v, x):
    return v(x) if callable(v) else np.full(np.shape(x), float(v))


def skin(rings, bevel=0.003, loop=False, strip=False):
    """A closed solid through a row of rings (each a closed loop of the same number of points). Its two ends are
    closed flat with a small bevel; strip=True closes them as the ends of a thick plate instead (the ring is an
    outer row and the inner row back again); loop=True joins the last ring to the first (a ring-shaped solid)."""
    rings = [np.asarray(r, float) for r in rings]
    m = len(rings[0])
    a, b = np.arange(m), (np.arange(m) + 1) % m
    if not loop and not strip:
        def end(r, r2):
            c = r.mean(0)
            n = unit(c - r2.mean(0))
            d = r - c
            l = np.linalg.norm(d, axis=1, keepdims=True)
            return c + d * (1 - np.minimum(bevel, 0.45 * l) / np.maximum(l, 1e-9)) + n * bevel * 0.7, c + n * bevel * 0.7
        e0, p0 = end(rings[0], rings[1])
        e1, p1 = end(rings[-1], rings[-2])
        rings = [e0] + rings + [e1]
    nr = len(rings)
    P = np.concatenate(rings)
    F = []
    for i in range(nr if loop else nr - 1):
        j = (i + 1) % nr
        F += [np.stack([i * m + a, i * m + b, j * m + b], 1), np.stack([i * m + a, j * m + b, j * m + a], 1)]
    if strip:
        k = np.arange(m // 2 - 1)
        for o, rev in ((0, True), ((nr - 1) * m, False)):
            q = [np.stack([o + k, o + k + 1, o + m - 2 - k], 1), np.stack([o + k, o + m - 2 - k, o + m - 1 - k], 1)]
            F += [x[:, ::-1] for x in q] if rev else q
    elif not loop:
        P = np.concatenate([P, p0[None], p1[None]])
        F += [np.stack([b, a, np.full(m, len(P) - 2)], 1), np.stack([(nr - 1) * m + a, (nr - 1) * m + b, np.full(m, len(P) - 1)], 1)]
    F = np.concatenate(F)
    c = P.mean(0)
    if np.einsum('ij,ij->i', P[F[:, 0]] - c, np.cross(P[F[:, 1]] - c, P[F[:, 2]] - c)).sum() < 0:
        F = F[:, ::-1]
    return P, F


def tube(loft, ua, ub, nu, nth, h=0.0, bevel=0.003):
    """A closed piece of a loft from ua to ub, lifted h (a number or a function of u and angle). ua and ub may be
    functions of the angle: that cuts the end at a slant (the chamfer on the inside of a hinge)."""
    th = np.arange(nth) * 2 * np.pi / nth
    fa, fb = _val(ua, th), _val(ub, th)
    rings = []
    for t in np.linspace(0, 1, nu):
        u = fa + (fb - fa) * t
        rings.append(loft.surf(u, th, h(u, th) if callable(h) else h))
    return skin(rings, bevel)


def cplate(loft, ua, ub, lo, hi, nu, nth, h=0.004, thick=0.007):
    """A thick curved plate: the piece of a loft from ua to ub (numbers, or functions of the angle) and from the
    angle lo to hi (degrees; numbers, or functions of how far along, 0 to 1), its outer face lifted h (a number or
    a function of u, angle and how far along), its inner face `thick` under that. A closed solid."""
    rings = []
    for t in np.linspace(0, 1, nu):
        a, b = (math.radians(float(v(t)) if callable(v) else v) for v in (lo, hi))
        th = np.linspace(a, b, nth)
        fa, fb = _val(ua, th), _val(ub, th)
        u = fa + (fb - fa) * t
        ho = np.broadcast_to(h(u, th, t) if callable(h) else h, (nth,)).astype(float)
        rings.append(np.concatenate([loft.surf(u, th, ho), loft.surf(u[::-1], th[::-1], ho[::-1] - thick)]))
    return skin(rings, strip=True)


def lathe(c, axis, prof, n=16, bevel=0.0012, loop=False):
    """a turned part: the profile [(radius, place along the axis), ...] spun round the axis through c"""
    a = unit(np.asarray(axis, float))
    s = unit(np.cross(a, [0.0, 1.0, 0.0] if abs(a[1]) < 0.9 else [1.0, 0.0, 0.0]))
    f = np.cross(a, s)
    t = np.arange(n) * 2 * np.pi / n
    ring = np.cos(t)[:, None] * s + np.sin(t)[:, None] * f
    return skin([np.asarray(c, float) + a * z + ring * r for r, z in prof], bevel, loop=loop)


def rod(p, q, r, n=8, r2=None):
    """a straight bar from p to q"""
    p, q = np.asarray(p, float), np.asarray(q, float)
    return lathe(p, q - p, [(r, 0.0), (r if r2 is None else r2, np.linalg.norm(q - p))], n)


def frame_y(a, x=(1.0, 0.0, 0.0)):
    """a turn that takes the y axis to the direction a (x stays as near to the given x as it can)"""
    a = unit(np.asarray(a, float))
    z = unit(np.cross(np.asarray(x, float), a))
    return np.stack([np.cross(a, z), a, z], 1)


def box(c, half, R=None, r=0.004, bevel=0.002):
    """a block with rounded upright edges: half sizes along x, y, z; R turns it"""
    hx, hy, hz = half
    r = min(r, hx * 0.9, hz * 0.9)
    L = []
    for sx, sz, a0 in ((1, 1, 0.0), (-1, 1, 0.5), (-1, -1, 1.0), (1, -1, 1.5)):
        L += [(sx * (hx - r) + r * math.cos((a0 + q) * math.pi), sz * (hz - r) + r * math.sin((a0 + q) * math.pi)) for q in (0.0, 0.25, 0.5)]
    L = np.array(L)
    P, F = skin([np.stack([L[:, 0], np.full(len(L), y), L[:, 1]], 1) for y in (-hy, hy)], bevel)
    if R is not None:
        P = P @ np.asarray(R).T
    return P + np.asarray(c, float), F


def ball_loft(c, R, n=11):
    """a ball as a loft, so that a cap can be cut from it: u is the height over its middle, in metres"""
    ys = R * np.sin(np.linspace(-0.495, 0.495, n) * np.pi)
    st = [(y, *([math.sqrt(R * R - y * y)] * 4), 2.0, 2.0, 0, 0) for y in ys]
    c = np.asarray(c, float)
    return Loft([-R, R], [c - [0, R, 0], c + [0, R, 0]], st)


def drum_loft(c, r, half, front=(0, 0, 1)):
    """a drum lying across the body (its axis along x) as a loft: angle 0 looks along `front`"""
    c = np.asarray(c, float)
    st = [(-half, r, r, r, r, 2.0, 2.0, 0, 0), (half, r, r, r, r, 2.0, 2.0, 0, 0)]
    return Loft([-half, half], [c - [half, 0, 0], c + [half, 0, 0]], st, front=front, side=(0, 1, 0))


RIM = ((0.0015, 0.55), (0.0028, -0.0012))     # a panel's bevel: (how far outside the face, its height); the last ring is under the surface


def _grid(hu, hw, r, d):
    """the flat pattern of a panel: a rectangle of half sizes hu, hw (m), corners rounded to r, points about d apart,
    two rings round it for the bevel. Returns X, Y (m), each point's ring (0 the face), triangles, points across"""
    r = max(min(r, hu - 5e-4, hw - 5e-4), 2e-4)
    cz = np.array([0.42, 0.78, 1.0]) * r
    out = np.array([RIM[0][0], RIM[1][0]])

    def line(hh):
        n = max(int(math.ceil((2 * hh - 2 * r) / d)), 1)
        hi = np.concatenate([hh - r + cz, hh + out])
        return np.concatenate([-hi[::-1], np.linspace(-hh + r, hh - r, n + 1), hi])

    a, b = line(hu), line(hw)
    A, B = np.meshgrid(a, b, indexing='ij')
    dx, dy = np.abs(A) - (hu - r), np.abs(B) - (hw - r)
    inc = (dx > 0) & (dy > 0)
    k = np.where(inc, np.maximum(dx, dy) / np.maximum(np.hypot(dx, dy), 1e-12), 1.0)
    X = np.where(inc, np.sign(A) * (hu - r + dx * k), A)
    Y = np.where(inc, np.sign(B) * (hw - r + dy * k), B)
    o = np.maximum(np.abs(A) - hu, np.abs(B) - hw)
    lev = np.where(o < 1e-7, 0, np.where(o < 0.5 * (out[0] + out[1]), 1, 2))
    na, nb = len(a), len(b)
    i, j = np.meshgrid(np.arange(na - 1), np.arange(nb - 1), indexing='ij')
    v = (i * nb + j).ravel()
    F = np.concatenate([np.stack([v, v + 1, v + nb + 1], 1), np.stack([v, v + nb + 1, v + nb], 1)])
    return X, Y, lev, F, nb


def panel(loft, u0, u1, lo, hi, h=0.0042, g=0.0025, r=0.011, dome=0.0010, d=0.012, base=0.0):
    """A raised panel on a shell: the piece of a loft's surface from u0 to u1 and from the angle lo to hi (degrees;
    a pair gives the angle at u0 and at u1), drawn in by g from those borders, lifted h over the shell (which is
    itself `base` over the loft), a little domed, with rounded corners and a bevelled rim that goes down into
    the shell."""
    f = lambda v, u: np.interp(u, [u0, u1], v) if isinstance(v, (tuple, list)) else np.full(np.shape(u), float(v))
    uc = np.array([0.5 * (u0 + u1)])
    l0, h0 = math.radians(float(f(lo, uc)[0])), math.radians(float(f(hi, uc)[0]))
    tm, half = 0.5 * (l0 + h0), 0.5 * (h0 - l0)
    eu = 0.02 * (u1 - u0)
    Lu = np.linalg.norm(loft.surf(uc + eu, tm) - loft.surf(uc - eu, tm)) / (2 * eu)
    ths = np.linspace(tm - half, tm + half, 13)
    Lt = np.linalg.norm(np.diff(loft.surf(np.full(13, uc[0]), ths), axis=0), axis=1).sum() / (2 * half)
    hu, hw = 0.5 * (u1 - u0) * Lu - g, half * Lt - g
    X, Y, lev, F, nb = _grid(hu, hw, r, d)
    H = base + np.where(lev == 0, h + dome * np.clip(1 - (X / hu) ** 2, 0, 1) * np.clip(1 - (Y / hw) ** 2, 0, 1),
                        np.where(lev == 1, h * RIM[0][1], RIM[1][1]))
    U = uc[0] + X / Lu
    ta, tb = np.radians(f(lo, U)), np.radians(f(hi, U))
    TH = 0.5 * (ta + tb) + (Y / hw) * (0.5 * (tb - ta) - g / Lt)
    P = loft.surf(U, TH, H).reshape(-1, 3)
    mid = (U.shape[0] // 2) * nb + nb // 2
    if vertex_normals(P, F)[mid] @ loft.normal(uc, np.array([tm]))[0] < 0:
        F = F[:, ::-1]
    return P, F


def refine(B):
    """what the tables of body() do not hold: the trunk's nine joints, the neck's three, the helper joints, and the
    android's narrow shoulders: the trunk is cut back from the shoulder joints so that the ball and its cap can turn"""
    J, tl, m = B['J'], B['tl'], B['sex'] == 'm'
    lerp = lambda p, q, f: p + (q - p) * f
    old = [J[k].copy() for k in ('Hips', 'Spine1', 'Spine2', 'Spine3', 'Spine4', 'Spine5', 'Chest')]
    oy, oz = [p[1] for p in old], [p[2] for p in old]
    spz = lambda y: float(np.interp(y, oy, oz))
    # Spine1-5 are the loins, from the top of the pelvis to the bottom of the rib cage; Spine6-8 the lower and the
    # middle rib cage; the chest joint stays where it was, so the shoulders do not move
    y1, y5, y9 = J['Spine1'][1], tl['ribs'] - 0.005, J['Chest'][1]
    ys = [y1 + (y5 - y1) * k / 4 for k in range(5)] + [y5 + (y9 - y5) * k / 4 for k in (1, 2, 3)]
    for k, y in enumerate(ys):
        J[f'Spine{k + 1}'] = np.array([0.0, y, spz(y)])
    J['Neck2'], J['Neck3'] = lerp(J['Neck1'], J['Head'], 1 / 3), lerp(J['Neck1'], J['Head'], 2 / 3)
    sh, fz = J['Shoulder'], (1.0 if m else 0.87)
    ym, yr = tl['chest'] + 0.02, 0.5 * (tl['ribs'] + tl['armpit'])
    J['Sternum'] = np.array([0.0, ym, spz(ym) - 0.040 * fz])          # at the back of the chest: a turn about x lifts the breast bone
    J['Belly'] = np.array([0.0, tl['ribs'] - 0.015, 0.085 * fz])      # high in front, under the rib arch: a turn about -x pushes the belly out
    J['Ribs'] = np.array([0.035, yr, spz(yr) - 0.045 * fz])           # at the back by the spine: a turn about z swings the ribs out and up
    J['Lat'] = np.array([0.60 * sh[0], tl['armpit'] - 0.070, -0.085 * fz])
    J['Trap'] = np.array([0.50 * sh[0], sh[1] + 0.030, -0.030 * fz])
    B['pec'] = (1.296, 0.056, 30, 26, 0.010) if m else (1.205, 0.046, 26, 21, 0.030)
    st = np.array(B['torso'])
    cap = np.interp(st[:, 0] - sh[1], [-0.20, -0.10, -0.06, -0.02, 0.015, 0.04, 0.065, 0.09], np.array([0.80, 0.75, 0.71, 0.59, 0.56, 0.53, 0.49, 0.42]) * sh[0])
    st[:, 2] = np.minimum(st[:, 2], cap)
    g = np.exp(-((st[:, 0] - 0.5 * (tl['waist'] + tl['ribs'])) / (0.10 if m else 0.085)) ** 2)      # a machine's waist: drawn in more than a body's
    c = 0.14 if m else 0.22
    st[:, 2] *= 1 - c * g
    st[:, 3:5] *= (1 - 0.5 * c * g)[:, None]
    B['torso'] = st
    return B


# ---------------------------------------------------------------------------------------------- the two bodies
def body(sex):
    """All the numbers of one figure. Lengths in metres."""
    m = sex == 'm'
    B = {'sex': sex}
    # ---- joints (left side; the right side mirrors). Heights follow standing anthropometry for 1.80 m and 1.68 m
    if m:
        B['H'] = 1.80
        J = dict(Hips=(0, 0.950, 0), Spine1=(0, 1.005, -0.012), Spine2=(0, 1.070, -0.006), Spine3=(0, 1.135, -0.010),
                 Spine4=(0, 1.205, -0.022), Spine5=(0, 1.285, -0.034), Chest=(0, 1.365, -0.040),
                 Neck1=(0, 1.535, -0.030), Neck2=(0, 1.595, -0.016), Head=(0, 1.652, -0.005),
                 Clav=(0.022, 1.455, 0.042), Scap=(0.105, 1.395, -0.092), Pec=(0.090, 1.330, 0.085),
                 Shoulder=(0.186, 1.440, -0.012), Elbow=(0.228, 1.142, -0.014), Wrist=(0.258, 0.885, 0.028),
                 Hip=(0.090, 0.936, 0.0), Knee=(0.078, 0.498, 0.004), Ankle=(0.082, 0.078, -0.015))
        B['eye_y'], B['head_s'] = 1.684, 1.0
        B['foot'] = dict(heel=-0.062, ball=0.118, tip=0.203, s=1.0)
        B['hand_s'], B['hand_w'] = 1.0, 1.0
        B['ipd'] = 0.0315
    else:
        B['H'] = 1.68
        J = dict(Hips=(0, 0.893, 0), Spine1=(0, 0.943, -0.010), Spine2=(0, 1.003, -0.006), Spine3=(0, 1.062, -0.009),
                 Spine4=(0, 1.127, -0.020), Spine5=(0, 1.200, -0.031), Chest=(0, 1.275, -0.036),
                 Neck1=(0, 1.430, -0.028), Neck2=(0, 1.486, -0.015), Head=(0, 1.540, -0.005),
                 Clav=(0.020, 1.360, 0.036), Scap=(0.092, 1.305, -0.084), Pec=(0.080, 1.245, 0.078),
                 Shoulder=(0.164, 1.345, -0.010), Elbow=(0.203, 1.066, -0.012), Wrist=(0.231, 0.826, 0.026),
                 Hip=(0.088, 0.880, 0.0), Knee=(0.070, 0.468, 0.004), Ankle=(0.076, 0.072, -0.014))
        B['eye_y'], B['head_s'] = 1.570, 0.957
        B['foot'] = dict(heel=-0.056, ball=0.106, tip=0.183, s=0.895)
        B['hand_s'], B['hand_w'] = 0.915, 0.87
        B['ipd'] = 0.0300
    B['J'] = {k: np.array(v, float) for k, v in J.items()}

    # ---- torso stations: height, z of the middle, half width, depth to the front, depth to the back, squareness
    if m:
        B['torso'] = [
            (0.845, 0.000, 0.058, 0.048, 0.058, 2.0), (0.870, -0.002, 0.120, 0.085, 0.104, 2.2),
            (0.910, -0.004, 0.164, 0.098, 0.121, 2.3), (0.950, -0.004, 0.170, 0.102, 0.117, 2.35),
            (1.000, -0.002, 0.160, 0.104, 0.100, 2.3), (1.045, 0.000, 0.150, 0.105, 0.090, 2.25),
            (1.090, 0.002, 0.143, 0.105, 0.086, 2.2), (1.150, 0.002, 0.148, 0.107, 0.094, 2.3),
            (1.220, 0.000, 0.160, 0.113, 0.108, 2.45), (1.300, -0.002, 0.170, 0.119, 0.118, 2.55),
            (1.370, -0.006, 0.172, 0.112, 0.118, 2.6), (1.420, -0.012, 0.168, 0.096, 0.110, 2.7),
            (1.455, -0.018, 0.162, 0.082, 0.098, 2.8), (1.480, -0.022, 0.144, 0.070, 0.088, 2.6),
            (1.505, -0.026, 0.110, 0.061, 0.078, 2.3), (1.530, -0.028, 0.072, 0.056, 0.068, 2.1)]
        B['tl'] = dict(crotch=0.845, hip=0.945, iliac=1.045, waist=1.090, ribs=1.170, chest=1.300, armpit=1.375, top=1.530)
        B['pec'] = (1.300, 0.050, 28, 24, 0.010)        # height, spread in height, angle, spread in angle, how far out
        B['glute'] = (0.915, 0.050, 150, 26, 0.012)
        B['neck_r'] = (0.059, 0.055, 0.057)
    else:
        B['torso'] = [
            (0.790, 0.000, 0.054, 0.044, 0.054, 2.0), (0.815, -0.002, 0.118, 0.080, 0.100, 2.2),
            (0.855, -0.004, 0.170, 0.094, 0.120, 2.3), (0.895, -0.004, 0.178, 0.098, 0.116, 2.3),
            (0.945, -0.002, 0.160, 0.098, 0.096, 2.25), (0.990, 0.000, 0.135, 0.094, 0.082, 2.2),
            (1.030, 0.002, 0.120, 0.090, 0.076, 2.15), (1.085, 0.002, 0.126, 0.093, 0.082, 2.2),
            (1.150, 0.000, 0.138, 0.098, 0.094, 2.3), (1.210, -0.002, 0.146, 0.100, 0.100, 2.4),
            (1.280, -0.006, 0.150, 0.094, 0.102, 2.5), (1.325, -0.012, 0.146, 0.082, 0.096, 2.6),
            (1.358, -0.016, 0.140, 0.071, 0.086, 2.7), (1.382, -0.020, 0.120, 0.061, 0.076, 2.5),
            (1.404, -0.023, 0.090, 0.053, 0.066, 2.25), (1.426, -0.025, 0.058, 0.048, 0.056, 2.1)]
        B['tl'] = dict(crotch=0.790, hip=0.890, iliac=0.985, waist=1.030, ribs=1.100, chest=1.210, armpit=1.285, top=1.426)
        B['pec'] = (1.205, 0.046, 26, 21, 0.040)
        B['glute'] = (0.862, 0.052, 150, 27, 0.016)
        B['neck_r'] = (0.051, 0.047, 0.049)

    # ---- the leg: place along it (0 the hip joint, 1 the ankle), radius to the front, back, outside, inside,
    #      squareness, the middle's shift forward and outward
    leg = np.array([
        (-0.075, 0.030, 0.034, 0.030, 0.028, 2.0, 2.0, 0.000, 0.000),
        (-0.050, 0.066, 0.072, 0.066, 0.060, 2.0, 2.0, 0.002, 0.002),
        (0.000, 0.092, 0.098, 0.086, 0.084, 2.2, 2.2, 0.004, 0.004),
        (0.100, 0.094, 0.094, 0.088, 0.082, 2.2, 2.2, 0.006, 0.003),
        (0.220, 0.092, 0.084, 0.082, 0.078, 2.2, 2.2, 0.008, 0.002),
        (0.360, 0.078, 0.068, 0.066, 0.064, 2.1, 2.1, 0.006, 0.000),
        (0.460, 0.064, 0.058, 0.058, 0.060, 2.1, 2.1, 0.003, 0.000),
        (0.5105, 0.058, 0.052, 0.055, 0.056, 2.2, 2.1, 0.002, 0.000),
        (0.560, 0.050, 0.056, 0.053, 0.052, 2.1, 2.1, 0.000, 0.000),
        (0.660, 0.047, 0.070, 0.056, 0.058, 2.0, 2.1, -0.006, 0.000),
        (0.800, 0.040, 0.050, 0.042, 0.043, 2.0, 2.0, -0.004, 0.000),
        (0.930, 0.032, 0.040, 0.031, 0.031, 2.0, 2.0, 0.000, 0.000),
        (1.000, 0.036, 0.044, 0.036, 0.037, 2.0, 2.0, 0.000, 0.000),
        (1.045, 0.032, 0.038, 0.032, 0.032, 2.0, 2.0, 0.004, 0.000)])
    arm = np.array([
        (-0.130, 0.020, 0.022, 0.020, 0.018, 2.0, 2.0, 0.000, 0.000),
        (-0.105, 0.040, 0.042, 0.038, 0.034, 2.0, 2.0, 0.000, 0.001),
        (-0.060, 0.053, 0.055, 0.051, 0.045, 2.0, 2.0, 0.000, 0.003),
        (0.000, 0.058, 0.060, 0.056, 0.050, 2.1, 2.1, 0.000, 0.004),
        (0.120, 0.056, 0.058, 0.054, 0.046, 2.1, 2.1, 0.001, 0.003),
        (0.280, 0.052, 0.050, 0.046, 0.044, 2.1, 2.1, 0.003, 0.000),
        (0.420, 0.046, 0.046, 0.041, 0.040, 2.1, 2.1, 0.001, 0.000),
        (0.534, 0.040, 0.046, 0.041, 0.042, 2.1, 2.1, 0.000, 0.000),
        (0.640, 0.046, 0.042, 0.043, 0.040, 2.1, 2.1, 0.002, 0.001),
        (0.800, 0.037, 0.035, 0.032, 0.031, 2.1, 2.1, 0.001, 0.000),
        (0.940, 0.030, 0.029, 0.022, 0.022, 2.2, 2.2, 0.000, 0.000),
        (1.000, 0.030, 0.029, 0.021, 0.021, 2.3, 2.3, 0.000, 0.000),
        (1.050, 0.018, 0.017, 0.012, 0.012, 2.3, 2.3, 0.000, 0.000)])
    if not m:
        ls = np.interp(leg[:, 0], [-0.1, 0.0, 0.22, 0.46, 0.66, 1.0], [0.97, 0.985, 0.955, 0.90, 0.895, 0.90])
        leg[:, 1:5] *= ls[:, None]
        leg[:, 7:9] *= 0.93
        ar = np.interp(arm[:, 0], [-0.13, 0.0, 0.42, 0.64, 1.0], [0.80, 0.80, 0.81, 0.81, 0.86])
        arm[:, 1:5] *= ar[:, None]
        arm[:, 7:9] *= 0.85
    B['leg'], B['arm'] = leg, arm
    return B


MATS = [
    ('Suit', (0.060, 0.063, 0.070), 0.00, 0.85, None),          # the dark inner layer: bellows, cable bundles, cores
    ('Shell', (0.030, 0.032, 0.037), 0.10, 0.42, None),         # the matte black shells
    ('AccentL', (0.020, 0.800, 0.720), 0.00, 0.40, None),       # the teal lights, on the figure's left
    ('AccentR', (0.950, 0.520, 0.040), 0.00, 0.40, None),       # the amber lights, on its right
    ('Trim', (0.330, 0.295, 0.250), 0.35, 0.50, None),          # the warm grey frame
    ('Screen', (0.010, 0.012, 0.016), 0.00, 0.20, 'unlit'),
    ('Glow', (0.800, 0.960, 1.000), 0.00, 0.50, 'unlit'),
    ('GlowIris', (0.020, 0.520, 0.950), 0.00, 0.50, 'unlit'),
    ('GlowDim', (0.330, 0.480, 0.540), 0.00, 0.50, 'unlit'),
    ('Metal', (0.270, 0.278, 0.295), 0.85, 0.35, None),         # the steel machinery
]


def swap_side(name):
    if 'Left' in name:
        return name.replace('Left', 'Right')
    if 'Right' in name:
        return name.replace('Right', 'Left')
    return {'AccentL': 'AccentR', 'AccentR': 'AccentL'}.get(name, name)


class Figure:
    def __init__(self, sex):
        self.B = refine(body(sex))
        self.sex = sex
        self.k = 1.0 if sex == 'm' else 0.84      # the size of the machinery
        self.bones = []          # (name, parent, position, role)
        self.pos = {}
        self.parts = []          # dict(mat, P, F, W=[(bone, weights)])
        self.drivers = []        # what moves a helper bone

    # ---- bones
    def bone(self, name, parent, p, role=None, both=False):
        p = np.asarray(p, float)
        self.bones.append((name, parent, p, role))
        self.pos[name] = p
        if both:
            r = swap_side(name)
            rr = role[:-1] + 'R' if role and role.endswith('.L') else role
            self.bone(r, swap_side(parent), p * [-1, 1, 1], rr)

    # ---- parts
    def add(self, mat, P, F, W, both=False):
        nv = len(P)
        W = [(b, np.broadcast_to(np.asarray(w, float), (nv,)).copy()) for b, w in W]
        self.parts.append(dict(mat=mat, P=np.asarray(P, float), F=np.asarray(F, int), W=W))
        if both:
            self.parts.append(dict(mat=swap_side(mat), P=np.asarray(P, float) * [-1, 1, 1], F=np.asarray(F, int)[:, ::-1],
                                   W=[(swap_side(b), w) for b, w in W]))

    def rig(self, mat, bone, PF, both=True):
        """a hard part: every point of it on one bone. both: also its mirror twin on the mirror bone"""
        self.add(mat, PF[0], PF[1], [(bone, 1)], both=both)

    def build(self):
        self.skeleton()
        self.torso()
        self.neck_head()
        self.arms()
        self.hands()
        self.legs()
        self.feet()
        self.face()
        return self

    def drive_map(self, bone, source, axis, vin, vout, about):
        """a helper that turns about one axis by an amount read off its source's angle about one axis"""
        for f in ((lambda s: s), swap_side):
            self.drivers.append({'bone': f(bone), 'from': f(source), 'part': 'map', 'axis': axis, 'in': list(vin), 'out': list(vout),
                                 'about': about, 'share': 1.0})

    # ------------------------------------------------------------------------------------------ skeleton
    def skeleton(self):
        """the body's bones. A main bone's next main bone is always added before its helper bones, because the kit
        takes a bone's direction from its FIRST child"""
        J = self.B['J']
        b = self.bone
        lerp = lambda p, q, f: p + (q - p) * f
        b('Hips', None, J['Hips'], 'pelvis')
        prev = 'Hips'
        for k in range(1, 9):
            b(f'Spine{k}', prev, J[f'Spine{k}'], 'spine' if k == 1 else f'spine.{k}')
            prev = f'Spine{k}'
        b('Chest', 'Spine8', J['Chest'], 'chest')
        b('Neck1', 'Chest', J['Neck1'], 'neck')
        b('Neck2', 'Neck1', J['Neck2'], 'neck.2')
        b('Neck3', 'Neck2', J['Neck3'], 'neck.3')
        b('Head', 'Neck3', J['Head'], 'head')
        b('Belly', 'Spine2', J['Belly'], 'belly')
        b('Sternum', 'Chest', J['Sternum'], 'sternum')
        b('LeftRibs', 'Spine8', J['Ribs'], 'ribs.L', both=True)
        b('LeftLat', 'Spine8', J['Lat'], 'lat.L', both=True)
        b('LeftClavicle', 'Chest', J['Clav'], 'clavicle.L', both=True)
        b('LeftTrap', 'Chest', J['Trap'], 'trap.L', both=True)
        b('LeftUpperArm', 'LeftClavicle', J['Shoulder'], 'upperarm.L', both=True)
        b('LeftForearm', 'LeftUpperArm', J['Elbow'], 'forearm.L', both=True)
        b('LeftHand', 'LeftForearm', J['Wrist'], 'hand.L', both=True)
        b('LeftScapula', 'LeftClavicle', J['Scap'], 'scapula.L', both=True)
        b('LeftDeltoid', 'LeftClavicle', J['Shoulder'], 'deltoid.L', both=True)
        b('LeftPec', 'Chest', J['Pec'], 'pec.L', both=True)
        for k, f in enumerate((0.45, 0.65)):
            b(f'LeftUpperArmTwist{k + 1}', 'LeftUpperArm', lerp(J['Shoulder'], J['Elbow'], f), f'twist.upperarm.{k + 1}.L', both=True)
        for k, f in enumerate((0.45, 0.65, 0.85)):
            b(f'LeftForearmTwist{k + 1}', 'LeftForearm', lerp(J['Elbow'], J['Wrist'], f), f'twist.forearm.{k + 1}.L', both=True)
        b('LeftElbow', 'LeftUpperArm', J['Elbow'], 'elbow.L', both=True)
        b('LeftBicep', 'LeftUpperArm', J['Shoulder'], 'bicep.L', both=True)
        b('LeftWrist', 'LeftForearm', J['Wrist'], 'wrist.L', both=True)
        b('LeftThigh', 'Hips', J['Hip'], 'thigh.L', both=True)
        b('LeftShin', 'LeftThigh', J['Knee'], 'shin.L', both=True)
        b('LeftFoot', 'LeftShin', J['Ankle'], 'foot.L', both=True)
        self.ball = J['Ankle'] + [0.008, 0.024 - J['Ankle'][1], self.B['foot']['ball']]
        b('LeftArch', 'LeftFoot', lerp(J['Ankle'], self.ball, 0.5), 'arch.L', both=True)     # on the line from ankle to ball
        b('LeftToe', 'LeftArch', self.ball, 'toe.L', both=True)
        b('LeftGlute', 'Hips', J['Hip'], 'glute.L', both=True)
        b('LeftGroin', 'Hips', J['Hip'], 'groin.L', both=True)
        for k, f in enumerate((0.26, 0.52)):
            b(f'LeftThighTwist{k + 1}', 'LeftThigh', lerp(J['Hip'], J['Knee'], f), f'twist.thigh.{k + 1}.L', both=True)
        b('LeftPatella', 'LeftThigh', J['Knee'], 'patella.L', both=True)
        for k, f in enumerate((0.78, 0.48)):
            b(f'LeftShinTwist{k + 1}', 'LeftShin', lerp(J['Knee'], J['Ankle'], f), f'twist.shin.{k + 1}.L', both=True)
        b('LeftAnkle', 'LeftShin', J['Ankle'], 'ankle.L', both=True)
        b('LeftCalf', 'LeftShin', J['Knee'], 'calf.L', both=True)
        # what moves the helper bones: (bone, the bone it follows, which part of that bone's turn, how much of it)
        d = self.drive
        for bn, src, part, share in (
                ('LeftUpperArmTwist1', 'LeftUpperArm', 'twist', -0.60), ('LeftUpperArmTwist2', 'LeftUpperArm', 'twist', -0.25),
                ('LeftForearmTwist1', 'LeftHand', 'twist', 0.30), ('LeftForearmTwist2', 'LeftHand', 'twist', 0.60),
                ('LeftForearmTwist3', 'LeftHand', 'twist', 0.90), ('LeftThighTwist1', 'LeftThigh', 'twist', -0.60),
                ('LeftThighTwist2', 'LeftThigh', 'twist', -0.25), ('LeftShinTwist1', 'LeftFoot', 'twist', 0.60),
                ('LeftShinTwist2', 'LeftFoot', 'twist', 0.30), ('LeftDeltoid', 'LeftUpperArm', 'swing', 0.50),
                ('LeftPec', 'LeftUpperArm', 'swing', 0.16), ('LeftScapula', 'LeftUpperArm', 'swing', 0.14),
                ('LeftGlute', 'LeftThigh', 'swing', 0.30), ('LeftPatella', 'LeftShin', 'swing', 0.50),
                ('LeftTrap', 'LeftClavicle', 'all', 0.50), ('LeftLat', 'LeftUpperArm', 'swing', 0.25),
                ('LeftElbow', 'LeftForearm', 'swing', 0.50), ('LeftWrist', 'LeftHand', 'swing', 0.50),
                ('LeftGroin', 'LeftThigh', 'swing', 0.50), ('LeftAnkle', 'LeftFoot', 'swing', 0.50)):
            d(bn, src, part, share)
        self.drive_map('LeftBicep', 'LeftForearm', 'x', [-150, -20], [-7, 0], 'x')
        self.drive_map('LeftCalf', 'LeftFoot', 'x', [0, 55], [0, 6], 'x')

    # ------------------------------------------------------------------------------------------ torso
    def w_torso(self, P):
        """the soft inner trunk's weights at the points P: the nine joints up the spine, the belly in front, the
        ribs at the sides, the back muscle under the arm"""
        J, tl = self.B['J'], self.B['tl']
        x, y = P[:, 0], P[:, 1]
        a = np.degrees(np.arctan2(np.abs(x), P[:, 2]))
        names = [f'Spine{q}' for q in range(1, 9)] + ['Chest']
        ys = np.array([J[n][1] for n in names])
        gap = np.diff(np.concatenate([[J['Hips'][1]], ys, [ys[-1] + 0.05]]))
        t = [smooth(ys[q] - 0.6 * gap[q], ys[q] + 0.6 * gap[q + 1], y) for q in range(9)] + [np.zeros(len(y))]
        yr, yx, ya, yh = tl['ribs'], tl['chest'], tl['armpit'], tl['hip']
        ri = 0.40 * band(a, 45, 70, 108, 132) * band(y, yr - 0.02, yr + 0.04, ya - 0.08, ya - 0.02)
        la = 0.45 * band(a, 96, 120, 148, 170) * band(y, yr + 0.03, yx, ya - 0.02, ya + 0.04)
        be = 0.40 * (1 - smooth(24, 66, a)) * band(y, yh + 0.01, yh + 0.07, yr - 0.03, yr + 0.03)
        keep = 1 - ri - la - be
        L = x > 0
        W = [('Hips', (1 - t[0]) * keep)] + [(names[q], (t[q] - t[q + 1]) * keep) for q in range(9)]
        return W + [('Belly', be), ('LeftRibs', ri * L), ('RightRibs', ri * ~L), ('LeftLat', la * L), ('RightLat', la * ~L)]

    def torso(self):
        B, J, tl, m, k = self.B, self.B['J'], self.B['tl'], self.sex == 'm', self.k
        fz = 1.0 if m else 0.87
        st = np.array(B['torso'])
        y0, y1 = st[0, 0], st[-1, 0]
        T = Loft([y0, y1], [(0, y0, 0), (0, y1, 0)], [(y, df, db, w, w, n, n, zc, 0.0) for (y, zc, w, df, db, n) in st])
        yc, yh, yi, yw, yr, yx, ya = (tl[q] for q in ('crotch', 'hip', 'iliac', 'waist', 'ribs', 'chest', 'armpit'))
        py, pwy, pdeg, pwd, pamp = B['pec']
        for s in (1, -1):
            T.bump(py, pwy, s * pdeg, pwd, pamp).bump(yx + 0.03, 0.07, s * 148, 22, 0.005)
        T.bump(0.5 * (yi + ya), 0.5 * (ya - yi), 180, 8, -0.006)
        self.torso_loft = T
        sy = J['Shoulder'][1]
        one = lambda mat, bone, PF: self.rig(mat, bone, PF, both=False)
        two = self.rig
        w0, w1 = yh + 0.050, yr + 0.045                      # the window in the belly: its bottom and its top
        win = lambda y: 1.0 + 45.0 * np.clip((y - w0) / (w1 - w0) / 0.34, 0, 1) ** 0.7 * (1 - 0.22 * smooth(0.72, 1.0, (y - w0) / (w1 - w0)))

        # ---- the soft inner trunk, from the pelvis unit up into the chest: hollowed in front, behind the window
        def hsoft(u, th):
            a = np.degrees(np.abs((th + np.pi) % (2 * np.pi) - np.pi))
            return -0.007 - 0.085 * fz * band(u, w0 - 0.03, w0 + 0.03, w1 + 0.03, w1 + 0.08) * (1 - smooth(34, 62, a))
        P, F = tube(T, yh + 0.030, yx + 0.030, 36, 48, h=hsoft)
        self.add('Suit', P, F, self.w_torso(P))

        # ---- the pelvis unit: narrow between the hip joints, wide at the belt; the belt's straps in a V
        pw = float(T.params(np.array([yh + 0.06]))[0, 2]) * 0.97
        prow = [(yc - 0.012, 0.030, 0.050, 0.055, 2.2), (yc + 0.015, 0.048, 0.078, 0.088, 2.3), (yc + 0.055, 0.062, 0.090, 0.104, 2.4),
                (yh - 0.015, 0.074, 0.092, 0.112, 2.5), (yh + 0.022, 0.118, 0.086, 0.112, 2.5), (yh + 0.050, pw, 0.082, 0.105, 2.4),
                (yh + 0.078, pw * 0.985, 0.080, 0.098, 2.4)]
        PB = Loft([prow[0][0], prow[-1][0]], [(0, prow[0][0], 0), (0, prow[-1][0], 0)],
                  [(y, df * fz, db * fz, w, w, n, n, 0, 0) for (y, w, df, db, n) in prow])
        one('Shell', 'Hips', tube(PB, prow[0][0], prow[-1][0], 14, 40, bevel=0.006))
        two('Trim', 'Hips', cplate(PB, yh - 0.030, yh + 0.051, lambda t: 2 + 50 * t, lambda t: 30 + 70 * t, 6, 8, h=lambda u, th, t: 0.016 - 0.009 * t, thick=0.010))
        two('Trim', 'Hips', cplate(PB, yh + 0.012, yh + 0.051, 100, 179.5, 3, 12, h=0.008, thick=0.008))
        two('Metal', 'Hips', ellipsoid(J['Hip'], (0.047 * k,) * 3, 12, 20))

        # ---- the belly unit on a middle joint of the loins: a black shell round the sides and the back, open in
        # front as a shield-shaped window in a grey frame. It goes over the pelvis unit and under the rib bands
        s0, s1 = yh + 0.055, w1 + 0.012
        one('Shell', 'Spine3', cplate(T, s0, s1, lambda t: win(s0 + (s1 - s0) * t), lambda t: 360 - win(s0 + (s1 - s0) * t), 18, 46,
                                      h=lambda u, th, t: 0.004 - 0.010 * smooth(0.72, 1.0, t), thick=0.007))
        one('Trim', 'Spine3', cplate(T, s0 + 0.014, s1 - 0.034, 173, 187, 6, 4, h=0.008, thick=0.006))       # a cover over the spine, behind
        f0, f1 = w0 + 0.012, w1 + 0.006
        two('Trim', 'Spine3', cplate(T, f0, f1, lambda t: win(f0 + (f1 - f0) * t) - 1.5, lambda t: win(f0 + (f1 - f0) * t) + 9, 14, 5, h=0.010, thick=0.009))
        one('Trim', 'Spine3', cplate(T, w1 - 0.016, w1 + 0.008, -win(w1) - 9, win(w1) + 9, 3, 16, h=0.011, thick=0.009))
        one('Trim', 'Belly', cplate(T, w0 - 0.030, w0 + 0.022, -14, 14, 4, 7, h=0.013, thick=0.010))

        # ---- the spine inside the window: a block on each of the nine joints, a disc under it, struts at its sides
        names = [f'Spine{q}' for q in range(1, 9)] + ['Chest']
        ys = [J[n][1] for n in names]
        ys[6:] = [ys[5] + 0.036 * q for q in (1, 2, 3)]            # the upper three sit closer together, behind the chest's lower edge
        for q, n in enumerate(names):
            c = np.array([0.0, ys[q], 0.034 * fz])
            one('Metal', n, box(c, (0.026 * k, 0.012, 0.018 * fz), r=0.005))
            one('Trim', n, box(c + [0, 0, 0.019 * fz], (0.013 * k, 0.007, 0.004), r=0.002))
            one('Suit', n, lathe(c - [0, 0.030, 0], (0, 1, 0), [(0.013 * k, 0.0), (0.013 * k, 0.020)], 10))
            two('Metal', n, rod(c + [0.024 * k, 0, 0], c + [0.047 * k, 0.016, -0.012], 0.0045, 6))

        # ---- the lower rib cage: three bands that overlap like the plates of a lobster's tail
        r0, r3 = w1 - 0.020, yx - 0.047
        for q in range(3):
            a, b = r0 + (r3 - r0) * q / 3, r0 + (r3 - r0) * (q + 1) / 3 + 0.012
            one('Trim', f'Spine{6 + q}', cplate(T, a, b, 41, 319, 4, 40, h=lambda u, th, t: 0.008 - 0.013 * t, thick=0.006))

        # ---- the chest: a grey frame (the yoke), black shells on it, a skirt that the rib bands slide under
        one('Trim', 'Chest', tube(T, yx - 0.035, y1 - 0.004, 22, 48, h=0.002, bevel=0.008))
        one('Trim', 'Chest', cplate(T, yx - 0.072, yx - 0.030, 0.5, 359.5, 3, 49, h=0.009, thick=0.007))
        one('Trim', 'Chest', cplate(T, w1 + 0.014, yx - 0.028, -44, 44, 4, 16, h=0.024, thick=0.008))       # the plate under the chest shells
        if m:
            two('Shell', 'Chest', cplate(T, yx - 0.026, sy + 0.034, 6, lambda t: 58 - 22 * smooth(0.40, 1.0, t), 12, 14, h=0.021, thick=0.017))
            two('AccentL', 'Chest', panel(T, yx - 0.037, yx - 0.027, 9, 57, h=0.0225, g=0.0006, r=0.002, dome=0.0))
        else:
            two('Shell', 'Chest', cplate(T, yx - 0.052, yx + 0.046, 5, 62, 10, 14, h=0.014, thick=0.012))
            two('Shell', 'Chest', cplate(T, yx + 0.052, sy + 0.028, 7, lambda t: 54 - 20 * t, 7, 10, h=0.012, thick=0.010))
            two('AccentL', 'Chest', panel(T, yx - 0.064, yx - 0.056, 10, 30, h=0.0245, g=0.0006, r=0.002, dome=0.0))
        one('Trim', 'Sternum', cplate(T, yx - 0.028, ya + 0.046, -4.5, 4.5, 8, 4, h=0.023, thick=0.014))
        two('Trim', 'LeftRibs', cplate(T, yx - 0.020, ya - 0.035, 66, 110, 5, 8, h=0.009, thick=0.007))
        two('Trim', 'LeftTrap', cplate(T, sy + 0.012, sy + 0.064, 40, 140, 5, 12, h=0.010, thick=0.008))
        two('Shell', 'Chest', cplate(T, yx - 0.020, ya + 0.046, lambda t: 154 - 34 * smooth(0.42, 0.62, t), 174, 10, 9, h=0.014, thick=0.012))
        # the plate on the back under the armpit goes a quarter of the way with the arm: a round one, on its joint, so
        # that turning shows only as its hub turning
        ul, tl_ = np.array([J['Lat'][1]]), np.array([math.radians(133.0)])
        cl, nl = T.surf(ul, tl_)[0], T.normal(ul, tl_)[0]
        two('Shell', 'LeftLat', lathe(cl - nl * 0.008, nl, [(0.036 * k, 0.0), (0.036 * k, 0.018), (0.031 * k, 0.022), (0.015 * k, 0.022), (0.015 * k, 0.016)], 18))
        two('Metal', 'LeftLat', box(cl + nl * 0.010, (0.006 * k, 0.012 * k, 0.004), frame_y((0, 1, 0), x=np.cross((0, 1, 0), nl)), r=0.002))
        two('AccentL', 'Chest', panel(T, yx - 0.050, yx - 0.044, 31, 39, h=0.0016, g=0.0, r=0.002, dome=0.0, base=0.024))     # a small mark on the plate under the chest

    # ------------------------------------------------------------------------------------------ neck and head
    def neck_head(self):
        B, J, k = self.B, self.B['J'], self.k
        rw = B['neck_r'][0]
        names = ['Neck1', 'Neck2', 'Neck3', 'Head']
        # a soft dark core through the neck, then a steel segment on each neck bone with a thin rod at each side
        n0, n1 = J['Neck1'] + [0, -0.05, -0.004], J['Head'] + [0, 0.03, 0.002]
        lo = Loft([0, 1], [n0, n1], [(0.0, *([rw * 0.62] * 4), 2.0, 2.0, 0, 0), (1.0, *([rw * 0.62] * 4), 2.0, 2.0, 0, 0)])
        P, F = tube(lo, 0.0, 1.0, 14, 14)
        y = P[:, 1]
        cut = lambda n, a, b: smooth(J[n][1] - a, J[n][1] + b, y)
        c1, c2, c3, ch = cut('Neck1', 0.018, 0.018), cut('Neck2', 0.018, 0.018), cut('Neck3', 0.018, 0.018), cut('Head', 0.018, 0.012)
        self.add('Suit', P, F, [('Chest', 1 - c1), ('Neck1', c1 * (1 - c2)), ('Neck2', c2 * (1 - c3)), ('Neck3', c3 * (1 - ch)), ('Head', ch)])
        for a, b in zip(names[:3], names[1:]):
            p, q = J[a], J[b]
            ax, ln = unit(q - p), np.linalg.norm(q - p)
            r = rw * 0.80
            self.rig('Metal', a, lathe(p, ax, [(r * 0.78, 0.10 * ln), (r, 0.22 * ln), (r, 0.70 * ln), (r * 0.78, 0.84 * ln)], 16), both=False)
            self.rig('Metal', a, rod(p + [rw * 0.98, 0.1 * ln, -0.004], p + ax * 0.86 * ln + [rw * 0.98, 0, -0.004], 0.0045, 6))
        self.rig('Metal', 'Chest', lathe(J['Neck1'] + [0, -0.030, 0.0], (0, 1, 0), [(rw * 1.25, 0.0), (rw * 1.25, 0.012), (rw * 1.0, 0.024)], 20), both=False)
        # the head: a skull with a jaw, its front shaped to carry the screen
        s, ye = B['head_s'], B['eye_y']
        rows = [(-0.128, 0.026, 0.022, 0.030, 0.030, 2.2, 2.0), (-0.116, 0.026, 0.040, 0.058, 0.055, 2.3, 2.0),
                (-0.095, 0.016, 0.055, 0.076, 0.066, 2.5, 2.0), (-0.066, 0.007, 0.066, 0.089, 0.078, 2.6, 2.05),
                (-0.030, 0.003, 0.073, 0.096, 0.090, 2.65, 2.1), (0.000, 0.002, 0.0755, 0.099, 0.096, 2.65, 2.15),
                (0.040, 0.000, 0.0775, 0.097, 0.0985, 2.5, 2.1)]
        for t in (0.25, 0.45, 0.62, 0.76, 0.87, 0.95, 0.99):          # the dome: an ellipse's profile up to the crown
            k = math.sqrt(1 - t * t)
            rows.append((0.040 + 0.076 * t, -0.010 * t, 0.0775 * k, 0.097 * k, 0.0985 * k, 2.5 - 0.5 * t, 2.1 - 0.1 * t))
        st = [(ye + dy * s, df * s, db * s, w * s, w * s, nf, nb, zc * s, 0.0) for (dy, zc, w, df, db, nf, nb) in rows]
        hl = Loft([st[0][0], st[-1][0]], [(0, st[0][0], 0), (0, st[-1][0], 0)], st)
        self.head_loft = hl
        us = np.unique(np.concatenate([np.linspace(st[0][0], st[-1][0], 30), [st[-1][0] - 0.002 * s, st[-1][0] - 0.006 * s]]))
        P, F, U = hl.mesh(us, 40, cap0=0.006 * s, cap1=0.0015 * s)
        self.add('Shell', P, F, [('Head', 1)])
        # ears: a pod on each side, with the side's colour in its middle. Each has its own bone: an ear can turn
        ec = np.array([0.0765 * s, ye - 0.008 * s, -0.012 * s])
        self.bone('LeftEar', 'Head', ec, 'ear.L', both=True)
        self.add('Trim', *ellipsoid(ec, (0.0085 * s, 0.031 * s, 0.019 * s)), [('LeftEar', 1)], both=True)
        self.add('AccentL', *ellipsoid(ec + [0.0055 * s, 0, 0], (0.0045 * s, 0.016 * s, 0.010 * s), 8, 12), [('LeftEar', 1)], both=True)
        # the screen and its frame
        y0, y1 = ye - 0.100 * s, ye + 0.060 * s
        self.add('Trim', *plate(hl, y0 - 0.005 * s, y1 + 0.005 * s, -64, 64, h=0.0012, nu=25, nth=31, p=3.6, taper=-0.10), [('Head', 1)])
        self.add('Screen', *plate(hl, y0, y1, -60, 60, h=0.0022, nu=27, nth=33, p=3.6, taper=-0.10), [('Head', 1)])

    # ------------------------------------------------------------------------------------------ arms
    def w_arm(self, P):
        """the soft inner arm's weights at the points P: the twist rings along it, a ring of skin at the elbow and
        one at the wrist that go half way with the joint, the upper arm's belly in front"""
        J = self.B['J']
        sh, el, wr = J['Shoulder'], J['Elbow'], J['Wrist']
        a1, a2 = unit(el - sh), unit(wr - el)
        la, lb = np.linalg.norm(el - sh), np.linalg.norm(wr - el)
        low = (P - el) @ (a1 + a2) > 0
        fu = np.clip((P - sh) @ a1 / la, 0, 1.2)
        gu = np.clip((P - el) @ a2 / lb, -0.2, 1.3)
        d = np.where(low, gu * lb, fu * la - la)                   # metres along the arm, from the elbow
        e = smooth(-0.025, 0.025, d)
        ax = np.where(low[:, None], el + gu[:, None] * lb * a2, sh + fu[:, None] * la * a1)
        c = unit(P - ax)[:, 2]                                     # 1 in front, -1 behind
        hat = lambda x, xs, q: np.interp(x, xs, np.eye(len(xs))[q])
        ux, gx = [0.34, 0.54, 0.74], [0.26, 0.44, 0.64, 0.84]
        hd = smooth(0.93, 1.05, gu)
        ch = [(1 - e) * hat(fu, ux, q) for q in range(3)] + [e * hat(gu, gx, q) * (1 - hd) for q in range(4)] + [e * hd]
        nm = ['LeftUpperArmTwist1', 'LeftUpperArmTwist2', 'LeftUpperArm', 'LeftForearm', 'LeftForearmTwist1', 'LeftForearmTwist2',
              'LeftForearmTwist3', 'LeftHand']
        de = 0.5 * (1 - smooth(0.05, 0.30, fu)) * (1 - e)
        elb = (0.62 - 0.18 * c) * (1 - smooth(0.0, 0.048, np.abs(d)))
        bi = 0.5 * np.exp(-((fu - 0.52) / 0.22) ** 2) * smooth(-0.2, 0.7, c) * (1 - e)
        wri = 0.4 * (1 - smooth(0.0, 0.13, np.abs(gu - 1.0)))
        keep = np.clip(1 - de - elb - bi - wri, 0, 1)
        return [(n, w * keep) for n, w in zip(nm, ch)] + [('LeftDeltoid', de), ('LeftElbow', elb), ('LeftBicep', bi), ('LeftWrist', wri)]

    def arms(self):
        B, J, k = self.B, self.B['J'], self.k
        sh, el, wr = J['Shoulder'], J['Elbow'], J['Wrist']
        la, lb = np.linalg.norm(el - sh), np.linalg.norm(wr - el)
        L = la + lb
        ue = la / L
        a1, a2 = unit(el - sh), unit(wr - el)
        st = B['arm'].copy()
        st[:, 0] = np.interp(st[:, 0], [-0.13, 0.0, 0.534, 1.0, 1.05], [-0.13, 0.0, ue, 1.0, 1.05])
        lo = Loft([0.0, ue, 1.0], [sh, el, wr], st)
        self.arm_loft, self.ue = lo, ue
        two = self.rig
        zero = np.zeros(24)
        rfu = float(lo.radius(np.linspace(ue - 0.30, ue - 0.08, 24), zero).max()) + 0.002      # the front's radius, above the elbow
        rff = float(lo.radius(np.linspace(ue + 0.06, ue + 0.26, 24), zero).max()) + 0.002      # and below it

        # ---- the soft inner arm: thin at the shoulder, where it runs into the ball
        P, F = tube(lo, 0.035 / L, 1.0, 44, 16, h=lambda u, th: -(0.007 + 0.020 * (1 - smooth(0.06 / L, 0.16 / L, u))))
        self.add('Suit', P, F, self.w_arm(P), both=True)

        # ---- the shoulder: a strut from the chest, a steel ball at the joint (the same from every angle), a bearing
        # at its front, and a black cap over it that goes half way with the arm. The cap is a piece of a ball shell
        # round the joint, so it slides over the ball; nothing of the arm comes nearer the joint than its outside
        rb = 0.047 * k
        p0 = np.array([0.42 * sh[0], sh[1] - 0.004, sh[2] - 0.004])
        ls = np.linalg.norm(sh - p0)
        two('Trim', 'LeftClavicle', lathe(p0, sh - p0, [(0.044 * k, 0.0), (0.044 * k, ls - 0.094 * k), (0.018 * k, ls - 0.072 * k), (0.018 * k, ls)], 16))
        two('Metal', 'LeftClavicle', ellipsoid(sh, (rb,) * 3, 12, 20))
        c = sh + [0, 0, 0.028 * k]
        two('Metal', 'LeftClavicle', lathe(c, (0, 0, 1), [(0.033 * k, 0.0), (0.033 * k, 0.016 * k), (0.029 * k, 0.019 * k),
                                                          (0.022 * k, 0.019 * k), (0.022 * k, 0.012 * k)], 20))
        two('Trim', 'LeftClavicle', lathe(c, (0, 0, 1), [(0.013 * k, 0.010 * k), (0.013 * k, 0.020 * k), (0.008 * k, 0.022 * k)], 12))
        for q in range(8):
            t = q * math.pi / 4
            two('Suit', 'LeftClavicle', lathe(c + [0.024 * k * math.cos(t), 0.024 * k * math.sin(t), 0.018 * k], (0, 0, 1),
                                              [(0.0028 * k, 0.0), (0.0028 * k, 0.003)], 6))
        R = 0.062 * k
        two('Shell', 'LeftDeltoid', cplate(ball_loft(sh, R), lambda th: R * (0.10 + 0.50 * np.cos(th)), R * 0.945, 5, 175, 8, 24,
                                           h=0.012 * k, thick=0.012 * k))
        two('Metal', 'LeftUpperArmTwist1', rod(sh + a1 * 0.020 * k, sh + a1 * 0.090 * k, 0.024 * k, 12))

        # ---- the upper arm: a collar and a sleeve on the two twist bones (rings that turn against each other), then
        # a shell on the arm bone that is cut away in front, on the inside of the elbow's bend
        D = lambda d: d / L
        d0 = 0.066 * k
        cA = la - 2.85 * rfu                                       # where the cut on the inside of the bend begins
        cu = lambda th: np.maximum(0.045 * k, 2.85 * rfu * np.maximum(np.cos(th), 0.0))
        aE = cA - 0.042
        two('Shell', 'LeftUpperArmTwist1', tube(lo, D(d0), D(aE), 6, 24, h=lambda u, th: 0.002 - 0.022 * k * (1 - smooth(D(d0), D(d0 + 0.026), u))))
        two('Shell', 'LeftUpperArmTwist2', tube(lo, D(aE + 0.002), D(cA - 0.002), 4, 24, h=0.002))
        two('Shell', 'LeftUpperArm', tube(lo, D(cA), lambda th: D(np.maximum(la - cu(th), cA + 0.003)), 7, 24, h=0.002))
        two('Trim', 'LeftUpperArmTwist1', panel(lo, D(d0 + 0.028), D(aE - 0.002), 46, 134, h=0.003, r=0.008, base=0.002))
        two('AccentL', 'LeftUpperArmTwist2', panel(lo, D(aE + 0.016), D(aE + 0.023), 50, 130, h=0.003, g=0.0005, r=0.002, dome=0.0, base=0.002))

        # ---- the elbow: a hinge. The barrel with its end discs and the cap over the point of the elbow are on the
        # helper that goes half way with the forearm; cheeks from the upper arm and a tongue from the forearm hold it
        hw = 0.036 * k
        two('Metal', 'LeftElbow', lathe(el - [hw + 0.008, 0, 0], (1, 0, 0), [(0.030 * k, 0.0), (0.030 * k, 0.008), (0.021 * k, 0.010),
                                                                             (0.021 * k, 2 * hw + 0.006), (0.030 * k, 2 * hw + 0.008), (0.030 * k, 2 * hw + 0.016)], 16))
        two('Shell', 'LeftElbow', cplate(drum_loft(el, 0.046 * k, 0.030 * k, front=(0, 0, -1)), -0.024 * k, 0.024 * k, -40, 40, 3, 9, h=0.008 * k, thick=0.031 * k))
        Ru, Rf = frame_y(a1), frame_y(a2)
        for s in (-1, 1):
            two('Metal', 'LeftUpperArm', box(el - a1 * 0.030 + [s * (hw - 0.004), 0, 0], (0.0045, 0.042, 0.017 * k), Ru, r=0.004))
        two('Metal', 'LeftForearm', box(el + a2 * 0.032, (0.015 * k, 0.045, 0.015 * k), Rf, r=0.004))

        # ---- the forearm: a shell on the forearm bone, cut away in front like the upper arm's; three sleeves on the
        # twist bones, which turn with the hand more and more toward the wrist; a knurled ring on the wrist's helper
        cF = 2.85 * rff
        cf = lambda th: np.maximum(0.045 * k, 2.85 * rff * np.maximum(np.cos(th), 0.0))
        two('Shell', 'LeftForearm', tube(lo, lambda th: ue + D(np.minimum(cf(th), cF - 0.003)), ue + D(cF), 6, 24, h=0.002))
        e = np.linspace(cF + 0.002, lb - 0.030 * k, 4)
        for q in range(3):
            two('Shell', f'LeftForearmTwist{q + 1}', tube(lo, ue + D(e[q]), ue + D(e[q + 1] - 0.002), 5, 24, h=0.002))
        kn = [(0.026, 0.0), (0.031, 0.002), (0.031, 0.006), (0.028, 0.008), (0.031, 0.010), (0.031, 0.014), (0.028, 0.016), (0.031, 0.018),
              (0.031, 0.022), (0.026, 0.024)]
        two('Metal', 'LeftWrist', lathe(wr - a2 * 0.024 * k, a2, [(r * k, z * k) for r, z in kn], 20))

    # ------------------------------------------------------------------------------------------ hands
    def hands(self):
        B, J = self.B, self.B['J']
        W0 = J['Wrist']
        s, sw = B['hand_s'], B['hand_w']
        d = J['Wrist'] - J['Elbow']
        d = unit(np.array([0.5 * d[0], d[1], 0.0]))               # down the hand: it hangs straight, a little outward
        a = np.array([0.0, 0.0, 1.0])                             # across the palm, toward the thumb: exactly forward,
                                                                  # so a finger closes about the z axis and nothing else
        n = np.cross(d, a)                                        # out of the palm (toward the thigh)
        self.hand_axes = (d, a, n)
        # fingers: (name, across the palm, down from the wrist, the three lengths, thickness, lean toward the thumb in degrees)
        # the middle finger comes first: the kit takes the hand's direction from its first child
        fingers = [('Middle', 0.0090, 0.0975, (0.050, 0.030, 0.025), 0.0092, 0.5),
                   ('Index', 0.0295, 0.0935, (0.046, 0.026, 0.023), 0.0090, 3.0),
                   ('Ring', -0.0115, 0.0920, (0.046, 0.028, 0.024), 0.0086, -2.5),
                   ('Pinky', -0.0300, 0.0820, (0.036, 0.020, 0.021), 0.0076, -6.0)]
        # a bone in the palm for each finger, then the pads: the ball of the thumb, the heel of the hand, the web
        root = lambda ax: W0 + d * 0.030 * s + a * ax * 0.55 * sw
        for name, ax, dn, lens, r, lean in fingers:
            self.bone(f'Left{name}0', 'LeftHand', root(ax), f'digit.{name.lower()}.0.L', both=True)
        tp = W0 + d * 0.026 * s + a * 0.022 * sw + n * 0.010 * sw          # the root of the thumb
        self.bone('LeftThenar', 'LeftHand', tp, 'thenar.L', both=True)
        self.bone('LeftHypothenar', 'LeftHand', root(-0.0300), 'hypothenar.L', both=True)
        self.bone('LeftWeb', 'LeftHand', tp + d * 0.012 * s, 'web.L', both=True)
        self.drive('LeftThenar', 'LeftThumb1', 'all', 0.60)
        self.drive('LeftHypothenar', 'LeftPinky0', 'all', 0.70)
        self.drive('LeftWeb', 'LeftThumb1', 'all', 0.35)
        # the wrist block and a soft core on the hand; a rigid plate on each palm bone, so the palm can cup and fan
        Rh = np.stack([np.cross(d, n), d, n], 1)
        self.rig('Metal', 'LeftHand', box(W0 + d * 0.014 * s, (0.023 * sw, 0.020 * s, 0.012 * sw), Rh, r=0.004))
        self.rig('Suit', 'LeftHand', ellipsoid(W0 + d * 0.056 * s, (0.008 * sw, 0.036 * s, 0.034 * sw), 8, 12))
        for name, ax, dn, lens, r, lean in fingers:
            p0, p1 = root(ax), W0 + d * dn * s + a * ax * sw
            dr = unit(p1 - p0)
            self.rig('Shell', f'Left{name}0', box(0.5 * (p0 + p1) + dr * 0.003, (0.0098 * sw, 0.5 * np.linalg.norm(p1 - p0) + 0.009, 0.0105 * sw),
                                                  np.stack([np.cross(dr, n), dr, n], 1), r=0.004))
        self.rig('Shell', 'LeftThenar', ellipsoid(tp + d * 0.014 * s + n * 0.003, (0.012 * sw, 0.022 * s, 0.013 * sw), 8, 12))
        self.rig('Shell', 'LeftHypothenar', ellipsoid(W0 + d * 0.042 * s - a * 0.031 * sw + n * 0.006 * sw, (0.011 * sw, 0.024 * s, 0.011 * sw), 8, 12))
        self.rig('Suit', 'LeftWeb', ellipsoid(tp + d * 0.030 * s + a * 0.008 * sw, (0.007 * sw, 0.013 * s, 0.011 * sw), 6, 10))
        curl = (10.0, 16.0, 10.0)           # the relaxed bend of each joint in the rest pose, degrees
        self.digits = {}
        for name, ax, dn, lens, r, lean in fingers:
            p = W0 + d * dn * s + a * ax * sw
            ang = 0.0
            dirs = []
            base = unit(d + a * math.tan(math.radians(lean)))
            for j in range(3):
                ang += math.radians(curl[j])
                dirs.append(unit(base * math.cos(ang) + n * math.sin(ang)))
            self.finger(name, p, dirs, [x * s for x in lens], r * sw, f'Left{name}0')
        # the thumb: its first bone starts near the wrist and points forward, down and into the palm
        dirs = [unit(0.60 * d + 0.64 * a + 0.46 * n), unit(0.72 * d + 0.50 * a + 0.46 * n), unit(0.80 * d + 0.38 * a + 0.46 * n)]
        self.finger('Thumb', tp, dirs, [0.046 * s, 0.034 * s, 0.028 * s], 0.0112 * sw, 'LeftHand', fat=1.45, axis=np.cross(dirs[1], n))
        # where a handle sits: close under the wrist, a little toward the thumb. The same place, in the arm's
        # measure, as on the engine's first mannequin, so that a two-handed grip written for one fits the other
        self.grip = d * 0.037 * s + a * 0.021 * s

    def finger(self, name, p, dirs, lens, r, parent, fat=1.0, axis=(0.0, 0.0, 1.0)):
        """three rigid segments, each with a hinge barrel at its root"""
        role = name.lower()
        prev = parent
        ax = unit(np.asarray(axis, float))
        for k in range(3):
            bn = f'Left{name}{k + 1}'
            self.bone(bn, prev, p, f'digit.{role}.{k + 1}.L', both=True)
            q = p + dirs[k] * lens[k]
            rk = r * (1.0, 0.93, 0.85)[k] * (fat if k == 0 else 1.0)
            r2 = r * (0.93, 0.85, 0.74)[k]
            st = [(0.0, rk, rk, rk, rk, 2.0, 2.0, 0, 0), (1.0, r2, r2, r2, r2, 2.0, 2.0, 0, 0)]
            side = unit(np.cross(dirs[k], [0.3, 0.2, 0.9]))
            lo = Loft([0, 1], [p, q], st, front=unit(np.cross(side, dirs[k])), side=side)
            P, F, U = lo.mesh(np.linspace(0.10, 1, 5), 10, cap0=rk * 0.5, cap1=r2 * (1.0 if k == 2 else 0.6), kc=2)
            self.add('Shell', P, F, [(bn, 1)], both=True)
            self.rig('Metal', bn, lathe(p - ax * rk * 1.2, ax, [(rk * 1.08, 0.0), (rk * 1.08, rk * 2.4)], 8))
            self.digits.setdefault(name, []).append((bn, dirs[k].copy()))
            prev, p = bn, q

    # ------------------------------------------------------------------------------------------ legs
    def w_leg(self, P):
        """the soft inner leg's weights at the points P: the twist rings, the crease in front of the hip and the seat
        behind it, a ring at the knee and one at the ankle that go half way with the joint, the calf's belly"""
        J = self.B['J']
        hp, kn, an = J['Hip'], J['Knee'], J['Ankle']
        a1, a2 = unit(kn - hp), unit(an - kn)
        la, lb = np.linalg.norm(kn - hp), np.linalg.norm(an - kn)
        low = (P - kn) @ (a1 + a2) > 0
        fu = np.clip((P - hp) @ a1 / la, -0.2, 1.2)
        gu = np.clip((P - kn) @ a2 / lb, -0.2, 1.3)
        d = np.where(low, gu * lb, fu * la - la)                   # metres along the leg, from the knee
        kk = smooth(-0.03, 0.03, d)
        ax = np.where(low[:, None], kn + gu[:, None] * lb * a2, hp + fu[:, None] * la * a1)
        c = unit(P - ax)[:, 2]                                     # 1 in front, -1 behind
        hat = lambda x, xs, q: np.interp(x, xs, np.eye(len(xs))[q])
        ux, gx = [0.26, 0.52, 0.76], [0.30, 0.48, 0.78]
        ft = smooth(0.92, 1.04, gu)
        ch = [(1 - kk) * hat(fu, ux, q) for q in range(3)] + [kk * hat(gu, gx, q) * (1 - ft) for q in range(3)] + [kk * ft]
        nm = ['LeftThighTwist1', 'LeftThighTwist2', 'LeftThigh', 'LeftShin', 'LeftShinTwist2', 'LeftShinTwist1', 'LeftFoot']
        top = (1 - smooth(0.0, 0.30, fu)) * (1 - kk)
        fr = smooth(-0.55, 0.65, c)
        gro, glu = 0.75 * top * fr, 0.70 * top * (1 - fr)
        kne = (0.62 + 0.18 * c) * (1 - smooth(0.0, 0.06, np.abs(d)))
        ca = 0.5 * np.exp(-((gu - 0.30) / 0.17) ** 2) * smooth(-0.2, 0.7, -c) * kk
        ank = 0.4 * (1 - smooth(0.0, 0.11, np.abs(gu - 1.0)))
        keep = np.clip(1 - gro - glu - kne - ca - ank, 0, 1)
        return [(n, w * keep) for n, w in zip(nm, ch)] + [('LeftGroin', gro), ('LeftGlute', glu), ('LeftPatella', kne), ('LeftCalf', ca), ('LeftAnkle', ank)]

    def legs(self):
        B, J, k = self.B, self.B['J'], self.k
        hp, kn, an = J['Hip'], J['Knee'], J['Ankle']
        la, lb = np.linalg.norm(kn - hp), np.linalg.norm(an - kn)
        L = la + lb
        uk = la / L
        a1, a2 = unit(kn - hp), unit(an - kn)
        st = B['leg'].copy()
        st[:, 4] *= np.interp(st[:, 0], [0.0, 0.25, 0.40], [0.78, 0.86, 1.0])       # slimmer on the inside, high up: the thighs do not meet
        st[:, 0] = np.interp(st[:, 0], [-0.075, 0.0, 0.5105, 1.0, 1.045], [-0.075, 0.0, uk, 1.0, 1.045])
        lo = Loft([0.0, uk, 1.0], [hp, kn, an], st)
        self.leg_loft, self.uk = lo, uk
        two = self.rig
        D = lambda d: d / L
        s = la / 0.438                                             # the thigh's length against the man's
        pi = np.full(24, np.pi)
        rbt = float(lo.radius(np.linspace(uk - 0.30, uk - 0.07, 24), pi).max()) + 0.002       # the back's radius, above the knee
        rbs = float(lo.radius(np.linspace(uk + 0.07, uk + 0.24, 24), pi).max()) + 0.002       # and below it

        # ---- the soft inner leg: thin at the hip, where it runs into the ball
        P, F = tube(lo, 0.05 / L, 1.0, 46, 18, h=lambda u, th: -(0.008 + 0.034 * (1 - smooth(0.08 / L, 0.20 / L, u))))
        self.add('Suit', P, F, self.w_leg(P), both=True)

        # ---- the hip: a steel ball on the pelvis (it is added with the pelvis unit), a neck from it into the thigh,
        # a bearing ring in front on the helper that goes half way with the thigh, a cap behind on the seat's helper
        two('Metal', 'LeftThighTwist1', rod(hp + a1 * 0.020 * k, hp + a1 * 0.110 * s, 0.024 * k, 12))
        two('Metal', 'LeftGroin', lathe(hp + np.array([0.008, 0, 0.030]) * k, (0.25, 0, 1), [(0.033 * k, 0.0), (0.033 * k, 0.013 * k), (0.028 * k, 0.016 * k),
                                                                                  (0.020 * k, 0.016 * k), (0.020 * k, 0.009 * k)], 18))
        R = 0.062 * k
        two('Shell', 'LeftGlute', cplate(ball_loft(hp, R), -0.45 * R, 0.70 * R, 122, 182, 7, 9, h=0.008 * k, thick=0.008 * k))

        # ---- the thigh. Its front must be open high up (the thigh lifts 120 degrees toward the belly) and its back
        # must be open low down (the knee bends 140), so no ring can go all the way round: a guard over the outside
        # and the back on the first twist bone, a strap under it on the second, and the front shell on the thigh bone
        dtop = lambda th: s * (0.120 + 0.050 * np.cos(th) - 0.015 * np.sin(th) + 0.020 * np.cos(2 * th))
        ck = lambda th: np.maximum(0.055 * k, 2.85 * rbt * np.maximum(-np.cos(th), 0.0))
        cT = la - 2.85 * rbt                                       # where the cut on the inside of the knee's bend begins
        two('Trim', 'LeftGroin', cplate(lo, D(0.105 * s), D(0.165 * s), -50, 36, 4, 10, h=0.002, thick=0.012))     # a plate over the top of the thigh's front
        two('Shell', 'LeftGroin', panel(lo, D(0.110 * s), D(0.160 * s), -44, 30, h=0.004, r=0.010, base=0.002))
        two('Trim', 'LeftThighTwist1', cplate(lo, lambda th: D(np.minimum(dtop(th), cT - 0.040)), D(cT - 0.036), 40, 232, 7, 22, h=0.002, thick=0.012))
        two('Trim', 'LeftThighTwist2', cplate(lo, D(cT - 0.034), D(cT - 0.002), 34, 226, 3, 20, h=0.002, thick=0.012))
        two('Trim', 'LeftThigh', tube(lo, D(cT), lambda th: D(np.maximum(la - ck(th), cT + 0.003)), 9, 32, h=0.002))
        two('Shell', 'LeftThigh', panel(lo, D(cT + 0.012), D(la - 0.072 * k), -58, 58, h=0.0045, r=0.030, dome=0.0016, base=0.002))

        # ---- the knee: a hinge with end discs and the kneecap in its grey surround on the helper that goes half way
        # with the shin; cheeks from the thigh, a tongue from the shin
        hw = 0.045 * k
        two('Metal', 'LeftPatella', lathe(kn - [hw + 0.008, 0, 0], (1, 0, 0), [(0.040 * k, 0.0), (0.040 * k, 0.008), (0.028 * k, 0.010),
                                                                               (0.028 * k, 2 * hw + 0.006), (0.040 * k, 2 * hw + 0.008), (0.040 * k, 2 * hw + 0.016)], 18))
        DL = drum_loft(kn, 0.056 * k, 0.040 * k)
        two('Trim', 'LeftPatella', cplate(DL, -0.033 * k, 0.033 * k, -44, 44, 3, 9, h=0.004 * k, thick=0.030 * k))
        two('Shell', 'LeftPatella', cplate(DL, -0.028 * k, 0.028 * k, -37, 37, 3, 9, h=0.011 * k, thick=0.009))
        Ru, Rf = frame_y(a1), frame_y(a2)
        for q in (-1, 1):
            two('Metal', 'LeftThigh', box(kn - a1 * 0.035 + [q * (hw - 0.005), 0, 0], (0.005, 0.050, 0.022 * k), Ru, r=0.004))
        two('Metal', 'LeftShin', box(kn + a2 * 0.040, (0.019 * k, 0.055, 0.019 * k), Rf, r=0.004))

        # ---- the shin: a front shell on the shin bone, cut away behind (the inside of the knee's bend); two sleeves
        # on the twist bones below it, which turn with the foot
        cS = 2.85 * rbs
        cs = lambda th: np.maximum(0.055 * k, 2.85 * rbs * np.maximum(-np.cos(th), 0.0))
        two('Shell', 'LeftShin', tube(lo, lambda th: uk + D(np.minimum(cs(th), cS - 0.003)), uk + D(cS), 7, 28, h=0.002))
        e = [cS + 0.002, cS + 0.002 + 0.52 * (lb - 0.047 * k - cS), lb - 0.045 * k]
        two('Shell', 'LeftShinTwist2', tube(lo, uk + D(e[0]), uk + D(e[1] - 0.002), 6, 28, h=0.002))
        two('Shell', 'LeftShinTwist1', tube(lo, uk + D(e[1]), uk + D(e[2]), 6, 28, h=0.002))
        two('Trim', 'LeftShin', panel(lo, uk + D(0.075 * k), uk + D(cS - 0.006), 26, 32, h=0.0025, g=0.0005, r=0.002, dome=0.0, base=0.002))
        two('AccentL', 'LeftShin', panel(lo, uk + D(0.080 * k), uk + D(0.100 * k), 82, 98, h=0.003, g=0.0005, r=0.003, dome=0.0, base=0.002))

        # ---- the ankle: a steel ball and a pin with end discs on the helper that goes half way with the foot
        two('Metal', 'LeftShin', rod(an - a2 * 0.070 * k, an - a2 * 0.010, 0.021 * k, 10))
        two('Metal', 'LeftAnkle', ellipsoid(an, (0.030 * k,) * 3, 10, 16))
        two('Metal', 'LeftAnkle', lathe(an - [0.037 * k, 0, 0], (1, 0, 0), [(0.021 * k, 0.0), (0.021 * k, 0.006), (0.012 * k, 0.008), (0.012 * k, 0.066 * k),
                                                                            (0.021 * k, 0.068 * k), (0.021 * k, 0.074 * k)], 14))

    # ------------------------------------------------------------------------------------------ feet
    def feet(self):
        B, J = self.B, self.B['J']
        A, f = J['Ankle'], B['foot']
        s = f['s']
        ax, az = A[0], A[2]
        pu = [0.0, 0.30, 0.68, 1.0]
        pp = [(ax + 0.002, 0.036 * s, az + f['heel'] + 0.014), (ax + 0.004, 0.040 * s, az + 0.022),
              (ax + 0.010, 0.027 * s, az + f['ball']), (ax + 0.013, 0.018 * s, az + f['tip'] - 0.006)]
        # place along the foot, radius up, down, outside, inside, squareness above and below
        st = [(0.00, 0.036, 0.031, 0.030, 0.029, 2.2, 3.4, 0, 0), (0.12, 0.050, 0.035, 0.033, 0.032, 2.2, 3.6, 0, 0),
              (0.28, 0.060, 0.038, 0.035, 0.036, 2.1, 3.8, 0, 0), (0.45, 0.041, 0.034, 0.040, 0.039, 2.2, 3.8, 0, 0),
              (0.68, 0.025, 0.026, 0.050, 0.046, 2.4, 3.8, 0, 0), (0.86, 0.017, 0.019, 0.046, 0.043, 2.5, 3.6, 0, 0),
              (1.00, 0.012, 0.016, 0.034, 0.037, 2.5, 3.2, 0, 0)]
        st = [(u, a * s, b * s, c * s, e * s, n1, n2, 0, 0) for (u, a, b, c, e, n1, n2, _, _) in st]
        lo = Loft(pu, pp, st, front=(0, 1, 0), side=(1, 0, 0))
        self.foot_loft = lo
        bx, bz = ax + 0.010, az + f['ball']
        arch = self.pos['LeftArch']
        # (name, across the foot: the big toe is on the inside, how far in front of the ball's line, two lengths, thickness)
        toes = [('Big', -0.031, 0.012, (0.034, 0.027), 0.0135), ('Index', -0.009, 0.016, (0.027, 0.021), 0.0095),
                ('Middle', 0.007, 0.012, (0.025, 0.019), 0.0090), ('Ring', 0.021, 0.005, (0.022, 0.017), 0.0085),
                ('Pinky', 0.034, -0.004, (0.019, 0.015), 0.0080)]
        # five bones in the front of the foot, from its middle toward each toe's root
        for name, ox, oz, lens, r in toes:
            self.bone(f'LeftToe{name}0', 'LeftArch', arch + [ox * s * 0.6, 0.0, 0.0], f'toes.{name.lower()}.0.L', both=True)
        # a heel block on the foot bone, an arch piece on the arch bone with a black strap over the instep
        pieces = []
        P, F, _ = lo.mesh(np.linspace(0.0, 0.34, 9), 22, cap0=0.016 * s, cap1=0.004)
        pieces.append(('Trim', 'LeftFoot', P, F))
        pieces.append(('Shell', 'LeftFoot', *cplate(lo, 0.015, 0.20, 64, 296, 5, 20, h=0.004, thick=0.006)))
        P, F, _ = lo.mesh(np.linspace(0.36, 0.56, 6), 22, cap0=0.004, cap1=0.004)
        pieces.append(('Trim', 'LeftArch', P, F))
        pieces.append(('Shell', 'LeftArch', *cplate(lo, 0.37, 0.53, -84, 84, 5, 12, h=0.007, thick=0.006)))
        pieces.append(('AccentL', 'LeftArch', *panel(lo, 0.40, 0.50, 96, 112, h=0.002, g=0.0005, r=0.003, dome=0.0)))
        # a bar on each of the five foot bones, the ball's bar across them on the toe bone, every toe bone a segment
        pieces.append(('Metal', 'LeftToe', *lathe([bx - 0.046 * s, 0.014 * s, bz + 0.004 * s], (1, 0, 0), [(0.0125 * s, 0.0), (0.0125 * s, 0.094 * s)], 10)))
        for name, ox, oz, lens, r in toes:
            p = np.array([bx + ox * s, r * s + 0.004, bz + oz * s])
            pieces.append(('Metal', f'LeftToe{name}0', *rod(arch + [ox * s * 0.6, -0.010 * s, 0.006], p + [0, 0.002, -0.004], r * s * 0.95, 8, r * s * 1.05)))
            ln = list(lens) if name == 'Big' else [lens[0], lens[1] * 0.56, lens[1] * 0.50]
            prev = 'LeftToe'
            for j in range(len(ln)):
                bn = f'LeftToe{name}{j + 1}'
                self.bone(bn, prev, p, f'toes.{name.lower()}.{j + 1}.L', both=True)
                q = p + unit(np.array([0.0, -0.05 if j == 0 else 0.0, 1.0])) * ln[j] * s
                rk, r2 = r * s * (1.0, 0.9, 0.82)[j], r * s * (0.9, 0.82, 0.72)[j]
                tl = Loft([0, 1], [p, q], [(0.0, rk, rk, rk, rk, 2.0, 2.0, 0, 0), (1.0, r2, r2, r2, r2, 2.0, 2.0, 0, 0)], front=(0, 1, 0), side=(1, 0, 0))
                Pt, Ft, _ = tl.mesh(np.linspace(0.08, 1, 4), 10, cap0=rk * 0.5, cap1=r2 * (1.0 if j == len(ln) - 1 else 0.6), kc=2)
                pieces.append(('Shell' if j == len(ln) - 1 else 'Metal', bn, Pt, Ft))
                prev, p = bn, q
        floor = min(q[2][:, 1].min() for q in pieces)          # the lowest point of the foot stands on the floor
        for mat, bn, Pq, Fq in pieces:
            self.add(mat, Pq - [0, floor, 0], Fq, [(bn, 1)], both=True)
        # the sole, for the rig file: the foot from the heel to the ball (the foot bone, the arch, the five bars; not the toes)
        S = np.concatenate([q[2] for q in pieces if q[1] in ('LeftFoot', 'LeftArch') or q[1].endswith('0')]) - [0, floor, 0] - A
        self.sole = (S.min(0), S.max(0))

    # ------------------------------------------------------------------------------------------ the screen face
    def screen_xy(self, x, y, h):
        """the point of the head's front over (x, y), lifted h; and the outward normal there"""
        hl = self.head_loft
        x, y, h = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float), np.asarray(h, float))
        shp = x.shape
        x, y, h = x.ravel(), y.ravel(), h.ravel()
        lo, hi = np.full(len(x), -1.45), np.full(len(x), 1.45)
        for _ in range(34):
            mid = 0.5 * (lo + hi)
            px = hl._pos(y, mid)[:, 0]
            lo, hi = np.where(px < x, mid, lo), np.where(px < x, hi, mid)
        th = 0.5 * (lo + hi)
        N = hl.normal(y, th)
        return (hl._pos(y, th) + N * h[:, None]).reshape(shp + (3,)), N.reshape(shp + (3,))

    def face_bone(self, name, parent, x, y, role, both=False):
        p, n = self.screen_xy(np.array([x]), np.array([y]), 0.0)
        self.bone(name, parent, p[0] - n[0] * RHO, role, both=both)

    def piece(self, mat, X, Y, F, h, W, both=False):
        P, _ = self.screen_xy(X, Y, h)
        P = P.reshape(-1, 3)
        F = np.asarray(F, int)
        if vertex_normals(P, F)[:, 2].mean() < 0:
            F = F[:, ::-1]
        self.add(mat, P, F, W, both=both)

    def face(self):
        B = self.B
        s, ye, ex = B['head_s'], B['eye_y'], B['ipd']
        h0 = 0.0022                                   # the screen's own height over the head
        lay = lambda k: h0 + 0.0005 + 0.00045 * k      # a layer over the screen
        mm = lambda v: v * s * 0.001

        def disc(rx, ry, p=2.0, rings=4, seg=28):
            r = np.linspace(0, 1, rings + 1)[1:]
            t = np.arange(seg) * 2 * math.pi / seg
            R, T = np.meshgrid(r, t, indexing='ij')
            c, sn = np.cos(T), np.sin(T)
            k = (np.abs(c) ** p + np.abs(sn) ** p) ** (-1.0 / p)
            X = np.concatenate([[0.0], (R * k * c * rx).ravel()])
            Y = np.concatenate([[0.0], (R * k * sn * ry).ravel()])
            F = [(0, 1 + j, 1 + (j + 1) % seg) for j in range(seg)]
            for i in range(rings - 1):
                for j in range(seg):
                    a, b = 1 + i * seg + j, 1 + i * seg + (j + 1) % seg
                    F += [(a, a + seg, b + seg), (a, b + seg, b)]
            return X, Y, np.array(F)

        def strip(xs, ylo, yhi):
            xs, ylo, yhi = np.asarray(xs, float), np.asarray(ylo, float), np.asarray(yhi, float)
            n = len(xs)
            X = np.concatenate([xs, xs])
            Y = np.concatenate([ylo, yhi])
            F = []
            for j in range(n - 1):
                F += [(j, j + 1, n + j + 1), (j, n + j + 1, n + j)]
            return X, Y, np.array(F), n

        def three(t, names):
            """weights of a strip's points on three bones: t runs from -1 (the inner end) over 0 to 1 (the outer end)"""
            t2 = np.concatenate([t, t])
            return [(names[0], np.clip(-t2, 0, 1)), (names[1], 1 - np.abs(t2)), (names[2], np.clip(t2, 0, 1))]

        # ---- eyes (built for the left eye and mirrored)
        ew, eh = mm(15.0), mm(12.5)                    # half sizes of the white of the eye
        top, bot = mm(8.6), mm(-10.4)                  # where the lids rest: they hide the top and the bottom edge
        lw = mm(19.0)                                  # half width of a lid
        self.face_bone('LeftEye', 'Head', ex, ye, 'eye.L', both=True)
        ends = (('In', -1.0, 'in'), ('Mid', 0.0, 'mid'), ('Out', 1.0, 'out'))
        for nm, t, role in ends:
            self.face_bone(f'LeftLid{nm}', 'Head', ex + t * lw, ye + top, f'lid.{role}.L', both=True)
        for nm, t, role in ends:
            self.face_bone(f'LeftLidLow{nm}', 'Head', ex + t * lw, ye + bot, f'lid.low.{role}.L', both=True)
        X, Y, F = disc(ew, eh, p=2.7)
        self.piece('Glow', ex + X, ye + Y, F, lay(0), [('Head', 1)], both=True)
        X, Y, F = disc(mm(6.9), mm(6.9), rings=3, seg=24)
        self.piece('GlowIris', ex + X, ye + Y, F, lay(1), [('LeftEye', 1)], both=True)
        X, Y, F = disc(mm(3.5), mm(3.5), rings=2, seg=20)
        self.piece('Screen', ex + X, ye + Y, F, lay(2), [('LeftEye', 1)], both=True)
        # the glint sits on the same side of both eyes (toward the figure's left, up), so it is not mirrored
        X, Y, F = disc(mm(1.5), mm(1.5), rings=1, seg=12)
        for sx, bn in ((1.0, 'LeftEye'), (-1.0, 'RightEye')):
            self.piece('Glow', sx * ex + mm(2.3) + X, ye + mm(2.5) + Y, F, lay(3), [(bn, 1)])
        # the lids: covers in the screen's own colour, each with three bones along its edge (inner end, middle,
        # outer end), so an edge can slant and arch. The lower lid's edge bows up a little at rest
        t = np.linspace(-1, 1, 13)
        xs = t * lw
        bow = mm(1.8) * (1 - t ** 2)
        X, Y, F, n = strip(xs, np.full(13, bot - mm(22.0)), bot + bow)
        self.piece('Screen', ex + X, ye + Y, F, lay(4), three(t, ['LeftLidLowIn', 'LeftLidLowMid', 'LeftLidLowOut']), both=True)
        X, Y, F, n = strip(xs, np.full(13, top), np.full(13, top + mm(25.0)))
        self.piece('Screen', ex + X, ye + Y, F, lay(5), three(t, ['LeftLidIn', 'LeftLidMid', 'LeftLidOut']), both=True)
        # the lash line: a thin dim line along the upper lid's edge. It is what a closed eye still shows
        X, Y, F, n = strip(xs, np.full(13, top - mm(0.9)), np.full(13, top + mm(0.9)))
        self.piece('GlowDim', ex + X, ye + Y, F, lay(6), three(t, ['LeftLidIn', 'LeftLidMid', 'LeftLidOut']), both=True)

        # ---- brows: a bar over each eye on three bones
        by, bl = ye + mm(23.5), mm(15.5)
        for nm, tt, role in ends:
            self.face_bone(f'LeftBrow{nm}', 'Head', ex + tt * bl, by, f'brow.{role}.L', both=True)
        xs = t * bl
        u = (t + 1) / 2
        arch = mm(1.6) * (1 - t ** 2) - mm(0.8) * u
        half = mm(2.5) - mm(0.7) * u
        X, Y, F, n = strip(xs, arch - half, arch + half)
        self.piece('Glow', ex + X, by + Y, F, lay(7), three(t, ['LeftBrowIn', 'LeftBrowMid', 'LeftBrowOut']), both=True)

        # ---- mouth: a ribbon on eight bones. Along the upper edge: right corner, right of the upper lip, its
        # middle, its left, left corner. Along the lower edge the same with the lower lip, whose three bones hang
        # on the jaw. The corners go a part of the way with the jaw (a driver), as a mouth's corners do
        my, mw = ye - mm(64.0), mm(22.0)
        self.face_bone('LeftMouth', 'Head', mw, my, 'mouth.L', both=True)
        self.face_bone('LipUp', 'Head', 0.0, my + mm(1.6), 'lip.up')
        self.face_bone('LeftLipUp', 'Head', mw * 0.5, my + mm(1.6), 'lip.up.L', both=True)
        self.face_bone('Jaw', 'Head', 0.0, my - mm(8.0), 'jaw')
        self.face_bone('LipLow', 'Jaw', 0.0, my - mm(1.6), 'lip.low')
        self.face_bone('LeftLipLow', 'Jaw', mw * 0.5, my - mm(1.6), 'lip.low.L', both=True)
        self.drive('LeftMouth', 'Jaw', 'all', 0.40)
        q = np.linspace(-1, 1, 33)
        xs = q * mw
        half = mm(1.7) * np.sqrt(np.clip(1 - np.abs(q) ** 6, 0, 1)) + mm(0.25)
        X, Y, F, n = strip(xs, -half, half)
        hats = [np.clip(1 - np.abs(q - c) / 0.5, 0, 1) for c in (-1.0, -0.5, 0.0, 0.5, 1.0)]
        zero = np.zeros(n)
        low = lambda w: np.concatenate([w, zero])
        upp = lambda w: np.concatenate([zero, w])
        both_edges = lambda w: np.concatenate([w, w])
        W = [('RightMouth', both_edges(hats[0])), ('LeftMouth', both_edges(hats[4])),
             ('RightLipLow', low(hats[1])), ('LipLow', low(hats[2])), ('LeftLipLow', low(hats[3])),
             ('RightLipUp', upp(hats[1])), ('LipUp', upp(hats[2])), ('LeftLipUp', upp(hats[3]))]
        self.piece('Glow', X, my + Y, F, lay(0), W)

    def drive(self, bone, source, part, share):
        self.drivers.append({'bone': bone, 'from': source, 'part': part, 'share': share})
        if 'Left' in bone or 'Left' in source:
            self.drivers.append({'bone': swap_side(bone), 'from': swap_side(source), 'part': part, 'share': share})

    # ------------------------------------------------------------------------------------------ files
    def arrays(self):
        """the parts as one list per material: points, normals, four joints and weights a point, triangles"""
        idx = {b[0]: i for i, b in enumerate(self.bones)}
        out = {}
        for part in self.parts:
            P, F = part['P'], part['F']
            N = vertex_normals(P, F)
            names = [b for b, _ in part['W']]
            M = np.stack([w for _, w in part['W']], 1)
            M = np.maximum(M, 0)
            k = min(4, M.shape[1])
            order = np.argsort(-M, axis=1)[:, :k]
            Wt = np.take_along_axis(M, order, 1)
            Wt = Wt / np.maximum(Wt.sum(1, keepdims=True), 1e-9)
            Jn = np.array([idx[b] for b in names])[order]
            Jn = np.where(Wt > 1e-5, Jn, 0)
            Wt = np.where(Wt > 1e-5, Wt, 0)
            Wt = Wt / Wt.sum(1, keepdims=True)
            if k < 4:
                Jn = np.pad(Jn, ((0, 0), (0, 4 - k)))
                Wt = np.pad(Wt, ((0, 0), (0, 4 - k)))
            g = out.setdefault(part['mat'], dict(P=[], N=[], J=[], W=[], F=[], n=0))
            g['P'].append(P)
            g['N'].append(N)
            g['J'].append(Jn)
            g['W'].append(Wt)
            g['F'].append(F + g['n'])
            g['n'] += len(P)
        return out

    def write_glb(self, path):
        groups = self.arrays()
        idx = {b[0]: i for i, b in enumerate(self.bones)}
        nodes = [{'name': 'Character', 'children': [1, 2]}, {'name': 'Body', 'mesh': 0, 'skin': 0}]
        for name, parent, p, _ in self.bones:
            loc = p - (self.pos[parent] if parent else 0)
            nodes.append({'name': name, 'translation': [round(float(v), 6) for v in loc]})
        for i, (name, parent, _, _) in enumerate(self.bones):
            if parent:
                nodes[2 + idx[parent]].setdefault('children', []).append(2 + i)
        blob = bytearray()
        views, accs = [], []

        def push(arr, ctype, atype, target=None, minmax=False):
            while len(blob) % 4:
                blob.append(0)
            raw = arr.tobytes()
            v = {'buffer': 0, 'byteOffset': len(blob), 'byteLength': len(raw)}
            if target:
                v['target'] = target
            views.append(v)
            blob.extend(raw)
            a = {'bufferView': len(views) - 1, 'componentType': ctype, 'count': int(arr.shape[0]), 'type': atype}
            if minmax:
                a['min'] = [float(x) for x in arr.min(0)]
                a['max'] = [float(x) for x in arr.max(0)]
            accs.append(a)
            return len(accs) - 1

        prims, mats = [], []
        for mi, (mname, col, metal, rough, kind) in enumerate(MATS):
            mat = {'name': mname, 'pbrMetallicRoughness': {'baseColorFactor': [col[0], col[1], col[2], 1.0], 'metallicFactor': metal, 'roughnessFactor': rough}}
            if kind == 'unlit':
                mat['extensions'] = {'KHR_materials_unlit': {}}
            mats.append(mat)
            g = groups.get(mname)
            if not g:
                continue
            P = np.concatenate(g['P']).astype('<f4')
            N = np.concatenate(g['N']).astype('<f4')
            Jn = np.concatenate(g['J']).astype('<u2')
            Wt = np.concatenate(g['W']).astype('<f4')
            F = np.concatenate(g['F']).astype('<u4').reshape(-1)
            prims.append({'attributes': {'POSITION': push(P, 5126, 'VEC3', 34962, True), 'NORMAL': push(N, 5126, 'VEC3', 34962),
                                         'JOINTS_0': push(Jn, 5123, 'VEC4', 34962), 'WEIGHTS_0': push(Wt, 5126, 'VEC4', 34962)},
                          'indices': push(F, 5125, 'SCALAR', 34963), 'material': mi})
        ibm = np.zeros((len(self.bones), 16), '<f4')
        for i, (_, _, p, _) in enumerate(self.bones):
            ibm[i] = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -p[0], -p[1], -p[2], 1]
        skin = {'name': 'Humanoid', 'joints': [2 + i for i in range(len(self.bones))], 'skeleton': 2, 'inverseBindMatrices': push(ibm, 5126, 'MAT4')}
        while len(blob) % 4:
            blob.append(0)
        doc = {'asset': {'version': '2.0', 'generator': 'make_kata.py'}, 'scene': 0, 'scenes': [{'name': 'Kata', 'nodes': [0]}],
               'nodes': nodes, 'meshes': [{'name': 'Kata', 'primitives': prims}], 'skins': [skin], 'materials': mats,
               'extensionsUsed': ['KHR_materials_unlit'], 'buffers': [{'byteLength': len(blob)}], 'bufferViews': views, 'accessors': accs}
        js = json.dumps(doc, separators=(',', ':')).encode()
        while len(js) % 4:
            js += b' '
        with open(path, 'wb') as f:
            f.write(struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob)))
            f.write(struct.pack('<II', len(js), 0x4E4F534A) + js)
            f.write(struct.pack('<II', len(blob), 0x004E4942) + bytes(blob))
        return groups

    def write_rig(self, path, name, source, groups):
        # the trunk's mass is what it was, shared over nine joints; the neck's over three; the foot's over foot and arch
        mass = {'pelvis': 0.125, 'chest': 0.080, 'neck': 0.004, 'head': 0.065, 'clavicle': 0.008, 'upperarm': 0.027,
                'forearm': 0.016, 'hand': 0.006, 'thigh': 0.118, 'shin': 0.045, 'foot': 0.008, 'arch': 0.004, 'toe': 0.002}
        for k in range(1, 9):
            mass[f'Spine{k}'] = 0.030 if k <= 5 else 0.035
        # degrees about each rest axis (x the bend, y the twist, z sideways), for the left side; the right mirrors y and z
        lim = {'pelvis': ([-35, 35], [-50, 50], [-25, 25]), 'neck': ([-25, 30], [-35, 35], [-20, 20]), 'head': ([-50, 60], [-80, 80], [-40, 40]),
               'clavicle': ([-20, 20], [-30, 30], [-15, 40]), 'upperarm': ([-180, 80], [-100, 100], [-60, 180]),
               'forearm': ([-155, 8], [-100, 100], [-20, 20]), 'hand': ([-80, 80], [-35, 35], [-50, 50]),
               'thigh': ([-125, 40], [-50, 50], [-35, 65]), 'shin': ([-3, 155], [-25, 25], [-12, 12]), 'foot': ([-45, 55], [-35, 35], [-30, 30]),
               'arch': ([-5, 30], [-4, 4], [-6, 6]), 'toe': ([-70, 70], [-10, 10], [-10, 10]), 'chest': ([-8, 10], [-14, 14], [-6, 6])}
        for k in range(1, 9):
            lim[f'Spine{k}'] = ([-6, 12], [-3, 3], [-6, 6]) if k <= 5 else ([-5, 6], [-9, 9], [-5, 5])
        bones = []
        for bn, parent, _, role in self.bones:
            kind = role.split('.')[0] if role else ''
            key = bn if bn in lim else kind
            d = {'name': bn, 'parent': parent, 'role': role, 'mass': mass.get(bn, mass.get(kind, 0.0))}
            if key in lim:
                x, y, z = lim[key]
                if role.endswith('.R'):
                    y, z = [-y[1], -y[0]], [-z[1], -z[0]]
                d['limits'] = {'x': x, 'y': y, 'z': z}
            bones.append(d)
        chains = {'spine': [f'Spine{k}' for k in range(1, 9)] + ['Chest'], 'neck': ['Neck1', 'Neck2', 'Neck3', 'Head']}
        for S in ('Left', 'Right'):
            k = S[0]
            chains[f'arm.{k}'] = [f'{S}Clavicle', f'{S}UpperArm', f'{S}Forearm', f'{S}Hand']
            chains[f'leg.{k}'] = [f'{S}Thigh', f'{S}Shin', f'{S}Foot', f'{S}Toe']
        # how a turn of the chest, or of the head, is shared out along its chain, bottom to top: the loins bend most,
        # the ribs twist most; the neck takes a little under half of what the head is asked to do
        shares = {'spine': {'x': [0.14, 0.14, 0.13, 0.12, 0.11, 0.08, 0.08, 0.08, 0.12], 'y': [0.03, 0.04, 0.05, 0.05, 0.05, 0.16, 0.17, 0.17, 0.28],
                            'z': [0.12, 0.12, 0.12, 0.12, 0.12, 0.10, 0.10, 0.10, 0.10]},
                  'neck': {'x': [0.16, 0.18, 0.22, 0.44], 'y': [0.10, 0.14, 0.20, 0.56], 'z': [0.20, 0.24, 0.26, 0.30]}}
        contacts, sockets = {}, {}
        r3 = lambda v: round(float(v), 3)
        lo, hi = self.sole
        for S in ('Left', 'Right'):
            k = S[0]
            # the sole is the foot from the heel to the ball: the toes are their own bones, and the kit rolls the
            # foot about the front edge of this box
            x0, x1 = (lo[0], hi[0]) if S == 'Left' else (-hi[0], -lo[0])
            contacts[f'foot.{k}'] = {'bone': f'{S}Foot', 'sole': [[r3(x0), r3(lo[1]), r3(lo[2])], [r3(x1), r3(lo[1]), r3(hi[2])]]}
            g = self.grip * ([1, 1, 1] if S == 'Left' else [-1, 1, 1])
            sockets[f'grip.{k}'] = {'bone': f'{S}Hand', 'offset': [r3(g[0]), r3(g[1]), r3(g[2])], 'rot': [0.0, 0.0, 0.0]}
        rig = {'name': name, 'source': source, 'units': 'm', 'up': '+Y', 'forward': '+Z', 'bones': bones, 'chains': chains,
               'shares': shares, 'drivers': self.drivers, 'contacts': contacts, 'sockets': sockets, 'springs': {}, 'rest': 'bind'}
        with open(path, 'w', encoding='utf-8', newline='\n') as f:
            f.write('{\n')
            keys = list(rig.keys())
            for i, kk in enumerate(keys):
                end = ',\n' if i < len(keys) - 1 else '\n'
                if kk in ('bones', 'drivers'):
                    f.write(f'  "{kk}": [\n' + ',\n'.join('    ' + json.dumps(b) for b in rig[kk]) + '\n  ]' + end)
                else:
                    f.write(f'  {json.dumps(kk)}: {json.dumps(rig[kk])}' + end)
            f.write('}\n')


FACE_ROLES = ('eye', 'lid', 'brow', 'mouth', 'lip', 'jaw')


def main():
    root = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    out = None
    if '--out' in sys.argv:
        out = sys.argv[sys.argv.index('--out') + 1]
        os.makedirs(out, exist_ok=True)
    for sex in ('m', 'f'):
        fig = Figure(sex).build()
        name = f'kata_{sex}'
        face = [b for b in fig.bones if b[3].split('.')[0] in FACE_ROLES]
        assert len(fig.bones) == 193 and len(fig.bones) - len(face) == 164, (len(fig.bones), len(face))
        assert len({b[0] for b in fig.bones}) == 193
        first = {}
        for bn, parent, _, _ in fig.bones:                      # a bone's direction comes from its first child
            first.setdefault(parent, bn)
        want = {'Hips': 'Spine1', 'Chest': 'Neck1', 'LeftUpperArm': 'LeftForearm', 'LeftForearm': 'LeftHand', 'LeftHand': 'LeftMiddle0',
                'LeftThigh': 'LeftShin', 'LeftShin': 'LeftFoot', 'LeftFoot': 'LeftArch', 'LeftArch': 'LeftToe', 'Spine8': 'Chest'}
        want.update({f'Spine{k}': f'Spine{k + 1}' for k in range(1, 8)})
        assert all(first[p] == c for p, c in want.items()), [(p, first[p]) for p, c in want.items() if first[p] != c]
        glb = os.path.join(out, name + '.glb') if out else os.path.join(root, 'assets', 'characters', name + '.glb')
        rig = os.path.join(out, name + '.rig.json') if out else os.path.join(root, 'assets', 'rigs', name + '.rig.json')
        groups = fig.write_glb(glb)
        fig.write_rig(rig, name, f'assets/characters/{name}.glb', groups)
        nv = sum(g['n'] for g in groups.values())
        nt = sum(len(np.concatenate(g['F'])) for g in groups.values())
        allP = np.concatenate([np.concatenate(g['P']) for g in groups.values()])
        print(f'{name}: {len(fig.bones)} bones ({len(fig.bones) - len(face)} of the body, {len(face)} of the face), {len(fig.parts)} parts, '
              f'{nv} points, {nt} triangles, height {allP[:, 1].max():.3f} m, floor {allP[:, 1].min():.4f}, width {np.ptp(allP[:, 0]):.3f}, '
              f'depth {np.ptp(allP[:, 2]):.3f}, {os.path.getsize(glb) // 1024} KB -> {glb}')


if __name__ == '__main__':
    main()
