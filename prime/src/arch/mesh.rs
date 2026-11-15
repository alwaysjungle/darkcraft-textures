//! Mesh toolkit for architecture pieces: chamfered boxes, lathes (with flutes), profile sweeps
//! along polylines (mitred joints, plumb or free frames), tubes, tori, prisms, catenaries.
//! Output uses the building vertex layout (colour = ao, tone, glow, 1; uv0.x = texture
//! layer), so pieces render with the voxel building material: the same real textures,
//! parallax and lighting as the walls they dress.

use crate::mesher::MeshData;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

pub struct Mb {
    pub md: MeshData,
    pub layer: u32,
    /// albedo tone 0..1 (0.5 = as painted)
    pub tone: f32,
    pub ao: f32,
    /// emissive strength (flames, embers, candle tips)
    pub glow: f32,
    /// point lights the piece wants (world position)
    pub lights: Vec<Vec3>,
    /// soft coloured lights (stained glass): position, colour, lumens
    pub tinted: Vec<(Vec3, [f32; 3], f32)>,
    /// fog volumes the piece owns: centre, size, yaw (fog gates)
    pub fog: Vec<(Vec3, Vec3, f32)>,
    /// segment detail (1 = full; far LOD meshes build lower, `lod.rs`): scales the ring and
    /// segment counts of lathes, tubes, pipes, tori and chain links (`seg`)
    pub detail: f32,
    /// largest extra chord error (m) the reduced segment counts introduced (0 at full detail)
    pub lod_err: f32,
}

impl Default for Mb {
    fn default() -> Self {
        Self { md: MeshData::default(), layer: 9, tone: 0.5, ao: 1.0, glow: 0.0, lights: Vec::new(), tinted: Vec::new(), fog: Vec::new(), detail: 1.0, lod_err: 0.0 }
    }
}

impl Mb {
    pub fn v(&mut self, p: Vec3, n: Vec3) -> u32 {
        let i = self.md.pos.len() as u32;
        self.md.pos.push(p.into());
        self.md.nrm.push(n.normalize_or(Vec3::Y).into());
        self.md.col.push([self.ao, self.tone, self.glow, 1.0]);
        self.md.uv0.push([self.layer as f32, 0.0]);
        self.md.uv1.push([0.0, 0.0]);
        i
    }

    /// Triangle; the winding is set from the vertex normals (front = the side they face), so
    /// generators never have to think about it.
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from(self.md.pos[i as usize]);
        let n = |i: u32| Vec3::from(self.md.nrm[i as usize]);
        let f = (p(b) - p(a)).cross(p(c) - p(a));
        if f.length_squared() < 1e-16 {
            return;
        }
        if f.dot(n(a) + n(b) + n(c)) < 0.0 {
            self.md.idx.extend([a, c, b]);
        } else {
            self.md.idx.extend([a, b, c]);
        }
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// Flat convex polygon facing `n`.
    pub fn poly(&mut self, pts: &[Vec3], n: Vec3) {
        if pts.len() < 3 {
            return;
        }
        let base = self.v(pts[0], n);
        let mut prev = self.v(pts[1], n);
        for p in &pts[2..] {
            let c = self.v(*p, n);
            self.tri(base, prev, c);
            prev = c;
        }
    }

    /// Flat polygon that is star-shaped about `ctr` (fan from the centre).
    pub fn fan(&mut self, ctr: Vec3, ring: &[Vec3], n: Vec3, closed: bool) {
        let c = self.v(ctr, n);
        let k = ring.len();
        let last = if closed { k } else { k - 1 };
        for i in 0..last {
            let a = self.v(ring[i], n);
            let b = self.v(ring[(i + 1) % k], n);
            self.tri(c, a, b);
        }
    }

    /// Box (centre, half size, rotation) with chamfered edges `ch` (0 = sharp).
    pub fn bx(&mut self, c: Vec3, h: Vec3, r: Quat, ch: f32) {
        let ch = ch.min(h.min_element() * 0.45).max(0.0);
        let w = |q: Vec3| c + r * q;
        let i = h - Vec3::splat(ch);
        for ax in 0..3 {
            let (a1, a2) = ((ax + 1) % 3, (ax + 2) % 3);
            for s in [-1.0f32, 1.0] {
                let mut pts = [Vec3::ZERO; 4];
                for (k, (u, v)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().enumerate() {
                    let mut q = Vec3::ZERO;
                    q[ax] = s * h[ax];
                    q[a1] = u * i[a1];
                    q[a2] = v * i[a2];
                    pts[k] = w(q);
                }
                let mut nn = Vec3::ZERO;
                nn[ax] = s;
                self.poly(&pts, r * nn);
            }
        }
        if ch <= 1e-5 {
            return;
        }
        for ax in 0..3 {
            let (a1, a2) = ((ax + 1) % 3, (ax + 2) % 3);
            for s1 in [-1.0f32, 1.0] {
                for s2 in [-1.0f32, 1.0] {
                    let mut pts = [Vec3::ZERO; 4];
                    for (k, (t, on1)) in [(-1.0f32, true), (1.0, true), (1.0, false), (-1.0, false)].iter().enumerate() {
                        let mut q = Vec3::ZERO;
                        q[ax] = t * i[ax];
                        if *on1 {
                            q[a1] = s1 * h[a1];
                            q[a2] = s2 * i[a2];
                        } else {
                            q[a1] = s1 * i[a1];
                            q[a2] = s2 * h[a2];
                        }
                        pts[k] = w(q);
                    }
                    let mut nn = Vec3::ZERO;
                    nn[a1] = s1;
                    nn[a2] = s2;
                    self.poly(&pts, r * nn.normalize());
                }
            }
        }
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    let a = w(Vec3::new(sx * h.x, sy * i.y, sz * i.z));
                    let b = w(Vec3::new(sx * i.x, sy * h.y, sz * i.z));
                    let cc = w(Vec3::new(sx * i.x, sy * i.y, sz * h.z));
                    self.poly(&[a, b, cc], r * Vec3::new(sx, sy, sz).normalize());
                }
            }
        }
    }

    /// Box spanning from `a` to `b` along its length (a horizontal-ish beam, plank or stone),
    /// `w` wide (across, horizontal) and `h` tall, top kept up.
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, ch: f32) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        let r = frame_rot(d / len);
        self.bx((a + b) * 0.5, Vec3::new(w * 0.5, h * 0.5, len * 0.5), r, ch);
    }

    /// Solid of revolution about local +Y through `at` (rotated by `r`, scaled per axis by
    /// `sc`): `prof` = (radius, y) bottom to top. `flutes` = (count, depth fraction) cuts
    /// concave flutes into every ring.
    pub fn lathe_s(&mut self, at: Vec3, r: Quat, sc: Vec3, prof: &[[f32; 2]], seg: usize, flutes: (u32, f32)) {
        let rad = prof.iter().fold(0.0f32, |a, q| a.max(q[0])) * sc.x.abs().max(sc.z.abs());
        let s = self.seg(seg, if rad < 0.15 { 4 } else { 8 }, true, rad, TAU);
        self.lathe_n(at, r, sc, prof, s, flutes, s < seg);
    }

    /// A ring or segment count at this builder's `detail` (far LOD meshes): `n` scaled, never
    /// below `min` nor above `n` (`n` itself at full detail). `quad` rounds to a multiple of 4,
    /// so a ring keeps its 0/90/180/270 degree points and the bounds stay put. The extra chord
    /// error of a ring of radius `rad` spanning `span` radians goes into `lod_err`.
    pub fn seg(&mut self, n: usize, min: usize, quad: bool, rad: f32, span: f32) -> usize {
        if self.detail >= 1.0 || n <= min {
            return n;
        }
        let k = n as f32 * self.detail.max(0.0);
        let k = if quad { (k / 4.0).round() as usize * 4 } else { k.round() as usize };
        let k = k.clamp(min, n);
        let half = |m: usize| (span.abs() / (2.0 * m as f32)).min(std::f32::consts::FRAC_PI_2).cos();
        self.lod_err = self.lod_err.max(rad.abs() * (half(n) - half(k)));
        k
    }

    /// `lathe_s` with `seg` already at detail; when `reduced` leaves too few segments for the
    /// flutes, the ring goes smooth at the flutes' mean radius.
    #[allow(clippy::too_many_arguments)]
    fn lathe_n(&mut self, at: Vec3, r: Quat, sc: Vec3, prof: &[[f32; 2]], seg: usize, flutes: (u32, f32), reduced: bool) {
        let n = prof.len();
        if n < 2 {
            return;
        }
        let smooth = reduced && (seg as u32) < 2 * flutes.0;
        let en: Vec<Vec2> = (0..n - 1)
            .map(|i| {
                let d = Vec2::new(prof[i + 1][0] - prof[i][0], prof[i + 1][1] - prof[i][1]);
                Vec2::new(d.y, -d.x).normalize_or(Vec2::X)
            })
            .collect();
        let fl = |k: usize| -> (f32, f32) {
            if flutes.0 == 0 {
                return (1.0, 0.0);
            }
            if smooth {
                // mean of 1 - depth * c^2 round a flute
                return (1.0 - 0.375 * flutes.1, 0.0);
            }
            let m = flutes.0 as f32;
            let a = k as f32 / seg as f32 * TAU * m;
            let c = 0.5 + 0.5 * a.cos();
            let f = 1.0 - flutes.1 * c * c;
            let df = flutes.1 * m * c * a.sin(); // d f / d theta
            (f, df / f)
        };
        let inv = Vec3::new(1.0 / sc.x, 1.0 / sc.y, 1.0 / sc.z);
        for i in 0..n - 1 {
            if prof[i][0] < 1e-5 && prof[i + 1][0] < 1e-5 {
                continue;
            }
            let n0 = if i > 0 && en[i - 1].dot(en[i]) > 0.82 { (en[i - 1] + en[i]).normalize() } else { en[i] };
            let n1 = if i + 2 < n && en[i + 1].dot(en[i]) > 0.82 { (en[i + 1] + en[i]).normalize() } else { en[i] };
            let mut prev: Option<(u32, u32)> = None;
            for k in 0..=seg {
                let a = (k % seg) as f32 / seg as f32 * TAU;
                let (c, s) = (a.cos(), a.sin());
                let (f, t) = fl(k % seg);
                // horizontal normal: radial, tilted by the flute slope
                let hn = (Vec2::new(c, s) - Vec2::new(-s, c) * t).normalize();
                let p0 = Vec3::new(c * prof[i][0] * f, prof[i][1], s * prof[i][0] * f) * sc;
                let p1 = Vec3::new(c * prof[i + 1][0] * f, prof[i + 1][1], s * prof[i + 1][0] * f) * sc;
                let nn0 = Vec3::new(hn.x * n0.x, n0.y, hn.y * n0.x) * inv;
                let nn1 = Vec3::new(hn.x * n1.x, n1.y, hn.y * n1.x) * inv;
                let q0 = self.v(at + r * p0, r * nn0);
                let q1 = self.v(at + r * p1, r * nn1);
                if let Some((a0, a1)) = prev {
                    self.quad(a0, q0, q1, a1);
                }
                prev = Some((q0, q1));
            }
        }
        for (k, sgn) in [(0usize, -1.0f32), (n - 1, 1.0)] {
            if prof[k][0] > 1e-4 {
                let ring: Vec<Vec3> = (0..seg)
                    .map(|j| {
                        let a = j as f32 / seg as f32 * TAU;
                        let (f, _) = fl(j);
                        at + r * (Vec3::new(a.cos() * prof[k][0] * f, prof[k][1], a.sin() * prof[k][0] * f) * sc)
                    })
                    .collect();
                self.fan(at + r * (Vec3::new(0.0, prof[k][1], 0.0) * sc), &ring, r * Vec3::Y * sgn, true);
            }
        }
    }

    pub fn lathe(&mut self, at: Vec3, r: Quat, prof: &[[f32; 2]], seg: usize) {
        self.lathe_s(at, r, Vec3::ONE, prof, seg, (0, 0.0));
    }

    /// Round bar between two points (capped).
    pub fn tube(&mut self, a: Vec3, b: Vec3, rad: f32, seg: usize) {
        let d = b - a;
        let len = d.length();
        if len < 1e-5 {
            return;
        }
        let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
        let s = self.seg(seg, if rad > 0.1 { 6 } else { 3 }, false, rad, TAU);
        self.lathe_n(a, rot, Vec3::ONE, &[[rad, 0.0], [rad, len]], s, (0, 0.0), s < seg);
    }

    /// Polyline of round bar (bent iron, ropes, chain rods), with smoothed joints.
    pub fn pipe(&mut self, pts: &[Vec3], rad: f32, seg: usize) {
        if pts.len() < 2 {
            return;
        }
        let seg = self.seg(seg, if rad > 0.1 { 6 } else { 3 }, false, rad, TAU);
        let frames: Vec<(Vec3, Vec3)> = (0..pts.len())
            .map(|i| {
                let t = if i == 0 {
                    pts[1] - pts[0]
                } else if i == pts.len() - 1 {
                    pts[i] - pts[i - 1]
                } else {
                    (pts[i + 1] - pts[i]).normalize_or(Vec3::X) + (pts[i] - pts[i - 1]).normalize_or(Vec3::X)
                };
                let t = t.normalize_or(Vec3::X);
                let side = if t.y.abs() > 0.95 { Vec3::X } else { Vec3::Y.cross(t).normalize() };
                (side, t.cross(side).normalize())
            })
            .collect();
        let prof: Vec<[f32; 2]> = (0..seg).map(|k| {
            let a = k as f32 / seg as f32 * TAU;
            [a.cos() * rad, a.sin() * rad]
        }).collect();
        self.sweep_f(pts, &frames, &prof, false, true, true, true);
    }

    /// Torus arc: ring of radius `big` in the local XZ plane (axis local Y), tube `small`,
    /// from angle a0 to a1 (radians).
    pub fn torus(&mut self, c: Vec3, r: Quat, big: f32, small: f32, a0: f32, a1: f32, seg: usize, sides: usize) {
        let full = (a1 - a0).abs() >= TAU - 1e-3;
        // at reduced detail full rings keep their quarter points, arcs an even count (midpoint)
        let seg = if full {
            self.seg(seg, if big + small < 0.15 { 4 } else { 8 }, true, big + small, TAU)
        } else {
            let k = self.seg(seg, 4, false, big + small, a1 - a0);
            k + (k % 2 == 1 && k < seg) as usize
        };
        let sides = self.seg(sides, 4, true, small, TAU);
        let pts: Vec<Vec3> = (0..=seg)
            .map(|k| {
                let a = a0 + (a1 - a0) * k as f32 / seg as f32;
                c + r * Vec3::new(a.cos() * big, 0.0, a.sin() * big)
            })
            .collect();
        let frames: Vec<(Vec3, Vec3)> = (0..=seg)
            .map(|k| {
                let a = a0 + (a1 - a0) * k as f32 / seg as f32;
                (r * Vec3::new(a.cos(), 0.0, a.sin()), r * Vec3::Y)
            })
            .collect();
        let prof: Vec<[f32; 2]> = (0..sides).map(|k| {
            let a = k as f32 / sides as f32 * TAU;
            [a.cos() * small, a.sin() * small]
        }).collect();
        self.sweep_f(&pts, &frames, &prof, false, true, !full, false);
    }

    /// Sweep a profile along a polyline with per-point frames: profile point (o, u) sits at
    /// `pts[i] + o * frames[i].0 + u * frames[i].1`. Profiles run counter-clockwise in (o, u).
    pub fn sweep_f(&mut self, pts: &[Vec3], frames: &[(Vec3, Vec3)], prof: &[[f32; 2]], closed_path: bool, loop_prof: bool, caps: bool, smooth: bool) {
        self.sweep_g(pts, frames, frames, prof, closed_path, loop_prof, caps, smooth);
    }

    /// `sweep_f` with separate frames for normals (mitred joints keep the segment's normal).
    #[allow(clippy::too_many_arguments)]
    fn sweep_g(&mut self, pts: &[Vec3], frames: &[(Vec3, Vec3)], nframes: &[(Vec3, Vec3)], prof: &[[f32; 2]], closed_path: bool, loop_prof: bool, caps: bool, smooth: bool) {
        let np = pts.len();
        let m = prof.len();
        if np < 2 || m < 2 {
            return;
        }
        let nseg = if closed_path { np } else { np - 1 };
        let pe = if loop_prof { m } else { m - 1 };
        let en: Vec<Vec2> = (0..pe)
            .map(|e| {
                let (k0, k1) = (e, (e + 1) % m);
                let d = Vec2::new(prof[k1][0] - prof[k0][0], prof[k1][1] - prof[k0][1]);
                Vec2::new(d.y, -d.x).normalize_or(Vec2::Y)
            })
            .collect();
        let lim = if smooth { 0.3 } else { 0.82 };
        let pos = |i: usize, k: usize| pts[i] + frames[i].0 * prof[k][0] + frames[i].1 * prof[k][1];
        for s in 0..nseg {
            let (i0, i1) = (s, (s + 1) % np);
            for e in 0..pe {
                let (k0, k1) = (e, (e + 1) % m);
                let prev = if e > 0 { Some(en[e - 1]) } else if loop_prof { Some(en[pe - 1]) } else { None };
                let next = if e + 1 < pe { Some(en[e + 1]) } else if loop_prof { Some(en[0]) } else { None };
                let na = match prev {
                    Some(p) if p.dot(en[e]) > lim => (p + en[e]).normalize(),
                    _ => en[e],
                };
                let nb = match next {
                    Some(p) if p.dot(en[e]) > lim => (p + en[e]).normalize(),
                    _ => en[e],
                };
                let n3 = |i: usize, n: Vec2| nframes[i].0 * n.x + nframes[i].1 * n.y;
                let a = self.v(pos(i0, k0), n3(i0, na));
                let b = self.v(pos(i1, k0), n3(i1, na));
                let c = self.v(pos(i1, k1), n3(i1, nb));
                let d = self.v(pos(i0, k1), n3(i0, nb));
                self.quad(a, b, c, d);
            }
        }
        if caps && !closed_path {
            let ctr2 = prof.iter().fold(Vec2::ZERO, |a, p| a + Vec2::new(p[0], p[1])) / m as f32;
            for (i, dir) in [(0usize, pts[0] - pts[1]), (np - 1, pts[np - 1] - pts[np - 2])] {
                let ring: Vec<Vec3> = (0..m).map(|k| pos(i, k)).collect();
                let ctr = pts[i] + frames[i].0 * ctr2.x + frames[i].1 * ctr2.y;
                self.fan(ctr, &ring, dir.normalize_or(Vec3::X), true);
            }
        }
    }

    /// Sweep a plumb profile (o out along the segment's horizontal normal, u = world up)
    /// along a polyline with mitred joints. `outs[s]` = horizontal out normal of segment s.
    pub fn sweep(&mut self, pts: &[Vec3], outs: &[Vec3], prof: &[[f32; 2]], closed_path: bool, loop_prof: bool, caps: bool) {
        let np = pts.len();
        if np < 2 {
            return;
        }
        let nseg = if closed_path { np } else { np - 1 };
        let mit = |i: usize| -> Vec3 {
            let (a, b) = if closed_path {
                (outs[(i + nseg - 1) % nseg], outs[i % nseg])
            } else if i == 0 {
                (outs[0], outs[0])
            } else if i == np - 1 {
                (outs[nseg - 1], outs[nseg - 1])
            } else {
                (outs[i - 1], outs[i])
            };
            let d = 1.0 + a.dot(b);
            if d < 0.1 { a } else { (a + b) / d }
        };
        // each segment gets its own copy of the joint points so the normals stay crisp
        for s in 0..nseg {
            let (i0, i1) = (s, (s + 1) % np);
            let sp = [pts[i0], pts[i1]];
            let pf = [(mit(i0), Vec3::Y), (mit(i1), Vec3::Y)];
            let nf = [(outs[s], Vec3::Y), (outs[s], Vec3::Y)];
            self.sweep_g(&sp, &pf, &nf, prof, false, loop_prof, false, false);
        }
        if caps && !closed_path {
            let ctr2 = prof.iter().fold(Vec2::ZERO, |a, p| a + Vec2::new(p[0], p[1])) / prof.len() as f32;
            for (i, dir) in [(0usize, pts[0] - pts[1]), (np - 1, pts[np - 1] - pts[np - 2])] {
                let m = mit(i);
                let ring: Vec<Vec3> = prof.iter().map(|p| pts[i] + m * p[0] + Vec3::Y * p[1]).collect();
                let ctr = pts[i] + m * ctr2.x + Vec3::Y * ctr2.y;
                self.fan(ctr, &ring, dir.normalize_or(Vec3::X), true);
            }
        }
    }

    /// 2D polygon (star-shaped about its centroid) in the plane spanned by `ux`, `uy` through
    /// `o`, extruded along `uz` from z0 to z1.
    pub fn prism(&mut self, poly: &[Vec2], o: Vec3, ux: Vec3, uy: Vec3, uz: Vec3, z0: f32, z1: f32) {
        let n = poly.len();
        if n < 3 {
            return;
        }
        let w = |p: Vec2, z: f32| o + ux * p.x + uy * p.y + uz * z;
        let ctr = poly.iter().copied().sum::<Vec2>() / n as f32;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let d = b - a;
            let mut n2 = Vec2::new(d.y, -d.x).normalize_or(Vec2::X);
            if n2.dot((a + b) * 0.5 - ctr) < 0.0 {
                n2 = -n2;
            }
            self.poly(&[w(a, z0), w(b, z0), w(b, z1), w(a, z1)], ux * n2.x + uy * n2.y);
        }
        let r0: Vec<Vec3> = poly.iter().map(|p| w(*p, z0)).collect();
        let r1: Vec<Vec3> = poly.iter().map(|p| w(*p, z1)).collect();
        let s = (z1 - z0).signum();
        self.fan(w(ctr, z0), &r0, -uz * s, true);
        self.fan(w(ctr, z1), &r1, uz * s, true);
    }

    /// Convex hexahedron from 8 corners: bottom 0..4 then top 4..8, each counter-clockwise
    /// seen from above (tapered shafts, wedges, splayed blocks).
    pub fn hexa(&mut self, c: [Vec3; 8]) {
        let ctr = c.iter().copied().sum::<Vec3>() / 8.0;
        let faces = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
        for f in faces {
            let p = f.map(|i| c[i]);
            let mut n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.length_squared() < 1e-12 {
                n = (p[2] - p[0]).cross(p[3] - p[0]);
            }
            let fc = (p[0] + p[1] + p[2] + p[3]) * 0.25;
            if n.dot(fc - ctr) < 0.0 {
                n = -n;
            }
            self.poly(&p, n);
        }
    }

    /// Square pyramid / frustum on a base centred at `c`: half sizes at the bottom and top.
    pub fn frustum(&mut self, c: Vec3, r: Quat, hb: Vec2, ht: Vec2, h: f32) {
        let q = |x: f32, y: f32, z: f32| c + r * Vec3::new(x, y, z);
        let ht = ht.max(Vec2::splat(1e-4));
        self.hexa([
            q(-hb.x, 0.0, -hb.y),
            q(hb.x, 0.0, -hb.y),
            q(hb.x, 0.0, hb.y),
            q(-hb.x, 0.0, hb.y),
            q(-ht.x, h, -ht.y),
            q(ht.x, h, -ht.y),
            q(ht.x, h, ht.y),
            q(-ht.x, h, ht.y),
        ]);
    }

    /// Hanging chain of alternating links between two points, sagging `sag` metres.
    pub fn chain(&mut self, a: Vec3, b: Vec3, sag: f32, link: f32, wire: f32) {
        let pts = catenary(a, b, sag, 24);
        let mut acc = 0.0;
        let mut k = 0;
        for w in pts.windows(2) {
            let d = w[1] - w[0];
            let len = d.length();
            let dir = d / len.max(1e-6);
            let mut t = acc;
            while t < len {
                let p = w[0] + dir * t;
                let base = Quat::from_rotation_arc(Vec3::X, dir);
                let roll = if k % 2 == 0 { Quat::IDENTITY } else { Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) };
                // links are flattened rings: torus squashed along the chain
                self.link(p, base * roll, link, wire);
                k += 1;
                t += link * 1.55;
            }
            acc = t - len;
        }
    }

    fn link(&mut self, c: Vec3, r: Quat, l: f32, wire: f32) {
        let seg = self.seg(8, 4, true, l, TAU);
        let pts: Vec<Vec3> = (0..=seg)
            .map(|k| {
                let a = k as f32 / seg as f32 * TAU;
                c + r * Vec3::new(a.cos() * l, a.sin() * l * 0.55, 0.0)
            })
            .collect();
        self.pipe(&pts, wire, 4);
    }
}

/// Rotation taking local +Z to `d` (unit) with local +Y kept as close to world up as possible.
pub fn frame_rot(d: Vec3) -> Quat {
    let up = if d.y.abs() > 0.97 { Vec3::X } else { Vec3::Y };
    let x = up.cross(d).normalize();
    let y = d.cross(x).normalize();
    Quat::from_mat3(&bevy::math::Mat3::from_cols(x, y, d))
}

/// Points on a hanging curve from `a` to `b` dipping `sag` metres at the middle (parabola).
pub fn catenary(a: Vec3, b: Vec3, sag: f32, n: usize) -> Vec<Vec3> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            a.lerp(b, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
        })
        .collect()
}

/// Pointed-arch height profile over [0, 1]: 0 at the springing, 1 at the apex (equilateral).
pub fn pointed(t: f32) -> f32 {
    let u = t.min(1.0 - t).clamp(0.0, 0.5);
    (1.0 - (1.0 - u) * (1.0 - u)).max(0.0).sqrt() / 0.866_025
}

/// Round-arch profile over [0, 1]: 0 at the springing, 1 at the crown.
pub fn round(t: f32) -> f32 {
    let u = (t.clamp(0.0, 1.0) - 0.5) * 2.0;
    (1.0 - u * u).max(0.0).sqrt()
}

/// Hash noise 0..1.
pub fn rnd(seed: u32, i: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Signed hash noise -1..1.
pub fn srnd(seed: u32, i: u32) -> f32 {
    rnd(seed, i) * 2.0 - 1.0
}
