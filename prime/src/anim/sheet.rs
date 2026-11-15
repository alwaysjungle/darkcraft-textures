//! The anim studio (docs/ANIMATION_KIT.md "sheet"; the data map maps/anim_studio/studio.json): a deterministic
//! software render of the skinned rig on a neutral floor grid under a soft 3-point light. It gives a contact sheet
//! (front, side and 3/4 at the key frame with onion skin and hand/foot trails, a frame strip with the plants
//! marked, hand and foot close-ups, the check numbers and hints) and a GIF (ffmpeg, as tools/gif.sh). CPU only and
//! windowless: it never touches K1 or the goldens.
use super::beats::Baked;
use super::check::Report;
use super::rig::{Rig, World};
use bevy::math::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use serde_json::{json, Value};
use std::path::Path;

pub struct Studio {
    pub bg: [Vec3; 2],
    pub floor: Vec3,
    pub line: Vec3,
    pub grid: f32,
    pub lights: Vec<(Vec3, Vec3)>,
    pub ambient: f32,
    pub rim: f32,
    pub key: Vec3,
}

fn v3(v: &Value) -> Option<Vec3> {
    let a = v.as_array()?;
    Some(Vec3::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32))
}

pub fn studio() -> Studio {
    let key = Vec3::new(0.55, 0.85, 0.75).normalize();
    let mut s = Studio {
        bg: [Vec3::new(0.56, 0.58, 0.62), Vec3::new(0.36, 0.37, 0.39)],
        floor: Vec3::new(0.5, 0.5, 0.5),
        line: Vec3::new(0.4, 0.4, 0.41),
        grid: 0.5,
        lights: vec![(key, Vec3::new(1.0, 0.95, 0.88) * 0.78), (Vec3::new(-0.8, 0.35, 0.5).normalize(), Vec3::new(0.7, 0.8, 1.0) * 0.32), (Vec3::new(-0.25, 0.6, -0.9).normalize(), Vec3::ONE * 0.38)],
        ambient: 0.22,
        rim: 0.18,
        key,
    };
    let Ok(t) = std::fs::read_to_string(super::repo("maps/anim_studio/studio.json")) else { return s };
    let Ok(v) = serde_json::from_str::<Value>(&t) else { return s };
    if let Some(b) = v.get("bg").and_then(|x| x.as_array()) {
        if let (Some(a), Some(c)) = (b.first().and_then(v3), b.get(1).and_then(v3)) {
            s.bg = [a, c];
        }
    }
    if let Some(f) = v.get("floor").and_then(v3) {
        s.floor = f;
    }
    if let Some(f) = v.get("line").and_then(v3) {
        s.line = f;
    }
    if let Some(g) = v.get("grid").and_then(|x| x.as_f64()) {
        s.grid = (g as f32).max(0.05);
    }
    if let Some(l) = v.get("lights").and_then(|x| x.as_array()) {
        let ls: Vec<(Vec3, Vec3)> = l.iter().filter_map(|x| Some((x.get("dir").and_then(v3)?.normalize(), x.get("color").and_then(v3)? * x.get("intensity").and_then(|i| i.as_f64()).unwrap_or(1.0) as f32))).collect();
        if !ls.is_empty() {
            s.key = ls[0].0;
            s.lights = ls;
        }
    }
    if let Some(a) = v.get("ambient").and_then(|x| x.as_f64()) {
        s.ambient = a as f32;
    }
    if let Some(a) = v.get("rim").and_then(|x| x.as_f64()) {
        s.rim = a as f32;
    }
    s
}

pub struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Vec3>,
    pub z: Vec<f32>,
}

impl Img {
    pub fn new(w: usize, h: usize) -> Img {
        Img { w, h, px: vec![Vec3::ZERO; w * h], z: vec![0.0; w * h] }
    }
    pub fn put(&mut self, x: i32, y: i32, c: Vec3) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            self.px[i] = c;
        }
    }
    pub fn fill(&mut self, x0: i32, y0: i32, w: i32, h: i32, c: Vec3) {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                self.put(x, y, c);
            }
        }
    }
    fn down2(&self) -> Img {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut o = Img::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = 2 * y * self.w + 2 * x;
                o.px[y * w + x] = (self.px[i] + self.px[i + 1] + self.px[i + self.w] + self.px[i + self.w + 1]) * 0.25;
            }
        }
        o
    }
    pub fn blit(&mut self, s: &Img, x0: usize, y0: usize) {
        for y in 0..s.h {
            for x in 0..s.w {
                if x0 + x < self.w && y0 + y < self.h {
                    self.px[(y0 + y) * self.w + x0 + x] = s.px[y * s.w + x];
                }
            }
        }
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let im = image::RgbImage::from_fn(self.w as u32, self.h as u32, |x, y| {
            let c = self.px[y as usize * self.w + x as usize];
            image::Rgb([q(c.x), q(c.y), q(c.z)])
        });
        im.save(path).map_err(|e| format!("{}: {e}", path.display()))
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, c: Vec3) {
        let mut cx = x;
        for ch in s.chars() {
            for (row, bits) in super::font::glyph(ch).iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x10u8 >> col) != 0 {
                        self.fill(cx + col * scale, y + row as i32 * scale, scale, scale, c);
                    }
                }
            }
            cx += 6 * scale;
        }
    }
    /// Text with a dark drop shadow, readable on any background
    pub fn label(&mut self, x: i32, y: i32, s: &str, scale: i32, c: Vec3) {
        self.text(x + 1, y + 1, s, scale, Vec3::splat(0.06));
        self.text(x, y, s, scale, c);
    }
}

struct Cam {
    vp: Mat4,
    eye: Vec3,
    w: f32,
    h: f32,
}

fn cam(eye: Vec3, at: Vec3, fov: f32, w: usize, h: usize) -> Cam {
    let f = (at - eye).normalize();
    let s = f.cross(Vec3::Y).normalize();
    let u = s.cross(f);
    let v = Mat4::from_cols(Vec4::new(s.x, u.x, -f.x, 0.0), Vec4::new(s.y, u.y, -f.y, 0.0), Vec4::new(s.z, u.z, -f.z, 0.0), Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0));
    let t = 1.0 / (fov.to_radians() * 0.5).tan();
    let (n, fa) = (0.05f32, 200.0f32);
    let p = Mat4::from_cols(Vec4::new(t * h as f32 / w as f32, 0.0, 0.0, 0.0), Vec4::new(0.0, t, 0.0, 0.0), Vec4::new(0.0, 0.0, fa / (n - fa), -1.0), Vec4::new(0.0, 0.0, n * fa / (n - fa), 0.0));
    Cam { vp: p * v, eye, w: w as f32, h: h as f32 }
}

impl Cam {
    /// Screen x, y and 1/w (bigger is nearer); None behind the camera
    fn screen(&self, p: Vec3) -> Option<Vec3> {
        let c = self.vp * p.extend(1.0);
        if c.w < 0.05 {
            return None;
        }
        Some(Vec3::new((c.x / c.w * 0.5 + 0.5) * self.w, (0.5 - c.y / c.w * 0.5) * self.h, 1.0 / c.w))
    }
}

fn edge(a: Vec3, b: Vec3, x: f32, y: f32) -> f32 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

/// Fill a screen triangle: f(pixel index, 1/w, perspective-correct barycentrics)
fn raster(w: usize, h: usize, s: [Vec3; 3], mut f: impl FnMut(usize, f32, [f32; 3])) {
    let area = edge(s[0], s[1], s[2].x, s[2].y);
    if area.abs() < 1e-9 {
        return;
    }
    let (mnx, mxx) = (s[0].x.min(s[1].x).min(s[2].x), s[0].x.max(s[1].x).max(s[2].x));
    let (mny, mxy) = (s[0].y.min(s[1].y).min(s[2].y), s[0].y.max(s[1].y).max(s[2].y));
    if mxx < 0.0 || mxy < 0.0 || mnx >= w as f32 || mny >= h as f32 {
        return;
    }
    let (x0, x1) = (mnx.max(0.0) as usize, mxx.min(w as f32 - 1.0) as usize);
    let (y0, y1) = (mny.max(0.0) as usize, mxy.min(h as f32 - 1.0) as usize);
    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let l0 = edge(s[1], s[2], px, py) / area;
            let l1 = edge(s[2], s[0], px, py) / area;
            let l2 = 1.0 - l0 - l1;
            if l0 < 0.0 || l1 < 0.0 || l2 < 0.0 {
                continue;
            }
            let iw = l0 * s[0].z + l1 * s[1].z + l2 * s[2].z;
            f(y * w + x, iw, [l0 * s[0].z / iw, l1 * s[1].z / iw, l2 * s[2].z / iw]);
        }
    }
}

fn shade(st: &Studio, p: Vec3, n: Vec3, eye: Vec3, al: Vec3) -> Vec3 {
    let v = (eye - p).normalize_or_zero();
    let n = if n.dot(v) < 0.0 { -n } else { n };
    let mut c = al * st.ambient * (0.75 + 0.25 * n.y);
    for (d, col) in &st.lights {
        c += al * *col * n.dot(*d).max(0.0);
    }
    c + Vec3::splat(st.rim * (1.0 - n.dot(v).max(0.0)).powi(3))
}

/// Linear-blend skinning of the rig's mesh for a posed world (proportions stretch each segment along its axis)
fn skin(rig: &Rig, w: &World) -> (Vec<Vec3>, Vec<Vec3>) {
    let delta: Vec<Mat4> = rig
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let s1 = b.seg - 1.0;
            let a = b.axis;
            let k = Mat3::IDENTITY + Mat3::from_cols(a * (a.x * s1), a * (a.y * s1), a * (a.z * s1));
            Mat4::from_rotation_translation(w.rot[i], w.pos[i]) * b.bind_inv * Mat4::from_translation(b.bind_pos) * Mat4::from_mat3(k) * Mat4::from_scale(Vec3::splat(b.size)) * Mat4::from_translation(-b.bind_pos)
        })
        .collect();
    let jm: Vec<Mat4> = rig.joint_bone.iter().map(|jb| jb.map(|b| delta[b]).unwrap_or(Mat4::IDENTITY)).collect();
    let m = &rig.glb.mesh;
    let mut pos = Vec::with_capacity(m.pos.len());
    let mut nrm = Vec::with_capacity(m.pos.len());
    for v in 0..m.pos.len() {
        let (mut p, mut nn) = (Vec3::ZERO, Vec3::ZERO);
        for c in 0..4 {
            let wt = m.weights[v][c];
            if wt <= 0.0 {
                continue;
            }
            let mm = jm.get(m.joints[v][c]).copied().unwrap_or(Mat4::IDENTITY);
            p += mm.transform_point3(m.pos[v]) * wt;
            nn += mm.transform_vector3(m.nrm[v]) * wt;
        }
        pos.push(p);
        nrm.push(nn.normalize_or_zero());
    }
    (pos, nrm)
}

/// Left side cool, right side warm, the trunk clay: the side of every limb reads at a glance
fn tints(rig: &Rig) -> Vec<Vec3> {
    let m = &rig.glb.mesh;
    (0..m.pos.len())
        .map(|v| {
            if let Some(Some(c)) = m.paint.get(v) {
                return *c;
            }
            let (wj, _) = m.weights[v].iter().enumerate().fold((0, -1.0f32), |a, (c, &w)| if w > a.1 { (c, w) } else { a });
            let role = rig.joint_bone.get(m.joints[v][wj]).copied().flatten().and_then(|b| rig.bones[b].role.as_deref());
            match role {
                Some(r) if r.ends_with(".L") => Vec3::new(0.58, 0.67, 0.8),
                Some(r) if r.ends_with(".R") => Vec3::new(0.82, 0.62, 0.55),
                _ => Vec3::new(0.76, 0.74, 0.7),
            }
        })
        .collect()
}

fn blur(m: &mut [f32], w: usize, h: usize, r: usize) {
    let mut t = vec![0f32; m.len()];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r).min(w - 1));
            t[y * w + x] = (a..=b).map(|k| m[y * w + k]).sum::<f32>() / (b - a + 1) as f32;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (y.saturating_sub(r), (y + r).min(h - 1));
            m[y * w + x] = (a..=b).map(|k| t[k * w + x]).sum::<f32>() / (b - a + 1) as f32;
        }
    }
}

fn floor_color(st: &Studio, p: Vec3, c: Vec3) -> Vec3 {
    let line = |v: f32, g: f32| {
        let f = v / g;
        (f - f.round()).abs() * g
    };
    let mut col = st.floor;
    if line(p.x, st.grid).min(line(p.z, st.grid)) < 0.006 {
        col = col.lerp(st.line, 0.5);
    }
    if line(p.x, 1.0).min(line(p.z, 1.0)) < 0.01 {
        col = st.line;
    }
    if p.x.abs() < 0.012 || p.z.abs() < 0.012 {
        col = col.lerp(Vec3::new(0.32, 0.4, 0.55), 0.6);
    }
    let d = Vec2::new(p.x - c.x, p.z - c.z).length();
    let f = ((d - 3.0) / 3.0).clamp(0.0, 1.0);
    col.lerp(st.bg[1], f * f * (3.0 - 2.0 * f))
}

fn line(img: &mut Img, a: Vec3, b: Vec3, c: Vec3, r: i32) {
    let d = Vec2::new(b.x - a.x, b.y - a.y);
    let n = d.length().ceil().max(1.0) as i32;
    for s in 0..=n {
        let t = s as f32 / n as f32;
        img.fill((a.x + d.x * t) as i32 - r / 2, (a.y + d.y * t) as i32 - r / 2, r, r, c);
    }
}

struct Scene<'a> {
    rig: &'a Rig,
    st: Studio,
    tint: Vec<Vec3>,
    set: Vec<(Vec3, Vec3)>,
    center: Vec3,
}

#[allow(clippy::too_many_arguments)]
fn draw(sc: &Scene, cam: &Cam, w: usize, h: usize, main: &World, ghosts: &[(&World, Vec3)], trails: &[(Vec<Vec3>, Vec3)], dots: &[(Vec3, Vec3)]) -> Img {
    let st = &sc.st;
    let mut img = Img::new(w, h);
    for y in 0..h {
        let c = st.bg[0].lerp(st.bg[1], y as f32 / h as f32);
        for x in 0..w {
            img.px[y * w + x] = c;
        }
    }
    let (mp, mn) = skin(sc.rig, main);
    let tris = &sc.rig.glb.mesh.idx;
    // the key light's soft shadow on the floor
    let mut mask = vec![0f32; w * h];
    let kd = st.key;
    for t in tris.chunks_exact(3) {
        let pr = |i: u32| {
            let p = mp[i as usize];
            let q = p - kd * (p.y.max(0.0) / kd.y.max(0.2));
            cam.screen(Vec3::new(q.x, 0.0, q.z))
        };
        if let (Some(a), Some(b), Some(c)) = (pr(t[0]), pr(t[1]), pr(t[2])) {
            raster(w, h, [a, b, c], |i, _, _| mask[i] = 1.0);
        }
    }
    blur(&mut mask, w, h, 3 * (w / 360).max(1));
    let c0 = sc.center;
    for i in 0..24 {
        for j in 0..24 {
            let (x0, z0) = (c0.x - 6.0 + i as f32 * 0.5, c0.z - 6.0 + j as f32 * 0.5);
            let q = [Vec3::new(x0, 0.0, z0), Vec3::new(x0 + 0.5, 0.0, z0), Vec3::new(x0 + 0.5, 0.0, z0 + 0.5), Vec3::new(x0, 0.0, z0 + 0.5)];
            for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let (Some(a), Some(b), Some(c)) = (cam.screen(tri[0]), cam.screen(tri[1]), cam.screen(tri[2])) else { continue };
                raster(w, h, [a, b, c], |i, iw, bc| {
                    if iw <= img.z[i] {
                        return;
                    }
                    img.z[i] = iw;
                    let p = tri[0] * bc[0] + tri[1] * bc[1] + tri[2] * bc[2];
                    img.px[i] = floor_color(st, p, c0) * (1.0 - 0.45 * mask[i]);
                });
            }
        }
    }
    // set pieces (a chair): lit boxes
    for (c, s) in &sc.set {
        let hs = *s * 0.5;
        for (nrm, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::NEG_X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::X, Vec3::Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::X, Vec3::Y)] {
            let o = *c + nrm * hs;
            let (u, v) = (u * hs, v * hs);
            let q = [o - u - v, o + u - v, o + u + v, o - u + v];
            for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let (Some(a), Some(b), Some(cc)) = (cam.screen(tri[0]), cam.screen(tri[1]), cam.screen(tri[2])) else { continue };
                raster(w, h, [a, b, cc], |i, iw, bc| {
                    if iw <= img.z[i] {
                        return;
                    }
                    img.z[i] = iw;
                    let p = tri[0] * bc[0] + tri[1] * bc[1] + tri[2] * bc[2];
                    img.px[i] = shade(st, p, nrm, cam.eye, Vec3::new(0.55, 0.47, 0.38));
                });
            }
        }
    }
    // onion skin: earlier and later frames as tinted silhouettes behind the main pose
    for (gw, tint) in ghosts {
        let (gp, _) = skin(sc.rig, gw);
        let mut gm = vec![false; w * h];
        for t in tris.chunks_exact(3) {
            if let (Some(a), Some(b), Some(c)) = (cam.screen(gp[t[0] as usize]), cam.screen(gp[t[1] as usize]), cam.screen(gp[t[2] as usize])) {
                raster(w, h, [a, b, c], |i, _, _| gm[i] = true);
            }
        }
        for (i, g) in gm.iter().enumerate() {
            if *g {
                img.px[i] = img.px[i].lerp(*tint, 0.32);
            }
        }
    }
    for t in tris.chunks_exact(3) {
        let ids = [t[0] as usize, t[1] as usize, t[2] as usize];
        let (Some(a), Some(b), Some(c)) = (cam.screen(mp[ids[0]]), cam.screen(mp[ids[1]]), cam.screen(mp[ids[2]])) else { continue };
        raster(w, h, [a, b, c], |i, iw, bc| {
            if iw <= img.z[i] {
                return;
            }
            img.z[i] = iw;
            let p = mp[ids[0]] * bc[0] + mp[ids[1]] * bc[1] + mp[ids[2]] * bc[2];
            let n = (mn[ids[0]] * bc[0] + mn[ids[1]] * bc[1] + mn[ids[2]] * bc[2]).normalize_or_zero();
            let al = sc.tint[ids[0]] * bc[0] + sc.tint[ids[1]] * bc[1] + sc.tint[ids[2]] * bc[2];
            // an unlit material (a screen's picture, a light) shows its colour as it is
            img.px[i] = if sc.rig.glb.mesh.glow.get(ids[0]).copied().unwrap_or(false) { al } else { shade(st, p, n, cam.eye, al) };
        });
    }
    let r = (w / 360).max(1) as i32 + 1;
    for (pts, col) in trails {
        let mut last: Option<Vec3> = None;
        for p in pts {
            let s = cam.screen(*p);
            if let (Some(a), Some(b)) = (last, s) {
                line(&mut img, a, b, *col, r);
            }
            last = s;
        }
    }
    for (p, col) in dots {
        if let Some(s) = cam.screen(*p) {
            img.fill(s.x as i32 - 2 * r, s.y as i32 - r, 4 * r + 1, 2 * r + 1, *col);
        }
    }
    img
}

/// The frame with the most pose change from frame 0 among the beats
fn key_frame(bk: &Baked) -> usize {
    let n = bk.frames.len();
    if n < 2 {
        return 0;
    }
    let d = |f: usize| -> f32 { bk.frames[f].pose.rot.iter().zip(&bk.frames[0].pose.rot).map(|(a, b)| a.angle_between(*b)).sum::<f32>() + (bk.frames[f].pose.hips - bk.frames[0].pose.hips).length() * 3.0 };
    bk.beats.iter().map(|(t, _)| t.round() as usize).filter(|&f| f < n).max_by(|a, b| d(*a).total_cmp(&d(*b))).unwrap_or(n / 2)
}

fn framing(rig: &Rig, bk: &Baked, ws: &[World]) -> (Vec3, f32) {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for w in ws {
        for p in &w.pos {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
    }
    for (c, s) in &bk.set {
        lo = lo.min(*c - *s * 0.5);
        hi = hi.max(*c + *s * 0.5);
    }
    lo.y = 0.0;
    hi.y += 0.25 * rig.bones.iter().map(|b| b.size).fold(1.0, f32::max);
    ((lo + hi) * 0.5, ((hi - lo) * 0.5).length().max(0.7) + 0.08)
}

/// The camera of a FACE cell: in front of the head and turning with it, close enough to read a screen face.
/// None for a rig without eye roles
fn face_cam(rig: &Rig, w: &World, px: usize) -> Option<Cam> {
    let (l, r, h) = (rig.role("eye.L")?, rig.role("eye.R")?, rig.role("head")?);
    let at = (w.pos[l] + w.pos[r]) * 0.5 - rig.dir(w, h, Vec3::Y) * 0.014;
    Some(cam(at + rig.dir(w, h, Vec3::Z) * 0.66, at, 23.5, px, px))
}

const VIEWS: [(&str, Vec3); 3] = [("FRONT", Vec3::new(0.0, 0.16, 1.0)), ("SIDE", Vec3::new(1.0, 0.14, 0.0)), ("3/4", Vec3::new(0.7, 0.3, 0.72))];
const FOV: f32 = 30.0;

/// One pose (anim.pose): front, side and 3/4 in one picture
pub fn pose_png(rig: &Rig, bk: &Baked, path: &Path) -> Result<(), String> {
    let ws: Vec<World> = bk.frames.iter().take(1).map(|f| rig.fk(&f.pose)).collect();
    let Some(w0) = ws.first() else { return Err("no frame".into()) };
    let (center, radius) = framing(rig, bk, &ws);
    let sc = Scene { rig, st: studio(), tint: tints(rig), set: bk.set.clone(), center };
    let dist = radius / (FOV.to_radians() * 0.5).tan();
    let face = face_cam(rig, w0, 880);
    let mut im = Img::new(if face.is_some() { 1520 } else { 1080 }, 440);
    for (vi, (label, d)) in VIEWS.iter().enumerate() {
        let c = cam(center + d.normalize() * dist, center, FOV, 720, 880);
        let mut v = draw(&sc, &c, 720, 880, w0, &[], &[], &[]).down2();
        v.label(8, 8, label, 2, Vec3::ONE);
        im.blit(&v, vi * 360, 0);
    }
    if let Some(c) = face {
        let mut v = draw(&sc, &c, 880, 880, w0, &[], &[], &[]).down2();
        v.label(8, 8, "FACE", 2, Vec3::ONE);
        im.blit(&v, 1080, 0);
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    im.save(path)
}

/// The contact sheet and the GIF of a baked clip, into `out`
pub fn sheet(rig: &Rig, bk: &Baked, rep: &Report, out: &Path, gif: bool) -> Result<Value, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let ws: Vec<World> = bk.frames.iter().map(|f| rig.fk(&f.pose)).collect();
    let n = ws.len();
    if n == 0 {
        return Err("no frames".into());
    }
    let (center, radius) = framing(rig, bk, &ws);
    let sc = Scene { rig, st: studio(), tint: tints(rig), set: bk.set.clone(), center };
    let dist = radius / (FOV.to_radians() * 0.5).tan();
    let key = key_frame(bk);
    let trails: Vec<(Vec<Vec3>, Vec3)> = [("hand.L", Vec3::new(0.25, 0.45, 1.0)), ("hand.R", Vec3::new(1.0, 0.3, 0.25)), ("foot.L", Vec3::new(0.2, 0.85, 0.9)), ("foot.R", Vec3::new(1.0, 0.65, 0.15))]
        .iter()
        .filter_map(|(r, c)| rig.role(r).map(|b| (ws.iter().map(|w| w.pos[b]).collect(), *c)))
        .collect();
    let plants = |f: usize| -> Vec<(Vec3, Vec3)> { bk.frames[f].plants.iter().map(|(_, s)| (*s + Vec3::Y * 0.005, Vec3::new(0.2, 0.9, 0.3))).collect() };
    let m = n.min(12);
    let strip: Vec<usize> = (0..m).map(|i| if m == 1 { 0 } else { i * (n - 1) / (m - 1) }).collect();
    let srows = strip.len().div_ceil(6);
    let (cw, ch) = (360usize, 440usize);
    let y0 = ch + srows * 220;
    // a rig with a face: the strip's frames once more, close on the face
    let frows = if face_cam(rig, &ws[0], 8).is_some() { srows } else { 0 };
    let hgt = y0 + 180 + frows * 180 + 150;
    let mut im = Img::new(1080, hgt);
    im.fill(0, 0, 1080, hgt as i32, Vec3::splat(0.12));
    let verdict = format!("SCORE {:.0} {}", rep.score, if rep.pass { "PASS" } else { "FAIL" });
    let good = if rep.pass { Vec3::new(0.45, 1.0, 0.5) } else { Vec3::new(1.0, 0.4, 0.35) };
    for (vi, (label, d)) in VIEWS.iter().enumerate() {
        let c = cam(center + d.normalize() * dist, center, FOV, cw * 2, ch * 2);
        let gs: Vec<(usize, Vec3)> = [(key as isize - 6, Vec3::new(0.3, 0.45, 0.9)), (key as isize - 3, Vec3::new(0.3, 0.45, 0.9)), (key as isize + 3, Vec3::new(0.95, 0.6, 0.25))]
            .iter()
            .filter(|(f, _)| *f >= 0 && (*f as usize) < n && *f as usize != key)
            .map(|(f, c)| (*f as usize, *c))
            .collect();
        let ghosts: Vec<(&World, Vec3)> = gs.iter().map(|(f, c)| (&ws[*f], *c)).collect();
        let mut v = draw(&sc, &c, cw * 2, ch * 2, &ws[key], &ghosts, &trails, &[]).down2();
        v.label(8, 8, &format!("{label}  F{key} {}", bk.beat_name(key)), 2, Vec3::ONE);
        if vi == 0 {
            v.label(8, 28, &verdict, 2, good);
        }
        im.blit(&v, vi * cw, 0);
    }
    let c34 = cam(center + VIEWS[2].1.normalize() * dist, center, FOV, 360, 440);
    for (i, &f) in strip.iter().enumerate() {
        let mut v = draw(&sc, &c34, 360, 440, &ws[f], &[], &[], &plants(f)).down2();
        v.label(4, 4, &format!("{f} {}", bk.beat_name(f)), 1, Vec3::ONE);
        im.blit(&v, (i % 6) * 180, ch + (i / 6) * 220);
    }
    for (i, &f) in [n / 6, key, (5 * n) / 6].iter().enumerate() {
        let f = f.min(n - 1);
        let w = &ws[f];
        let yq = Quat::from_rotation_y(bk.frames[f].pose.yaw);
        let mid = |a: &str, b: &str| -> Option<Vec3> { Some((w.pos[rig.role(a)?] + w.pos[rig.role(b)?]) * 0.5) };
        if let Some(hm) = mid("hand.L", "hand.R") {
            let c = cam(hm + yq * Vec3::new(0.15, 0.2, 1.0).normalize() * 1.4, hm, 36.0, 360, 360);
            let mut v = draw(&sc, &c, 360, 360, w, &[], &trails, &[]).down2();
            v.label(4, 4, &format!("HANDS {f}"), 1, Vec3::ONE);
            im.blit(&v, i * 360, y0);
        }
        if let Some(fm) = mid("foot.L", "foot.R") {
            let at = fm + Vec3::Y * 0.05;
            let c = cam(at + yq * Vec3::new(1.0, 0.25, 0.3).normalize() * 1.2, at, 36.0, 360, 360);
            let mut v = draw(&sc, &c, 360, 360, w, &[], &trails, &plants(f)).down2();
            v.label(4, 4, &format!("FEET {f}"), 1, Vec3::ONE);
            im.blit(&v, i * 360 + 180, y0);
        }
    }
    if frows > 0 {
        for (i, &f) in strip.iter().enumerate() {
            if let Some(c) = face_cam(rig, &ws[f], 360) {
                let mut v = draw(&sc, &c, 360, 360, &ws[f], &[], &[], &[]).down2();
                v.label(4, 4, &format!("FACE {f}"), 1, Vec3::ONE);
                im.blit(&v, (i % 6) * 180, y0 + 180 + (i / 6) * 180);
            }
        }
    }
    let ty = (y0 + 180 + frows * 180) as i32 + 6;
    im.label(8, ty, &format!("{} ON {}  {verdict}", bk.name, bk.rig), 2, good);
    let nm = &rep.nums;
    let g = |k: &str| nm.get(k).map(|v| v.to_string()).unwrap_or_default();
    im.label(8, ty + 22, &format!("SLIDE {}CM  FLOOR {}CM  POP {}DEG ({})  LIMIT {}DEG  BALANCE {}F  SEAM {}DEG  REACH {}CM  SOCKET {}CM  STILL {}", g("slide_cm"), g("floor_cm"), g("pop_deg"), g("pop_bone").trim_matches('"'), g("limit_max_deg"), g("balance_frames"), g("seam_deg"), g("reach_cm"), g("socket_cm"), nm.get("still").and_then(|s| s.as_array()).map(|a| a.len()).unwrap_or(0)), 1, Vec3::splat(0.92));
    for (i, h) in rep.fails.iter().map(|f| format!("FAIL {f}")).chain(rep.hints.iter().cloned()).take(10).enumerate() {
        let s: String = h.chars().take(178).collect();
        im.label(8, ty + 38 + i as i32 * 10, &s, 1, if s.starts_with("FAIL") { Vec3::new(1.0, 0.5, 0.45) } else { Vec3::new(0.95, 0.85, 0.55) });
    }
    let sheet_path = out.join("sheet.png");
    im.save(&sheet_path)?;
    let mut gif_out = Value::Null;
    if gif {
        let fd = out.join("gif_frames");
        let _ = std::fs::remove_dir_all(&fd);
        std::fs::create_dir_all(&fd).map_err(|e| e.to_string())?;
        let step = if n > 90 { 2 } else { 1 };
        let cams: Vec<Cam> = VIEWS.iter().map(|(_, d)| cam(center + d.normalize() * dist, center, FOV, 480, 580)).collect();
        for (k, f) in (0..n).step_by(step).enumerate() {
            let face = face_cam(rig, &ws[f], 580);
            let mut fr = Img::new(if face.is_some() { 1010 } else { 720 }, 290);
            for (vi, c) in cams.iter().enumerate() {
                let v = draw(&sc, c, 480, 580, &ws[f], &[], &[], &plants(f)).down2();
                fr.blit(&v, vi * 240, 0);
            }
            if let Some(c) = face {
                fr.blit(&draw(&sc, &c, 580, 580, &ws[f], &[], &[], &[]).down2(), 720, 0);
            }
            fr.label(6, 6, &format!("{} F{f} {}", bk.name, bk.beat_name(f)), 1, Vec3::ONE);
            fr.save(&fd.join(format!("f_{k:03}.png")))?;
        }
        let gp = out.join(format!("{}.gif", bk.name));
        let fps = (bk.fps / step as f32).round().max(1.0);
        let st = std::process::Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-framerate", &format!("{fps}"), "-i"])
            .arg(fd.join("f_%03d.png"))
            .args(["-vf", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4"])
            .arg(&gp)
            .status();
        gif_out = match st {
            Ok(s) if s.success() => {
                let _ = std::fs::remove_dir_all(&fd);
                json!(gp.to_string_lossy())
            }
            _ => json!(format!("ffmpeg failed or missing; the frames are in {}", fd.display())),
        };
    }
    Ok(json!({"sheet": sheet_path.to_string_lossy(), "gif": gif_out, "key_frame": key, "frames": n}))
}

/// Role kinds of helper bones that only follow another bone: left out of the film's joint curve
const HELPERS: [&str; 6] = ["twist", "scapula", "deltoid", "pec", "glute", "patella"];

/// A film strip of a baked clip or a take (`anim.film {clip, cells?, from?, to?, out?}`): `cells` frames, each
/// seen from the side and from the front by a camera that goes and turns with the figure, and under them the
/// motion as curves over the same frames: the height of the pelvis, how far each sole is off the floor, the
/// speed over the ground, the largest turn any joint made in one frame, and when each foot touches the floor.
/// It is for judging motion over time: a hitch, a pop, a sliding foot or a run that never leaves the ground
/// shows here and not in one picture
pub fn film(rig: &Rig, bk: &Baked, rep: &Report, out: &Path, p: &Value) -> Result<Value, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let n = bk.frames.len();
    if n == 0 {
        return Err("no frames".into());
    }
    let num = |k: &str| p.get(k).and_then(|v| v.as_u64()).map(|v| v as usize);
    let from = num("from").unwrap_or(0).min(n - 1);
    let to = num("to").unwrap_or(n - 1).clamp(from, n - 1);
    let cells = num("cells").unwrap_or(16).clamp(1, 48).min(to - from + 1);
    let ws: Vec<World> = bk.frames.iter().map(|f| rig.fk(&f.pose)).collect();
    let root = rig.bones.iter().position(|b| b.parent.is_none()).unwrap_or(0);
    let top = ws.iter().flat_map(|w| w.pos.iter()).map(|p| p.y).fold(0.0f32, f32::max) + 0.14;
    let dist = (top * 0.5 + 0.05) / (FOV.to_radians() * 0.5).tan();
    let mut sc = Scene { rig, st: studio(), tint: tints(rig), set: bk.set.clone(), center: Vec3::ZERO };
    let (cols, cw, ch) = (8usize, 180usize, 220usize);
    let rows = cells.div_ceil(cols);
    let width = cols * cw;
    let y_graph = 2 * rows * ch + 6;
    let hgt = y_graph + 330 + 80;
    let mut im = Img::new(width, hgt);
    im.fill(0, 0, width as i32, hgt as i32, Vec3::splat(0.12));
    let strip: Vec<usize> = (0..cells).map(|i| if cells == 1 { from } else { from + i * (to - from) / (cells - 1) }).collect();
    let plants = |f: usize| -> Vec<(Vec3, Vec3)> { bk.frames[f].plants.iter().map(|(_, s)| (*s + Vec3::Y * 0.005, Vec3::new(0.2, 0.9, 0.3))).collect() };
    for (vi, (label, d)) in [("SIDE", Vec3::new(1.0, 0.08, 0.0)), ("FRONT", Vec3::new(0.0, 0.08, 1.0))].iter().enumerate() {
        for (i, &f) in strip.iter().enumerate() {
            let at = Vec3::new(ws[f].pos[root].x, top * 0.5, ws[f].pos[root].z);
            sc.center = at;
            let c = cam(at + Quat::from_rotation_y(bk.frames[f].pose.yaw) * d.normalize() * dist, at, FOV, cw * 2, ch * 2);
            let mut v = draw(&sc, &c, cw * 2, ch * 2, &ws[f], &[], &[], &plants(f)).down2();
            v.label(4, 4, &format!("{label} {f}"), 1, Vec3::ONE);
            im.blit(&v, (i % cols) * cw, (vi * rows + i / cols) * ch);
        }
    }
    // the motion over the frames from..to as curves
    let fr: Vec<usize> = (from..=to).collect();
    let m = fr.len();
    let pelvis: Vec<f32> = fr.iter().map(|&f| ws[f].pos[root].y * 100.0).collect();
    let feet: Vec<(&str, Vec3, Vec<f32>)> = rig
        .contacts
        .iter()
        .filter(|c| c.role.starts_with("foot"))
        .map(|c| {
            let col = if c.role.ends_with(".L") { Vec3::new(0.2, 0.85, 0.9) } else { Vec3::new(1.0, 0.65, 0.15) };
            (c.role.as_str(), col, fr.iter().map(|&f| rig.sole_firm(c, ws[f].pos[c.bone], ws[f].rot[c.bone]).iter().map(|v| v.y).fold(f32::MAX, f32::min) * 100.0).collect())
        })
        .collect();
    let over = |f: usize| -> f32 { if f == 0 { 0.0 } else { Vec2::new(ws[f].pos[root].x - ws[f - 1].pos[root].x, ws[f].pos[root].z - ws[f - 1].pos[root].z).length() * bk.fps } };
    let speed: Vec<f32> = fr.iter().map(|&f| if f == 0 && n > 1 { over(1) } else { over(f) }).collect();
    // the same for the whole body's weight: a pelvis that surges while the weight goes on evenly is giving
    // way to the legs' swing, not speeding up
    let coms: Vec<Vec3> = ws.iter().map(|w| rig.com(w)).collect();
    let over_w = |f: usize| -> f32 { if f == 0 { 0.0 } else { Vec2::new(coms[f].x - coms[f - 1].x, coms[f].z - coms[f - 1].z).length() * bk.fps } };
    let weight: Vec<f32> = fr.iter().map(|&f| if f == 0 && n > 1 { over_w(1) } else { over_w(f) }).collect();
    let helper = |i: usize| rig.bones[i].role.as_deref().is_some_and(|r| HELPERS.contains(&r.split('.').next().unwrap_or("")));
    let turn = |f: usize| -> (f32, usize) {
        if f == 0 {
            return (0.0, 0);
        }
        (0..rig.bones.len()).filter(|&i| !helper(i)).map(|i| (bk.frames[f].pose.rot[i].angle_between(bk.frames[f - 1].pose.rot[i]).to_degrees(), i)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
    };
    let turns: Vec<(f32, usize)> = fr.iter().map(|&f| turn(f)).collect();
    let step: Vec<f32> = turns.iter().map(|t| t.0).collect();
    let (gx0, gx1) = (156.0f32, width as f32 - 10.0);
    let x_of = |k: usize| gx0 + if m > 1 { k as f32 / (m - 1) as f32 } else { 0.5 } * (gx1 - gx0);
    let band = |im: &mut Img, y0: usize, h: usize, name: &str, unit: &str, curves: &[(&[f32], Vec3)]| -> (f32, f32) {
        im.fill(gx0 as i32 - 2, y0 as i32, (gx1 - gx0) as i32 + 4, h as i32, Vec3::splat(0.17));
        for &f in &strip {
            im.fill(x_of(f - from) as i32, y0 as i32, 1, h as i32, Vec3::splat(0.27));
        }
        let lo = curves.iter().flat_map(|c| c.0.iter()).cloned().fold(f32::MAX, f32::min);
        let hi = curves.iter().flat_map(|c| c.0.iter()).cloned().fold(f32::MIN, f32::max);
        let y = |v: f32| y0 as f32 + 3.0 + (1.0 - (v - lo) / (hi - lo).max(1e-3)) * (h as f32 - 7.0);
        // where nought is, when the curves go to both sides of it (the floor under the soles)
        if lo < -1e-3 && hi > 1e-3 {
            im.fill(gx0 as i32 - 2, y(0.0) as i32, (gx1 - gx0) as i32 + 4, 1, Vec3::splat(0.42));
        }
        for (vals, col) in curves {
            for k in 1..vals.len() {
                line(im, Vec3::new(x_of(k - 1), y(vals[k - 1]), 0.0), Vec3::new(x_of(k), y(vals[k]), 0.0), *col, 2);
            }
        }
        im.label(6, y0 as i32 + 4, name, 1, Vec3::ONE);
        im.label(6, y0 as i32 + 16, &format!("{lo:.1} TO {hi:.1} {unit}"), 1, Vec3::splat(0.8));
        (lo, hi)
    };
    let yg = y_graph;
    let (p_lo, p_hi) = band(&mut im, yg, 76, "PELVIS HEIGHT", "CM", &[(pelvis.as_slice(), Vec3::ONE)]);
    // a hitch is a sudden change of the pelvis's rise from one frame to the next
    let (mut rise, mut hitch) = ((0.0f32, from), (0.0f32, from));
    for k in 1..m {
        let d = (pelvis[k] - pelvis[k - 1]).abs() * 10.0;
        if d > rise.0 {
            rise = (d, fr[k]);
        }
        if k + 1 < m {
            let dd = (pelvis[k + 1] - 2.0 * pelvis[k] + pelvis[k - 1]).abs() * 10.0;
            if dd > hitch.0 {
                hitch = (dd, fr[k]);
            }
        }
    }
    im.label(6, yg as i32 + 28, &format!("BOB {:.1}  HITCH {:.0} MM F{}", p_hi - p_lo, hitch.0, hitch.1), 1, Vec3::splat(0.8));
    let soles: Vec<(&[f32], Vec3)> = feet.iter().map(|f| (f.2.as_slice(), f.1)).collect();
    if !soles.is_empty() {
        band(&mut im, yg + 82, 76, "SOLES OFF THE FLOOR", "CM", &soles);
    }
    band(&mut im, yg + 164, 60, "SPEED: PELVIS, WEIGHT", "M/S", &[(weight.as_slice(), Vec3::splat(0.62)), (speed.as_slice(), Vec3::new(0.45, 1.0, 0.5))]);
    let range = |v: &[f32]| (v.iter().cloned().fold(f32::MAX, f32::min), v.iter().cloned().fold(f32::MIN, f32::max));
    let ((s_lo, s_hi), (w_lo, w_hi)) = (range(&speed), range(&weight));
    let (_, t_hi) = band(&mut im, yg + 230, 60, "MOST A JOINT TURNS", "DEG A FRAME", &[(step.as_slice(), Vec3::new(1.0, 0.45, 0.4))]);
    let worst = turns.iter().zip(&fr).fold((0.0f32, 0usize, from), |a, (t, f)| if t.0 > a.0 { (t.0, t.1, *f) } else { a });
    let worst_bone = rig.bones[worst.1].role.clone().unwrap_or_else(|| rig.bones[worst.1].name.clone());
    im.label(6, yg as i32 + 258, &format!("{worst_bone} F{}", worst.2), 1, Vec3::splat(0.8));
    // when each foot touches the floor: both rows empty is a flight, both full a double support
    im.fill(gx0 as i32 - 2, yg as i32 + 296, (gx1 - gx0) as i32 + 4, 22, Vec3::splat(0.17));
    im.label(6, yg as i32 + 303, "FEET ON THE FLOOR", 1, Vec3::ONE);
    let (mut flight, mut double, mut single) = (0usize, 0usize, 0usize);
    for k in 0..m {
        let on: Vec<bool> = feet.iter().map(|f| f.2[k] < super::take::TOUCH * 100.0).collect();
        for (row, (f, o)) in feet.iter().zip(&on).enumerate() {
            if *o {
                let (xa, xb) = (x_of(k) as i32, if k + 1 < m { x_of(k + 1) as i32 } else { x_of(k) as i32 + 2 });
                im.fill(xa, yg as i32 + 298 + row as i32 * 10, (xb - xa).max(1), 8, f.1);
            }
        }
        match on.iter().filter(|o| **o).count() {
            0 => flight += 1,
            1 => single += 1,
            _ => double += 1,
        }
    }
    for &f in &strip {
        im.label(x_of(f - from) as i32 - 5, yg as i32 + 321, &format!("{f}"), 1, Vec3::splat(0.7));
    }
    let ty = yg as i32 + 336;
    let verdict = format!("SCORE {:.0} {}", rep.score, if rep.pass { "PASS" } else { "FAIL" });
    let good = if rep.pass { Vec3::new(0.45, 1.0, 0.5) } else { Vec3::new(1.0, 0.4, 0.35) };
    let mean = speed.iter().sum::<f32>() / m as f32;
    im.label(8, ty, &format!("{} ON {}  FRAMES {from}-{to} OF {n} AT {:.0} A SECOND  {verdict}", bk.name, bk.rig, bk.fps), 2, good);
    im.label(8, ty + 22, &format!("MEAN SPEED {mean:.2} M/S   FLIGHT {flight} FRAMES   ONE FOOT {single}   BOTH FEET {double}"), 1, Vec3::splat(0.92));
    for (i, h) in rep.fails.iter().map(|f| format!("FAIL {f}")).chain(rep.hints.iter().cloned()).take(4).enumerate() {
        let s: String = h.chars().take(236).collect();
        im.label(8, ty + 34 + i as i32 * 10, &s, 1, if s.starts_with("FAIL") { Vec3::new(1.0, 0.5, 0.45) } else { Vec3::new(0.95, 0.85, 0.55) });
    }
    let path = out.join(format!("film_{from}_{to}.png"));
    im.save(&path)?;
    let r2 = |v: f32| (v as f64 * 100.0).round() / 100.0;
    Ok(json!({"film": path.to_string_lossy(), "frames": [from, to], "cells": strip,
              "numbers": {"pelvis_cm": [r2(p_lo), r2(p_hi)], "bob_cm": r2(p_hi - p_lo), "rise_mm": [r2(rise.0), rise.1], "hitch_mm": [r2(hitch.0), hitch.1],
                          "speed_mps": [r2(s_lo), r2(s_hi), r2(mean)], "weight_speed_mps": [r2(w_lo), r2(w_hi)], "turn_deg": [r2(t_hi), worst.2, worst_bone],
                          "flight_frames": flight, "one_foot_frames": single, "both_feet_frames": double}}))
}
