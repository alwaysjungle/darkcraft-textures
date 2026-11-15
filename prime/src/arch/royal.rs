//! "Royal capital" dressing: the cathedral style raised to a capital's grandeur. Gilded
//! ribbed domes on every tower top, statues along the parapets, lantern pillars at the doors,
//! a rusticated base and string courses round the outside.

use super::pieces::segs;
use super::trace::{self, TrimAt};
use super::{def, new_id, Piece};
use crate::voxel::{World, VOXEL};
use bevy::math::{IVec3, Vec3};

fn named(p: &Piece, name: &str) -> Piece {
    let mut q = p.clone();
    q.id = new_id();
    q.def = def(name).expect(name).name;
    q
}

/// Turns a cathedral dressing of a structure into the royal-capital version.
pub fn royal_from(w: &World, base: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::with_capacity(base.len() + 24);
    let mut exterior: Option<Piece> = None;
    // tower tops that take a dome: the dome fills the top, so their parapet goes and the
    // corner pinnacles come down onto the wall head
    let crowns: Vec<Vec<Vec3>> = base.iter().filter(|p| matches!(p.def, "Spire" | "Conical Roof" | "Ribbed Dome")).map(|p| p.pts.clone()).collect();
    let on_crown = |q: Vec3| crowns.iter().any(|c| c.iter().any(|v| v.distance(q) < 0.05));
    for p in base {
        match p.def {
            // every tower top a dome, gilded (the cathedral's own round-top domes too)
            "Spire" | "Conical Roof" | "Ribbed Dome" => {
                let mut d = named(&p, "Ribbed Dome");
                d.id = p.id;
                d.mat = 1;
                d.w = 0.2;
                if std::env::var("WP_DRESS_DEBUG").is_ok() {
                    eprintln!("royal dome from {} closed={} pts={:?}", p.def, d.closed, d.pts.iter().map(|q| (q.x, q.y, q.z)).collect::<Vec<_>>());
                }
                out.push(d);
            }
            "Plain Parapet" if crowns.contains(&p.pts) => {}
            "Pinnacle" if p.pts.len() == 1 && on_crown(p.pts[0] - Vec3::Y * 1.05) => {
                let mut q = p;
                q.pts[0] -= Vec3::Y * 1.05;
                out.push(q);
            }
            // statues along every long straight stretch of parapet
            "Plain Parapet" => {
                for (k, sg) in segs(&p.pts, p.closed).into_iter().enumerate() {
                    if sg.len < 6.0 {
                        continue;
                    }
                    let mut st = named(&p, "Parapet Statues");
                    st.pts = vec![sg.a + sg.d * 0.9 + Vec3::Y * 0.95, sg.b - sg.d * 0.9 + Vec3::Y * 0.95];
                    st.closed = false;
                    st.scale = 0.8;
                    st.seed = p.seed ^ (k as u32 * 7919);
                    st.ruin = 0.0;
                    out.push(st);
                }
                out.push(p);
            }
            // lantern pillars instead of torch stands at the doors
            "Torch Stand" => {
                let mut l = named(&p, "Lantern Pillar");
                l.id = p.id;
                out.push(l);
            }
            // a rusticated base, and string courses traced at storey heights from the same wall
            "Base Course" => {
                let mut r = named(&p, "Rusticated Base");
                r.id = p.id;
                exterior = Some(r.clone());
                out.push(r);
            }
            _ => out.push(p),
        }
    }
    if let Some(b) = exterior {
        if let Some(sg) = segs(&b.pts, b.closed).into_iter().next() {
            let mid = (sg.a + sg.b) * 0.5;
            // the run's out normal faces away from the wall: step back into it for the hit voxel
            let n = IVec3::new(sg.o.x.round() as i32, 0, sg.o.z.round() as i32);
            if n != IVec3::ZERO {
                for (k, up) in [4.5f32, 9.0].iter().enumerate() {
                    let y = mid.y + up;
                    let inside = mid - sg.o * (VOXEL * 0.5);
                    let hit = IVec3::new((inside.x / VOXEL).floor() as i32, (y / VOXEL).floor() as i32, (inside.z / VOXEL).floor() as i32);
                    if !w.solid(hit) || w.solid(hit + n) {
                        continue;
                    }
                    if let Some(r) = trace::trim_run(w, hit, n, TrimAt::Aim, y, 600) {
                        let mut sc = named(&b, "String Course");
                        sc.pts = r.pts;
                        sc.closed = r.closed;
                        sc.seed = b.seed ^ (k as u32 + 11);
                        out.push(sc);
                    }
                }
            }
        }
    }
    out
}
