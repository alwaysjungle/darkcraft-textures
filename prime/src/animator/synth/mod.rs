//! synth: the render-and-compare side of the input-to-rig engine (shared by fighting and locomotion).
//! raster: weak-perspective capsule rasteriser (rgb, z, seg, mask) for any rig at any size; style: style cards built
//! from input frames and applied to our renders; dt: exact squared EDT; cost: two-way silhouette, chamfer, IoU, points.
#![allow(dead_code)]
pub mod cost;
pub mod dt;
pub mod raster;
pub mod style;

use super::body::*;
use super::math::*;
use super::solve::{fk, prior};
use serde_json::{json, Value};

pub fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// A default test rig: the mannequin with a one-handed mace.
pub fn test_rig(h: f64) -> Model {
    let bp = BodyParams { height: h, mass: 80.0 * (h / 1.8).powi(3), strength: 1.0, shoulders: 1.0 };
    let wp = WeaponParams { kind: "mace".into(), mass: 3.0, len: 0.85, hands: 1 };
    mannequin(&bp, &wp)
}

/// animator.synth_test {px?, n?, out?}: render, mask, cost(self) = 0, digest twice, renders/s on all threads.
pub fn synth_test(p: &Value) -> Result<Value, String> {
    let px = p.get("px").and_then(|v| v.as_u64()).unwrap_or(160) as usize;
    let n = p.get("n").and_then(|v| v.as_u64()).unwrap_or(20000) as usize;
    let m = test_rig(1.8);
    let rel = prior(&m);
    let pose = fk(&m, m.segs[0].rest, Q::ID, &rel);
    let pts: Vec<V3> = pose.iter().map(|x| x.0).collect();
    let v = raster::View::frame(px, px, 0.5, 0.17, &pts, 0.12);
    let look = raster::Look { seg_cols: true, robe: None, shade: true };
    let r1 = raster::render(&m, &pose, &v, &look, [255, 255, 255]);
    let r2 = raster::render(&m, &pose, &v, &look, [255, 255, 255]);
    let d1 = fnv(&r1.seg, fnv(&r1.rgb, 0xcbf29ce484222325));
    let d2 = fnv(&r2.seg, fnv(&r2.rgb, 0xcbf29ce484222325));
    let mask = r1.mask();
    let fit = cost::Fit::new(&mask, px, px);
    let c_self = cost::two_way(&fit, &r2.mask(), 0.0);
    let ch_self = cost::chamfer(&fit, &r2.mask());
    let mut rel2 = rel.clone();
    rel2[3] = (Q::axis_angle(V3::X, -1.2) * rel2[3]).norm();
    let pose2 = fk(&m, m.segs[0].rest, Q::ID, &rel2);
    let r3 = raster::render(&m, &pose2, &v, &look, [255, 255, 255]);
    let c_pert = cost::two_way(&fit, &r3.mask(), 0.0);
    let nt = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(8);
    let t0 = std::time::Instant::now();
    let mut parts = vec![0.0f64; nt];
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..nt)
            .map(|t| {
                let (m, rel, fit, look) = (&m, &rel, &fit, &look);
                sc.spawn(move || {
                    let mut acc = 0.0;
                    let mut i = t;
                    while i < n {
                        let mut rl = rel.clone();
                        rl[3] = (Q::axis_angle(V3::X, -((i % 24) as f64) * 0.1) * rl[3]).norm();
                        let ps = fk(m, m.segs[0].rest, Q::ID, &rl);
                        let r = raster::render(m, &ps, &v, look, [255, 255, 255]);
                        acc += cost::outside(fit, &r.seg);
                        i += nt;
                    }
                    acc
                })
            })
            .collect();
        for (t, h) in hs.into_iter().enumerate() {
            parts[t] = h.join().unwrap_or(0.0);
        }
    });
    let secs = t0.elapsed().as_secs_f64();
    let acc: f64 = parts.iter().sum();
    let mut out = Value::Null;
    if let Some(o) = p.get("out").and_then(|v| v.as_str()) {
        let mut sheet = raster::Raster::new(px * 3, px + 14, [255, 255, 255]);
        sheet.blit(&r1, 0, 14);
        sheet.blit(&r3, px, 14);
        let side = raster::render(&m, &pose, &v.side(), &look, [255, 255, 255]);
        sheet.blit(&side, 2 * px, 14);
        sheet.text(4, 3, "SYNTH TEST FRONT PERTURBED SIDE", 2, [0, 0, 0]);
        raster::write_png(std::path::Path::new(o), sheet.w, sheet.h, &sheet.rgb)?;
        out = json!(o);
    }
    Ok(json!({
        "px": px, "digest_a": format!("{d1:016x}"), "digest_b": format!("{d2:016x}"), "digest_equal": d1 == d2,
        "mask_px": mask.iter().filter(|&&x| x != 0).count(), "hpx": fit.hpx,
        "cost_self": c_self, "chamfer_self": ch_self, "cost_perturbed": c_pert,
        "threads": nt, "renders": n, "secs": secs, "renders_per_s": n as f64 / secs, "checksum": acc, "png": out,
    }))
}
