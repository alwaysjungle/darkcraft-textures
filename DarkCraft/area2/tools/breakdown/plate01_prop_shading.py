#!/usr/bin/env python3
"""Plate 01, road step 5: smooth shading for the dressing's coded props (plate01_blender.py made them from primitives: candle
stubs, flames, amber fungus caps, brass pegs and wires, clay posts).

They were flat-shaded: every face its own normal, so each face drew as a facet and every rim was a hard edge (1,822 of the
dressing's interior edges broke the shading by more than 40 degrees). One normal per position cannot shade a 90-degree rim
(the cap and the side would both bend toward the rim's diagonal), and keeping the rims hard spends the piece's 2% budget on
hard edges. So the rims are rounded, as a modelled prop's are. Candles, pegs and wires: a small bevel (PROP_BEVEL: width in
metres and segments, per kind) where a cap meets the side, and the caps' n-gons poked (a centre vertex, so the shading across
a cap runs from its centre and not along a fan of slivers). Clay posts: every edge of the box bevelled. Fungus caps: remade
with rings and a rounded lip (fungus_cap: their 40-gons were wavy, and no bevel or poke shades a wavy 40-gon without a star or
a fold). Flames: only smoothed. Then everything is triangulated and given one normal per position: the mean of the normals of
the triangles round it, each weighted by its area times its corner angle there (a quad's two triangles weigh as one face, and
the large faces outweigh the narrow bevel strips, so a cap stays flat, a side stays round and the bevel carries the turn
between them). No edge is hard. The object's scale is applied to its mesh first (the fungus caps are scaled 0.06 in height,
the flames 2.6, the posts 0.34 x 1.75), so the bevel widths and the normals are in metres; the node keeps its rotation and
place. Rounding takes a little off a prop's surface, and remaking a fungus cap more, so whatever rests on something keeps its
contact (RESTS_ON), after every prop is shaded. Its gap is measured exactly before and after, triangle to triangle
(plate01_mesh_gap.mesh_gap, against the rock's triangles or the props it rests on near it): a fungus cap or a candle stub that
the change moved off the rock is moved back toward it, and a flame toward its candle, each by what the change added to its gap,
along the line between the two nearest points (keep_contact); a brass wire, held at both ends by brass pegs, has each end's half
moved toward that end's pegs by what the change added to that end's gap (keep_ends). So nothing ends further from what it rests
on than it was. Rock-resting props are kept first, so a flame follows its candle.

    used by plate01_tripo_kit.py after the dressing is placed: prop_kind(name); Rock(structural objects); for each prop that rests
    on something, gap(obj, rock or None, the props it rests on) or end_gaps(obj, the pegs); shade_prop(obj) -> record for every
    prop; then keep_contact(obj, gap_before, rock or None, props) or keep_ends(obj, end_gaps_before, pegs) -> record
"""
import math, os, re, sys
import numpy as np
import bpy, bmesh
from mathutils import Matrix, Vector
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import plate01_mesh_gap as MG

PROP_BEVEL = {'candle stub': (0.004, 3), 'brass peg': (0.002, 2), 'brass wire': (0.0015, 2), 'clay post': (0.015, 3)}
SMOOTH_ONLY = ('flame',)
FUNGUS = 'amber fungus cap'; CAP_RINGS, LIP_SEGMENTS, WAVE_REACH = 4, 4, 0.15   # the fungus caps' rings per face, the lip's segments, the wave's cap
RIM_DEG = 50.0   # a rim: an edge whose two faces meet at more than this, on a cap (a face of more than 4 sides) or on a box
RESTS_ON = {FUNGUS: 'rock', 'candle stub': 'rock', 'flame': ('candle stub',), 'brass wire': ('brass peg',)}   # what keeps its contact, and on what (a wire: at both ends, keep_ends)
REACH = 0.15   # what a prop rests on is looked for within this of its bounding box (a wire end: of its tip)

def prop_kind(name):
    """'C1 candle stub.003' -> 'candle stub'; None for anything that is not a coded prop."""
    k = re.sub(r'\.\d+$', '', name.split(' ', 1)[1]) if ' ' in name else name
    return k if k in PROP_BEVEL or k in SMOOTH_ONLY or k == FUNGUS else None

def fungus_cap(bm):
    """A fungus cap remade with rings, in place (bm: the cap as plate01_blender.py made it, its scale applied). The source is a
    40-sided slab: two wavy 40-gons (top and bottom, 6 cm apart, rising and falling up to 2 cm round the rim) joined by a band.
    A 40-gon has no vertex inside it, so whatever its triangles, the shading across it is drawn from its rim alone (a fan of
    slivers as flat facets, or a star once smoothed). Kept: the plan outline of the 40 rim points at mid-height, the thickness,
    and the wave round the rim (its shape; its height is capped at WAVE_REACH of the cap's shortest reach from its centre to the
    lip, so that the small caps, as little as 3 cm from centre to lip, do not fold: 0.5 cm there, the full 2 cm on the largest).
    Made: each face as CAP_RINGS rings (at the square roots of k/CAP_RINGS of the way out) toward a centre vertex, the wave
    fading in toward the centre as the cube of that fraction (with a 5-lobed wave, smooth through the centre), and the rim as a
    rounded lip (LIP_SEGMENTS segments): a cubic curve from the top face's edge round to the bottom's, leaving and meeting each
    face along its own slope (no crease where the lip starts), its outermost line within half the thickness of the source rim.
    UVs run round the rim and across the rings (the cap's material is procedural)."""
    bm.verts.ensure_lookup_table(); ng = [f for f in bm.faces if len(f.verts) > 4]; assert len(ng) == 2, 'fungus_cap: expected the two 40-gons'
    top, bot = sorted(ng, key=lambda f: -sum(v.co.z for v in f.verts))
    up = {v.index for v in top.verts}; pair = {}
    for e in bm.edges:
        a_, b_ = e.verts
        if (a_.index in up) != (b_.index in up): t_, b2 = (a_, b_) if a_.index in up else (b_, a_); pair[t_.index] = b2
    ring = [v for v in top.verts]; n = len(ring)
    T = np.array([tuple(v.co) for v in ring]); Bm = np.array([tuple(pair[v.index].co) for v in ring])
    R = (T[:, :2] + Bm[:, :2]) / 2; zm = (T[:, 2] + Bm[:, 2]) / 2; h = (T[:, 2] - Bm[:, 2]) / 2
    C = R.mean(0); zc = float(zm.mean()); d = R - C; L = np.linalg.norm(d, axis=1); rho = 1 - h / L   # the faces end h in from the rim
    reach = rho * L; W0 = zm - zc; cap = WAVE_REACH * float(reach.min()); W = W0 * min(1.0, cap / max(float(np.abs(W0).max()), 1e-9))
    rings = []   # (xy, z) per ring, from the top centre round the lip to the bottom centre
    S = [math.sqrt(k / CAP_RINGS) for k in range(1, CAP_RINGS + 1)]
    for s in S: rings.append((C + d * (rho * s)[:, None], zc + W * s ** 3 + h))
    t3 = np.c_[d * rho[:, None], 3 * W]; t3 /= np.linalg.norm(t3, axis=1, keepdims=True)   # each face's direction outward at its edge (d/ds at s = 1)
    P0 = np.c_[C + d * rho[:, None], zc + W + h]; P3 = np.c_[C + d * rho[:, None], zc + W - h]; P1 = P0 + t3 * (4 / 3 * h)[:, None]; P2 = P3 + t3 * (4 / 3 * h)[:, None]
    for j in range(1, LIP_SEGMENTS):
        tau = j / LIP_SEGMENTS; Bz = (1 - tau) ** 3 * P0 + 3 * (1 - tau) ** 2 * tau * P1 + 3 * (1 - tau) * tau ** 2 * P2 + tau ** 3 * P3; rings.append((Bz[:, :2], Bz[:, 2]))
    for s in S[::-1]: rings.append((C + d * (rho * s)[:, None], zc + W * s ** 3 - h))
    mats = top.material_index; bmesh.ops.delete(bm, geom=bm.verts[:], context='VERTS')
    uvl = bm.loops.layers.uv.get('UVMap') or bm.loops.layers.uv.new('UVMap')
    vt_c = bm.verts.new((C[0], C[1], zc + float(h.mean()))); vb_c = bm.verts.new((C[0], C[1], zc - float(h.mean())))
    V = [[bm.verts.new((float(xy[i, 0]), float(xy[i, 1]), float(z[i]))) for i in range(n)] for xy, z in rings]; nr = len(rings)
    def face(vs, uvs):
        f = bm.faces.new(vs); f.material_index = mats; f.smooth = True
        for lp, t in zip(f.loops, uvs): lp[uvl].uv = t
    o_ = 1 if float(np.sum(R[:, 0] * np.roll(R[:, 1], -1) - np.roll(R[:, 0], -1) * R[:, 1])) > 0 else -1   # the rim runs counter-clockwise seen from above
    for i in range(n):   # UV: round the rim (u) by ring (v), the top centre at v 0 and the bottom centre at v 1
        i2 = (i + 1) % n; ua, ub = i / n, (i + 1) / n; a_, b_ = (i, i2) if o_ > 0 else (i2, i); ua, ub = (ua, ub) if o_ > 0 else (ub, ua)
        vv = lambda r_: (r_ + 1) / (nr + 1); um = (i + 0.5) / n
        face([vt_c, V[0][a_], V[0][b_]], [(um, 0.0), (ua, vv(0)), (ub, vv(0))])
        face([vb_c, V[-1][b_], V[-1][a_]], [(um, 1.0), (ub, vv(nr - 1)), (ua, vv(nr - 1))])
        for r_ in range(nr - 1): face([V[r_][a_], V[r_ + 1][a_], V[r_ + 1][b_], V[r_][b_]], [(ua, vv(r_)), (ua, vv(r_ + 1)), (ub, vv(r_ + 1)), (ub, vv(r_))])
    bm.normal_update()
    return {'rim_points': n, 'thickness_m': round(float(2 * h.mean()), 4), 'shortest_reach_m': round(float(reach.min()), 4), 'wave_source_m': round(float(np.abs(W0).max()), 4),
            'wave_m': round(float(np.abs(W).max()), 4), 'rings_per_face': CAP_RINGS, 'lip_segments': LIP_SEGMENTS}

def position_normals(P, T):
    """One normal per position: P (k x 3), T (m x 3) triangles. The mean of the triangles' unit normals round each position,
    weighted by the triangle's area times its corner angle there."""
    A, B, C = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]; cr = np.cross(B - A, C - A); ar = np.linalg.norm(cr, axis=1) / 2
    fn = cr / np.maximum(2 * ar, 1e-30)[:, None]
    ang = lambda u, v: np.arctan2(np.linalg.norm(np.cross(u, v), axis=1), (u * v).sum(1))
    acc = np.zeros((len(P), 3))
    for j, a in enumerate((ang(B - A, C - A), ang(C - B, A - B), ang(A - C, B - C))):
        for c in range(3): acc[:, c] += np.bincount(T[:, j], weights=fn[:, c] * ar * a, minlength=len(P))
    return acc / np.maximum(np.linalg.norm(acc, axis=1, keepdims=True), 1e-30)

def shade_prop(o):
    """Bevel the rims (PROP_BEVEL), poke the caps, triangulate, and set one normal per position as the mesh's custom normals
    (free normals per corner). Returns a record of the change."""
    kind = prop_kind(o.name); me = o.data
    if me.users > 1: o.data = me = me.copy()
    sc_ = tuple(o.scale); me.transform(Matrix.Diagonal((*sc_, 1.0))); o.scale = (1.0, 1.0, 1.0)   # the bevel width and the normals in metres
    bpy.context.view_layer.update()   # matrix_world drops the scale now, before anything reads it
    bm = bmesh.new(); bm.from_mesh(me); f0 = len(bm.faces); t0 = sum(len(f.verts) - 2 for f in bm.faces); rec = {'kind': kind, 'scale_applied': [round(s, 4) for s in sc_]}
    if kind in PROP_BEVEL:
        w, seg = PROP_BEVEL[kind]
        rims = [e for e in bm.edges if len(e.link_faces) == 2 and math.degrees(e.calc_face_angle(0.0)) > RIM_DEG
                and (kind == 'clay post' or any(len(f.verts) > 4 for f in e.link_faces))]
        bmesh.ops.bevel(bm, geom=rims, offset=w, offset_type='OFFSET', profile_type='SUPERELLIPSE', segments=seg, profile=0.5, affect='EDGES',
                        clamp_overlap=True, loop_slide=True, miter_outer='SHARP', miter_inner='SHARP', vmesh_method='ADJ')
        caps = [f for f in bm.faces if len(f.verts) > 4]
        if caps: bmesh.ops.poke(bm, faces=caps, center_mode='MEAN_WEIGHTED')
        rec.update(bevel_width_m=w, bevel_segments=seg, rims_bevelled=len(rims), caps_poked=len(caps))
    elif kind == FUNGUS: rec.update(remade=fungus_cap(bm))
    bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method='BEAUTY', ngon_method='BEAUTY')
    bm.to_mesh(me); bm.free(); me.update()
    for a in ('sharp_face', 'sharp_edge', 'custom_normal'):
        if a in me.attributes: me.attributes.remove(me.attributes[a])
    nv = len(me.vertices); P = np.zeros(nv * 3, np.float32); me.vertices.foreach_get('co', P); P = P.reshape(-1, 3)
    me.calc_loop_triangles(); m = len(me.loop_triangles); T = np.zeros(m * 3, np.int32); me.loop_triangles.foreach_get('vertices', T); T = T.reshape(-1, 3).astype(np.int64)
    L = np.zeros(m * 3, np.int32); me.loop_triangles.foreach_get('loops', L); L = L.reshape(-1, 3)
    assert len(me.loops) == 3 * m, 'shade_prop: the mesh should be all triangles'
    _, gid = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_inverse=True); gid = gid.ravel(); k = int(gid.max()) + 1
    Xg = np.zeros((k, 3)); Xg[gid] = P.astype(np.float64); n = position_normals(Xg, gid[T])
    cn = np.zeros((3 * m, 3), np.float32); cn[L.ravel()] = n[gid[T]].reshape(-1, 3)
    a_ = me.attributes.new('custom_normal', 'FLOAT_VECTOR', 'CORNER'); a_.data.foreach_set('vector', cn.ravel()); me.update()
    # how far the shading normal leans from each triangle's own plane, and the normal's turn along each triangle side (the facet measure)
    A, B_, C = Xg[gid[T[:, 0]]], Xg[gid[T[:, 1]]], Xg[gid[T[:, 2]]]; fn = np.cross(B_ - A, C - A); fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-30)
    Nc = n[gid[T]]; lean = np.degrees(np.arccos(np.clip((Nc * fn[:, None, :]).sum(2), -1, 1))).ravel()
    turn = np.degrees(np.arccos(np.clip(np.concatenate([(Nc[:, i] * Nc[:, j]).sum(1) for i, j in ((0, 1), (1, 2), (2, 0))]), -1, 1)))
    rec.update(faces_before=f0, triangles_before=t0, triangles=m, positions=k, hard_edges=0,
               normal_lean_from_its_triangle_deg_p50_p99_max=[round(float(np.percentile(lean, q)), 2) for q in (50, 99)] + [round(float(lean.max()), 2)],
               normal_turn_along_a_triangle_side_deg_p50_p99=[round(float(np.percentile(turn, q)), 2) for q in (50, 99)])
    return rec

def world_tris(o):
    """The object's surface in world space: its vertices and triangles (numpy)."""
    bpy.context.view_layer.update(); me = o.data; me.calc_loop_triangles(); P = np.zeros(len(me.vertices) * 3, np.float32); me.vertices.foreach_get('co', P)
    M = np.array(o.matrix_world); P = P.reshape(-1, 3).astype(np.float64) @ M[:3, :3].T + M[:3, 3]
    T = np.zeros(len(me.loop_triangles) * 3, np.int32); me.loop_triangles.foreach_get('vertices', T)
    return P, T.reshape(-1, 3).astype(np.int64)

class Rock:
    """The structural pieces' triangles in world space, from which the part near a prop is cut."""
    def __init__(self, objs):
        V, F, off = [], [], 0
        for o in objs: P, T = world_tris(o); V.append(P); F.append(T + off); off += len(P)
        self.V, self.F = np.vstack(V), np.vstack(F); X = self.V[self.F]; self.lo, self.hi = X.min(1), X.max(1)
    def near(self, b, reach):
        m = np.all(self.hi >= b[0] - reach, 1) & np.all(self.lo <= b[1] + reach, 1); F = self.F[m]; u = np.unique(F); re_ = np.full(len(self.V), -1); re_[u] = np.arange(len(u))
        return self.V[u], re_[F]

def _joined(objs, b, reach):
    V, F, off = [], [], 0
    for x in objs:
        P, T = world_tris(x)
        if MG.box_gap(MG.box(P), b) <= reach: V.append(P); F.append(T + off); off += len(P)
    return (np.vstack(V), np.vstack(F)) if V else (np.zeros((0, 3)), np.zeros((0, 3), np.int64))

def gap(o, rock=None, others=(), at=None):
    """The exact smallest distance between the prop and what it rests on (the rock, or the objects others), and the vector from the
    prop's nearest point to theirs. What it rests on is looked for within REACH of the prop's bounding box, or of the point at (a
    wire's tip); without at, the search widens (0.5 m, 2 m) while the gap found is longer than the reach, so the answer is exact."""
    P, T = world_tris(o); b = MG.box(P) if at is None else (np.asarray(at, np.float64), np.asarray(at, np.float64)); best = (math.inf, Vector((0.0, 0.0, 0.0)))
    for reach in ((REACH,) if at is not None else (REACH, 0.5, 2.0)):
        V, F = rock.near(b, reach) if rock is not None else _joined(others, b, reach)
        if not len(F): continue
        d, p, q = MG.mesh_gap(P, T, V, F); best = (d, Vector(q - p))
        if d <= reach: break
    return best

def keep_contact(o, before, rock=None, others=()):
    """Move a prop toward what it rests on (the rock, or the objects others) by what the rounding or the remake added to its gap:
    along the line between the two nearest points, until its gap is no more than before (up to 4 moves). Returns the gaps and the move."""
    g_before = before[0]; g = g_after = gap(o, rock, others); moved = Vector((0.0, 0.0, 0.0)); moves = 0
    while g[0] > g_before + 1e-4 and moves < 4 and g[1].length > 0:
        step = g[1].normalized() * (g[0] - g_before); mw = o.matrix_world.copy(); mw.translation += step; o.matrix_world = mw
        moved += step; moves += 1; bpy.context.view_layer.update(); g = gap(o, rock, others)
    return {'gap_mm_before': round(g_before * 1000, 2), 'gap_mm_after_the_change': round(g_after[0] * 1000, 2), 'gap_mm_after_the_move': round(g[0] * 1000, 2),
            'moved_mm': round(moved.length * 1000, 2), 'moved_m_xyz': [round(v, 4) for v in moved], 'moves': moves}

def ends(o):
    """A straight prop's axis in world space (the principal direction of its vertices), their centre, and its two tips (+1, -1 along the axis)."""
    P = world_tris(o)[0]; c = P.mean(0); a = np.linalg.svd(P - c, full_matrices=False)[2][0]; t = (P - c) @ a
    return c, a, {e: c + a * e * (e * t).max() for e in (1, -1)}

def end_gaps(o, others):
    """For each end of a straight prop (+1, -1 along its axis): the exact gap between the prop and the objects others within REACH of
    that end's tip, and the vector from the prop's nearest point to theirs."""
    _, _, tips = ends(o); return {e: gap(o, None, others, at=tip) for e, tip in tips.items()}

def keep_ends(o, before, others):
    """For each end of a straight prop, held at both ends: move the half of its vertices on that end's side toward that end's
    supports by what the rounding added to that end's gap, along the line between the two nearest points (up to 4 moves; a move
    that does not close the gap is taken back). Returns, per end, the gaps and the move."""
    rec = {}
    for e in (1, -1):
        g0 = before[e][0]; g = ga = end_gaps(o, others)[e]; moved = 0.0; n = 0
        while g[0] > g0 + 1e-4 and n < 4 and g[1].length > 0:
            c, a, _ = ends(o); Mw = np.array(o.matrix_world); step_l = Vector(np.linalg.solve(Mw[:3, :3], np.array(g[1].normalized() * (g[0] - g0))))
            half = [v for v in o.data.vertices if e * ((Mw[:3, :3] @ np.array(v.co) + Mw[:3, 3] - c) @ a) > 0]
            for v in half: v.co += step_l
            o.data.update(); g_new = end_gaps(o, others)[e]
            if g_new[0] >= g[0] - 1e-5:   # no progress: take the move back
                for v in half: v.co -= step_l
                o.data.update(); break
            n += 1; moved += g[0] - g0; g = g_new
        rec['end_plus' if e > 0 else 'end_minus'] = {'gap_mm_before': round(g0 * 1000, 2), 'gap_mm_after_the_change': round(ga[0] * 1000, 2),
                                                    'gap_mm_after_the_move': round(g[0] * 1000, 2), 'moved_mm': round(moved * 1000, 2), 'moves': n}
    return rec
