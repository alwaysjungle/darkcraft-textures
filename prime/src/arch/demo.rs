//! Shots demo for the architecture kit: a small gothic chapter house with a tower and a
//! walled forecourt, dressed through the same traces the user's clicks run (so the shots
//! test the smart placement as well as the pieces).

use super::trace::{self, TrimAt};
use super::{def, new_id, Piece};
use crate::blueprint::Blueprint;
use crate::voxel::{World as VWorld, VOXEL};
use bevy::math::{IVec3, Vec2, Vec3};

const CASTLE: u8 = 11;
const LIME: u8 = 12;

fn v(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// The chapter house: vaulted hall (13 x 8 m inside, 6.5 m high, flat roof), a three-storey
/// tower beside it, doors, tall windows, tower slits.
pub fn chapter_house() -> Blueprint {
    let mut b = Blueprint::new("Chapter House", v(42, 31, 24), false);
    b.fill(v(0, 0, 4), v(29, 0, 23), LIME);
    b.fill(v(0, 1, 4), v(29, 15, 23), CASTLE);
    b.clear(v(2, 1, 6), v(27, 13, 21));
    b.fill(v(30, 0, 0), v(41, 0, 11), LIME);
    b.fill(v(30, 1, 0), v(41, 29, 11), CASTLE);
    b.clear(v(32, 1, 2), v(39, 11, 9));
    b.clear(v(32, 13, 2), v(39, 27, 9));
    // doors: front, hall to tower
    b.clear(v(13, 1, 4), v(16, 7, 5));
    b.clear(v(28, 1, 6), v(31, 7, 9));
    // tall windows front and back, one each side
    for x in [4, 23] {
        b.clear(v(x, 4, 4), v(x + 2, 9, 5));
        b.clear(v(x, 4, 22), v(x + 2, 9, 23));
    }
    b.clear(v(0, 4, 12), v(1, 9, 14));
    // tower slits and an upper window
    b.clear(v(36, 15, 0), v(36, 19, 1));
    b.clear(v(36, 22, 0), v(36, 25, 1));
    b.clear(v(40, 16, 4), v(41, 20, 6));
    b
}

fn piece(name: &str) -> Piece {
    let d = def(name).expect(name);
    Piece { id: new_id(), def: d.name, scale: 1.0, h: 4.0, seed: (name.len() as u32).wrapping_mul(2654435761) | 1, ..Default::default() }
}

/// Builds the chapter house at `site` (metres) and dresses it. Returns the pieces, the
/// world positions of (front door, hall centre, tower room centre, tower top) and the
/// outward front direction.
pub fn build(w: &mut VWorld, site: Vec3) -> (Vec<Piece>, [Vec3; 4], Vec3) {
    let bp = chapter_house();
    let center = IVec3::new((site.x / VOXEL) as i32, (site.y / VOXEL) as i32, (site.z / VOXEL) as i32);
    let a = bp.grounded_anchor(w, center, 0);
    bp.paste_grounded(w, center, 0, false);
    let at = |x: i32, y: i32, z: i32| a + v(x, y, z);
    let m = |p: IVec3| (p.as_vec3() + Vec3::splat(0.5)) * VOXEL;
    let mut out: Vec<Piece> = Vec::new();
    let front = Vec3::NEG_Z;
    let trim = |name: &str, w: &VWorld, hit: IVec3, n: IVec3, at_: TrimAt, aim_y: f32| -> Option<Piece> {
        let r = trace::trim_run(w, hit, n, at_, aim_y, 400)?;
        let mut p = piece(name);
        p.pts = r.pts;
        p.closed = r.closed;
        Some(p)
    };
    let opening = |name: &str, w: &VWorld, hit: IVec3, n: IVec3, aim: Vec3| -> Option<Piece> {
        let (lo, hi, u, t) = trace::opening(w, hit, n, aim)?;
        let mut p = piece(name);
        p.pts = vec![lo, hi];
        p.nrm = n.as_vec3();
        p.dir = u;
        p.w = t;
        Some(p)
    };
    let room = |name: &str, w: &VWorld, hit: IVec3| -> Option<Piece> {
        let (lo, hi, floor) = trace::ceiling_room(w, hit, 6000)?;
        let mut p = piece(name);
        p.pts = vec![lo, hi];
        p.h = lo.y - floor;
        Some(p)
    };
    let top = |name: &str, w: &VWorld, hit: IVec3, aim: Vec3, ruin: f32| -> Option<Piece> {
        let r = trace::top_outline(w, hit, aim, 20_000)?;
        let mut p = piece(name);
        p.pts = r.pts;
        p.closed = r.closed;
        p.ruin = ruin;
        Some(p)
    };
    // ---- hall interior: rib vault, stone skirting, chandeliers
    out.extend(room("Rib Vault", w, at(14, 14, 13)));
    out.extend(trim("Stone Skirting", w, at(10, 2, 22), v(0, 0, -1), TrimAt::Floor, 0.0));
    for x in [8, 21] {
        let mut c = piece("Chandelier");
        c.pts = vec![m(at(x, 14, 13)) - Vec3::Y * (VOXEL * 0.5)];
        c.h = 6.5;
        out.push(c);
    }
    // ---- tower ground room: braced beams, wainscot, crown moulding, a hanging cage above
    out.extend(room("Braced Beams", w, at(35, 12, 5)));
    out.extend(trim("Wainscot Panels", w, at(35, 2, 10), v(0, 0, -1), TrimAt::Floor, 0.0));
    out.extend(trim("Crown Moulding", w, at(35, 10, 10), v(0, 0, -1), TrimAt::Ceiling, 0.0));
    // ---- exterior
    out.extend(top("Battlements", w, at(35, 29, 1), m(at(35, 29, 0)), 0.15));
    if let Some(mut sp) = top("Spire", w, at(35, 29, 1), m(at(35, 29, 0)), 0.0) {
        sp.w = 1.0;
        out.push(sp);
    }
    out.extend(top("Machicolations", w, at(10, 15, 5), m(at(10, 15, 4)), 0.1));
    out.extend(trim("String Course", w, at(8, 9, 4), v(0, 0, -1), TrimAt::Aim, m(at(8, 10, 4)).y));
    out.extend(trim("Base Course", w, at(8, 2, 4), v(0, 0, -1), TrimAt::Floor, 0.0));
    if let Some((b, t, na, nb)) = trace::outside_corner(w, at(31, 6, 0), v(0, 0, -1)) {
        let mut q = piece("Quoins");
        q.pts = vec![b, t];
        q.nrm = na;
        q.dir = nb;
        out.push(q);
    }
    if let Some((b, t, na, nb)) = trace::outside_corner(w, at(40, 6, 0), v(0, 0, -1)) {
        let mut q = piece("Quoins");
        q.pts = vec![b, t];
        q.nrm = na;
        q.dir = nb;
        out.push(q);
    }
    let door_c = m(at(14, 3, 4)) + Vec3::new(VOXEL * 0.5, 0.0, -VOXEL * 0.5);
    out.extend(opening("Gothic Portal", w, at(12, 4, 4), v(0, 0, -1), door_c));
    out.extend(opening("Wooden Door", w, at(12, 4, 4), v(0, 0, -1), door_c));
    for x in [3, 26] {
        let wc = m(at(if x == 3 { 5 } else { 24 }, 6, 4)) - Vec3::Z * (VOXEL * 0.5);
        out.extend(opening("Tracery Window", w, at(x, 6, 4), v(0, 0, -1), wc));
    }
    for x in [10, 20] {
        let (f, tp) = trace::wall_span(w, at(x, 6, 4), v(0, 0, -1));
        let face = m(at(x, 6, 4)) - Vec3::Z * (VOXEL * 0.5);
        let mut b = piece("Buttress");
        b.pts = vec![Vec3::new(face.x, f, face.z), Vec3::new(face.x, tp, face.z)];
        b.nrm = front;
        out.push(b);
    }
    for x in [11, 18] {
        let face = m(at(x, 5, 4)) - Vec3::Z * (VOXEL * 0.5) + Vec3::Y * 0.1;
        let mut t = piece("Wall Torch");
        t.pts = vec![face];
        t.nrm = front;
        out.push(t);
    }
    // ---- forecourt (in front of the door, down the -z side)
    let door_ground = Vec3::new(door_c.x, m(at(14, 1, 4)).y - VOXEL * 0.5, door_c.z - 0.3);
    let gy = |w: &VWorld, x: f32, z: f32| trace::ground_at(w, x, z, door_ground.y + 2.0);
    let g = |w: &VWorld, x: f32, z: f32| trace::settle(w, Vec3::new(x, gy(w, x, z), z), 0.6);
    let path_end = door_ground + front * 16.0;
    let mut path = piece("Flagstone Path");
    path.pts = super::ground_pts(w, door_ground + front * 0.6, path_end, 0.62);
    out.push(path);
    for (k, s) in [3.0f32, 9.0, 15.0].iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            if k == 1 && side > 0.0 {
                continue;
            }
            let q = door_ground + front * *s + Vec3::X * (side * 1.9);
            let mut l = piece("Lamp Post");
            l.pts = vec![g(w, q.x, q.z)];
            l.seed = k as u32 * 2 + (side > 0.0) as u32;
            out.push(l);
        }
    }
    // spear fence across the forecourt with a gate on the path
    let fy = door_ground.z - 17.0;
    let mut fence_l = piece("Wrought Iron Fence");
    fence_l.pts = super::ground_pts(w, g(w, door_ground.x - 13.0, fy), g(w, door_ground.x - 2.4, fy), 2.6);
    out.push(fence_l);
    let mut fence_r = piece("Wrought Iron Fence");
    fence_r.pts = super::ground_pts(w, g(w, door_ground.x + 2.4, fy), g(w, door_ground.x + 13.0, fy), 2.6);
    out.push(fence_r);
    let mut gate = piece("Iron Gate");
    gate.pts = vec![g(w, door_ground.x - 1.7, fy), g(w, door_ground.x + 1.7, fy)];
    out.push(gate);
    // balustrade on the right of the path, chain barrier on the left
    let mut bal = piece("Stone Balustrade");
    bal.pts = vec![g(w, door_ground.x + 4.5, door_ground.z - 3.0), g(w, door_ground.x + 4.5, door_ground.z - 12.0)];
    out.push(bal);
    let mut ch = piece("Chain Barrier");
    ch.pts = super::ground_pts(w, g(w, door_ground.x - 4.0, door_ground.z - 3.0), g(w, door_ground.x - 4.0, door_ground.z - 12.0), 2.5);
    out.push(ch);
    // graveyard corner, statue, fountain, ruins
    for k in 0..9u32 {
        let q = Vec2::new(door_ground.x - 7.5 - (k % 3) as f32 * 1.7, door_ground.z - 5.0 - (k / 3) as f32 * 2.2);
        let mut gs = piece("Gravestone");
        gs.pts = vec![g(w, q.x, q.y)];
        gs.seed = k * 7 + 3;
        gs.yaw = std::f32::consts::PI + (k as f32 * 1.3).sin() * 0.15;
        gs.ruin = (k % 4) as f32 * 0.25;
        out.push(gs);
    }
    let singles: [(&str, f32, f32, f32); 8] = [
        ("Hooded Statue", 7.5, -6.0, std::f32::consts::PI),
        ("Fountain", 8.5, -12.5, 0.0),
        ("Broken Column", 11.0, -4.0, 0.3),
        ("Broken Column", -11.5, -12.0, 1.1),
        ("Masonry Pile", 10.5, -8.5, 0.0),
        ("Brazier", -2.6, -1.6, 0.0),
        ("Wayside Shrine", -11.0, -15.0, std::f32::consts::PI),
        ("Ringed Cross", -6.0, -14.5, std::f32::consts::PI),
    ];
    for (name, dx, dz, yaw) in singles {
        let mut p = piece(name);
        p.pts = vec![g(w, door_ground.x + dx, door_ground.z + dz)];
        p.yaw = yaw;
        out.push(p);
    }
    // ---- hall furnishing: pews facing an altar, candelabra, lectern, a sarcophagus
    let floor_pt = |x: f32, z: f32| {
        let p = (a.as_vec3() + Vec3::new(x, 1.0, z)) * VOXEL;
        Vec3::new(p.x, p.y, p.z)
    };
    for row in 0..5 {
        for side in [-1.0f32, 1.0] {
            let mut pw = piece("Pew");
            pw.pts = vec![floor_pt(15.0 + side * 4.4, 10.0 + row as f32 * 2.0)];
            pw.seed = row * 2 + (side > 0.0) as u32;
            out.push(pw);
        }
    }
    let mut alt = piece("Altar");
    alt.pts = vec![floor_pt(15.0, 20.0)];
    alt.yaw = std::f32::consts::PI;
    out.push(alt);
    for dx in [-3.2f32, 3.2] {
        let mut cb = piece("Candelabrum");
        cb.pts = vec![floor_pt(15.0 + dx, 20.0)];
        out.push(cb);
    }
    let mut lec = piece("Lectern");
    lec.pts = vec![floor_pt(19.0, 18.0)];
    lec.yaw = 0.4;
    out.push(lec);
    let mut sar = piece("Sarcophagus");
    sar.pts = vec![floor_pt(15.0, 7.6)];
    sar.yaw = std::f32::consts::FRAC_PI_2;
    sar.ruin = 0.5;
    out.push(sar);
    // ---- tower room bookshelf, facade gargoyles and shields, a ladder up the tower
    // a fog gate in the doorway from the hall into the tower
    out.extend(opening("Fog Gate", w, at(28, 4, 5), v(-1, 0, 0), m(at(28, 3, 7)) + Vec3::new(-VOXEL * 0.5, 0.0, VOXEL * 0.5)));
    // light the windowless tower room: a lantern from the beams, torches on two walls
    let mut hl = piece("Hanging Lantern");
    hl.pts = vec![m(at(35, 12, 5)) - Vec3::Y * (VOXEL * 0.5)];
    hl.h = 5.5;
    out.push(hl);
    for (x, z, nn) in [(32, 5, Vec3::X), (39, 4, Vec3::NEG_X)] {
        let mut tt = piece("Wall Torch");
        tt.pts = vec![m(at(x, 5, z)) - nn * (VOXEL * 0.5) + Vec3::Y * 0.1];
        tt.nrm = nn;
        out.push(tt);
    }
    let mut bk = piece("Bookshelf");
    let bf = m(at(37, 1, 10)) - Vec3::Z * (VOXEL * 0.5);
    bk.pts = vec![Vec3::new(bf.x, (a.y + 1) as f32 * VOXEL, bf.z), Vec3::new(bf.x, (a.y + 12) as f32 * VOXEL, bf.z)];
    bk.nrm = Vec3::NEG_Z;
    out.push(bk);
    for x in [1, 28] {
        let mut gg = piece("Gargoyle");
        gg.pts = vec![m(at(x, 14, 4)) - Vec3::Z * (VOXEL * 0.5)];
        gg.nrm = front;
        out.push(gg);
    }
    for x in [8, 21] {
        let mut sh = piece("Heraldic Shield");
        sh.pts = vec![m(at(x, 12, 4)) - Vec3::Z * (VOXEL * 0.5) + Vec3::Y * 0.2];
        sh.nrm = front;
        out.push(sh);
    }
    let (lf, lt) = trace::wall_span(w, at(41, 3, 8), v(1, 0, 0));
    let lface = m(at(41, 3, 8)) + Vec3::X * (VOXEL * 0.5);
    let mut ld = piece("Iron Ladder");
    ld.pts = vec![Vec3::new(lface.x, lf, lface.z), Vec3::new(lface.x, lt, lface.z)];
    ld.nrm = Vec3::X;
    out.push(ld);
    // ---- cloth: tower banner, tapestry behind the altar, carpet down the aisle, curtains,
    // standards at the gate
    let mut bn = piece("Wall Banner");
    bn.pts = vec![m(at(35, 22, 0)) - Vec3::Z * (VOXEL * 0.5) + Vec3::X * 0.25];
    bn.nrm = front;
    bn.scale = 1.4;
    out.push(bn);
    for (k, x) in [8, 21].iter().enumerate() {
        let mut tp = piece("Tapestry");
        tp.pts = vec![m(at(*x, 11, 22)) - Vec3::Z * (VOXEL * 0.5)];
        tp.nrm = Vec3::NEG_Z;
        tp.mat = k as u8;
        tp.seed = 5 + k as u32;
        out.push(tp);
    }
    // ---- overgrowth: ivy climbing the tower and the hall's west end, a curtain from the
    // machicolations, ferns and brambles in the graveyard
    for (x, y, z, nn, name) in [(41i32, 6i32, 2i32, Vec3::X, "Wall Ivy"), (0, 5, 18, Vec3::NEG_X, "Wall Ivy"), (25, 12, 4, Vec3::NEG_Z, "Hanging Ivy")] {
        let mut iv = piece(name);
        iv.pts = vec![m(at(x, y, z)) + nn * (VOXEL * 0.5)];
        iv.nrm = nn;
        iv.seed = (x * 31 + z) as u32;
        out.push(iv);
    }
    for (k, (dx, dz)) in [(-8.2f32, -4.0f32), (-12.5, -7.0), (-9.6, -11.0), (6.0, -14.0), (-15.5, -3.5)].iter().enumerate() {
        let mut f = piece(if k % 2 == 0 { "Fern" } else { "Bramble" });
        f.pts = vec![g(w, door_ground.x + dx, door_ground.z + dz)];
        f.seed = 300 + k as u32;
        out.push(f);
    }
    // ---- a lamp-lit lane leading away from the forecourt gate
    let mut lane = piece("Lamp-lit Lane");
    let (la, lb) = (g(w, door_ground.x, door_ground.z - 19.5), g(w, door_ground.x + 4.0, door_ground.z - 38.0));
    let lane_c = super::ground_pts(w, la, lb, 1.0);
    super::path_bed(w, &lane_c, "Lamp-lit Lane");
    let lane_c = super::ground_pts(w, la + Vec3::Y * 0.5, lb + Vec3::Y * 0.5, 1.0);
    lane.w = lane_c.len() as f32;
    lane.pts = super::path_samples(w, &lane_c);
    out.push(lane);
    // ---- grandeur: a colossus watching over the approach, a rosette over the door, a carved
    // frieze round the tower
    // gate piers where the lane leaves for the hills
    let mut gp = piece("Gate Piers");
    gp.pts = vec![g(w, door_ground.x + 4.0, door_ground.z - 37.0)];
    gp.yaw = -(4.0f32 / 18.5).atan();
    out.push(gp);
    let mut co = piece("Colossal Statue");
    co.pts = vec![g(w, door_ground.x - 7.5, door_ground.z - 29.0)];
    co.yaw = 0.6;
    out.push(co);
    // the rosette over the west window (the portal's gable fills the front over the door)
    let mut ro = piece("Rosette Medallion");
    ro.pts = vec![m(at(0, 12, 13)) - Vec3::X * (VOXEL * 0.5) + Vec3::Z * 0.25];
    ro.nrm = Vec3::NEG_X;
    out.push(ro);
    // a clock on the tower's west face, above the hall roof
    let mut ck = piece("Tower Clock");
    ck.pts = vec![m(at(30, 23, 5)) - Vec3::X * (VOXEL * 0.5) + Vec3::Z * 0.25];
    ck.nrm = Vec3::NEG_X;
    ck.seed = 22;
    out.push(ck);
    out.extend(trim("Quatrefoil Frieze", w, at(35, 18, 0), v(0, 0, -1), TrimAt::Aim, m(at(35, 18, 0)).y));
    // ---- scatter: a patch of forest floor past the graveyard, debris by the mausoleum
    out.extend(super::scatter::scatter(w, g(w, door_ground.x - 13.0, door_ground.z - 20.0), "Scatter: Forest Floor", 5.0, 77));
    out.extend(super::scatter::scatter(w, g(w, door_ground.x - 20.0, door_ground.z - 8.0), "Scatter: Ruin Debris", 3.5, 78));
    // ---- wave 11: knight statues along the path, a mausoleum in the graveyard, a portrait in
    // the tower room, a ballista on the hall roof aimed at the gate
    for (k, dx) in [-3.4f32, 3.4].iter().enumerate() {
        let mut kn = piece("Knight Statue");
        kn.pts = vec![g(w, door_ground.x + dx, door_ground.z - 8.6)];
        kn.yaw = if *dx < 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
        kn.mat = k as u8;
        out.push(kn);
    }
    let mut mz = piece("Mausoleum");
    mz.pts = vec![g(w, door_ground.x - 17.0, door_ground.z - 13.0)];
    mz.yaw = std::f32::consts::FRAC_PI_2;
    out.push(mz);
    let mut pr = piece("Portrait");
    pr.pts = vec![m(at(40, 4, 5)) - Vec3::X * (VOXEL * 0.5)];
    pr.nrm = Vec3::NEG_X;
    out.push(pr);
    let mut bl = piece("Ballista");
    bl.pts = vec![(a.as_vec3() + Vec3::new(14.0, 16.0, 12.0)) * VOXEL];
    bl.yaw = std::f32::consts::PI;
    out.push(bl);
    // ---- wave 9: twisted columns framing the door, an angel by the fountain, grave lanterns
    // in the graveyard, a votive rack by the altar, epitaph plaques in the hall
    for dx in [-2.3f32, 2.3] {
        let mut tc = piece("Twisted Column");
        tc.pts = vec![g(w, door_ground.x + dx, door_ground.z - 1.1)];
        tc.h = 4.4;
        out.push(tc);
    }
    let mut an = piece("Kneeling Angel");
    an.pts = vec![g(w, door_ground.x + 11.8, door_ground.z - 12.0)];
    an.yaw = -1.9;
    out.push(an);
    for (k, (dx, dz)) in [(-6.0f32, -2.4f32), (-11.2, -9.6)].iter().enumerate() {
        let mut gl = piece("Grave Lantern");
        gl.pts = vec![g(w, door_ground.x + dx, door_ground.z + dz)];
        gl.seed = 40 + k as u32;
        out.push(gl);
    }
    let mut vr = piece("Votive Rack");
    vr.pts = vec![floor_pt(19.5, 20.6)];
    vr.yaw = std::f32::consts::PI;
    out.push(vr);
    for x in [9, 20] {
        let mut ep = piece("Epitaph Plaque");
        ep.pts = vec![m(at(x, 4, 5)) + Vec3::Z * (VOXEL * 0.5)];
        ep.nrm = Vec3::Z;
        ep.seed = x as u32;
        out.push(ep);
    }
    // ---- wave 6: stained glass, a statue niche, a balcony, an archway, a campfire
    for x in [3, 26] {
        let wc = m(at(if x == 3 { 5 } else { 24 }, 6, 23)) + Vec3::Z * (VOXEL * 0.5);
        out.extend(opening("Stained Glass", w, at(x, 6, 23), v(0, 0, 1), wc));
        let wf = m(at(if x == 3 { 5 } else { 24 }, 6, 4)) - Vec3::Z * (VOXEL * 0.5);
        out.extend(opening("Stained Glass", w, at(x, 6, 4), v(0, 0, -1), wf));
    }
    let mut ni = piece("Statue Niche");
    ni.pts = vec![m(at(35, 10, 0)) - Vec3::Z * (VOXEL * 0.5) + Vec3::X * 0.25];
    ni.nrm = front;
    out.push(ni);
    let mut bc = piece("Balcony");
    bc.pts = vec![m(at(35, 14, 11)) + Vec3::Z * (VOXEL * 0.5)];
    bc.nrm = Vec3::Z;
    out.push(bc);
    let mut aw = piece("Pointed Archway");
    aw.pts = vec![g(w, door_ground.x - 2.4, door_ground.z - 10.5), g(w, door_ground.x + 2.4, door_ground.z - 10.5)];
    out.push(aw);
    for (k, (dx, dz)) in [(-15.0f32, -2.0f32), (13.5, -14.0), (-16.5, -16.0)].iter().enumerate() {
        let mut dt = piece("Dead Tree");
        dt.pts = vec![g(w, door_ground.x + dx, door_ground.z + dz)];
        dt.seed = 31 + k as u32 * 17;
        out.push(dt);
    }
    let mut cf = piece("Campfire");
    cf.pts = vec![g(w, door_ground.x + 9.5, door_ground.z - 15.0)];
    out.push(cf);
    // ---- wave 5: checkered hall floor, a bartizan, a flying buttress, graveyard monuments,
    // fire by the gate
    if let Some((lo, hi)) = trace::floor_room(w, at(14, 0, 13), 6000) {
        let mut fl = piece("Checkered Floor");
        fl.pts = vec![lo, hi];
        out.push(fl);
    }
    if let Some((b, t, na, nb)) = trace::outside_corner(w, at(0, 13, 4), v(0, 0, -1)) {
        let mut bz = piece("Bartizan");
        bz.pts = vec![b, t];
        bz.nrm = na;
        bz.dir = nb;
        out.push(bz);
    }
    let (ff, ft) = trace::wall_span(w, at(0, 6, 8), v(-1, 0, 0));
    let fface = m(at(0, 6, 8)) - Vec3::X * (VOXEL * 0.5);
    let mut fb = piece("Flying Buttress");
    fb.pts = vec![Vec3::new(fface.x, ff, fface.z), Vec3::new(fface.x, ft, fface.z)];
    fb.nrm = Vec3::NEG_X;
    out.push(fb);
    for (name, dx, dz, yaw) in [("Mortsafe", -10.5f32, -3.0f32, 0.1f32), ("Canopy Tomb", -14.5, -8.0, 1.5708), ("Torch Stand", -2.2, -16.4, 0.0), ("Torch Stand", 2.2, -16.4, 0.0)] {
        let mut pc = piece(name);
        pc.pts = vec![g(w, door_ground.x + dx, door_ground.z + dz)];
        pc.yaw = yaw;
        out.push(pc);
    }
    let mut cp = piece("Carpet Runner");
    cp.pts = vec![floor_pt(15.0, 6.6), floor_pt(15.0, 18.6)];
    out.push(cp);
    out.extend(opening("Curtains", w, at(3, 6, 22), v(0, 0, -1), m(at(5, 6, 22)) - Vec3::Z * (VOXEL * 0.5)));
    for dx in [-3.6f32, 3.6] {
        let mut st = piece("Standard");
        st.pts = vec![g(w, door_ground.x + dx, door_ground.z - 16.2)];
        st.yaw = 0.0;
        st.mat = 1;
        out.push(st);
    }
    for p in out.iter_mut() {
        if p.def().mode == super::Mode::Floor {
            super::ground_piece(w, p);
        }
    }
    let hall = m(at(14, 4, 13));
    // a royal-capital showcase east of the chapter house: a round tower kit in the Royal
    // Capital dress (gilded dome, statues, lantern pillars, rusticated base, string courses)
    if let Some(kit) = crate::kits::kit("Round Tower") {
        let c = at(57, 0, 8);
        let gy = trace::ground_at(w, (c.x as f32 + 0.5) * VOXEL, (c.z as f32 + 0.5) * VOXEL, (a.y as f32 + 12.0) * VOXEL);
        let cv = IVec3::new(c.x, (gy / VOXEL).floor() as i32 + 1, c.z);
        let ed = kit.paste_grounded(w, cv, 0, false);
        let hit = ed.iter().map(|(p, _)| *p).find(|p| w.solid(*p) && crate::voxel::family(w.get(*p).mat) != crate::voxel::Family::Terrain);
        if let Some(hit) = hit {
            out.extend(super::dress::dress(w, hit, super::dress::Style::Royal, 31, 0.0));
        }
    }
    let tower_room = m(at(35, 4, 5));
    let tower_top = m(at(35, 30, 5));
    (out, [door_ground, hall, tower_room, tower_top], front)
}

/// Kit gallery for QA and browsing: every piece laid out on a plaza by mode. Runs in the
/// front row, floor pieces in three rows, small towers carrying the wall-top and corner
/// pieces, a loggia for hanging and ceiling pieces, a back wall with one opening per
/// opening piece (wall pieces above them), an end wall for the full-height wall pieces.
pub fn gallery(w: &mut VWorld, site: Vec3) -> (Vec<Piece>, Vec3) {
    use super::{Def, Mode, DEFS};
    // tall box: the grounded paste cuts the terrain inside it, so a hilly site comes out flat
    let mut b = Blueprint::new("Kit Gallery", v(120, 34, 46), false);
    b.fill(v(0, 0, 0), v(119, 0, 45), LIME);
    b.fill(v(0, 1, 42), v(119, 11, 43), CASTLE);
    b.fill(v(0, 1, 2), v(1, 11, 41), CASTLE);
    // little towers for the top and corner pieces (6 x 6 voxels, 5 m tall)
    let towers = 9;
    for k in 0..towers {
        let x0 = 6 + k * 12;
        b.fill(v(x0, 1, 31), v(x0 + 5, 10, 36), CASTLE);
    }
    // loggia: a roofed room for vaults, beams and hanging pieces (closed on three sides)
    b.fill(v(109, 1, 29), v(119, 9, 29), CASTLE);
    b.fill(v(119, 1, 29), v(119, 9, 40), CASTLE);
    b.fill(v(109, 10, 29), v(119, 10, 40), CASTLE);
    // openings in the back wall: doors and windows alternating by piece kind
    let openings: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Opening).collect();
    let is_door = |n: &str| matches!(n, "Pointed Arch" | "Gothic Portal" | "Round Arch" | "Door Surround" | "Wooden Door" | "Great Double Door" | "Portcullis" | "Boarded Up" | "Fog Gate");
    for (k, d) in openings.iter().enumerate() {
        let x0 = 4 + k as i32 * 7;
        if is_door(d.name) {
            let wd = if d.name == "Great Double Door" || d.name == "Portcullis" { 5 } else { 4 };
            b.clear(v(x0, 1, 42), v(x0 + wd - 1, 6, 43));
        } else if d.name == "Arrow Loop" {
            b.clear(v(x0 + 1, 3, 42), v(x0 + 1, 7, 43));
        } else {
            b.clear(v(x0, 3, 42), v(x0 + 2, 7, 43));
        }
    }
    let center = IVec3::new((site.x / VOXEL) as i32, (site.y / VOXEL) as i32, (site.z / VOXEL) as i32);
    let a = b.grounded_anchor(w, center, 0);
    b.paste_grounded(w, center, 0, false);
    let at = |x: i32, y: i32, z: i32| a + v(x, y, z);
    let m = |p: IVec3| (p.as_vec3() + Vec3::splat(0.5)) * VOXEL;
    let floor_y = (a.y + 1) as f32 * VOXEL;
    let pm = |x: f32, z: f32| Vec3::new((a.x as f32 + x) * VOXEL, floor_y, (a.z as f32 + z) * VOXEL);
    let mut out: Vec<Piece> = Vec::new();
    // runs: 4 m each along the front row
    let runs: Vec<&Def> = DEFS.iter().filter(|d| matches!(d.mode, Mode::Ground | Mode::Line | Mode::Level | Mode::Deck)).collect();
    for (k, d) in runs.iter().enumerate() {
        let (row, col) = (k / 13, k % 13);
        if row > 1 {
            break;
        }
        let x = 4.0 + col as f32 * 8.0;
        let z = 2.5 + row as f32 * 4.0;
        let mut p = piece(d.name);
        let (s, e) = (pm(x, z), pm(x + 7.0, z));
        p.pts = match d.mode {
            Mode::Ground => super::ground_pts(w, s, e, d.spacing),
            Mode::Deck => vec![s + Vec3::Y * 1.2, e + Vec3::Y * 1.2, s, (s + e) * 0.5, e],
            _ => vec![s, e],
        };
        out.push(p);
    }
    // floor pieces in three rows
    let floors: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Floor).collect();
    for (k, d) in floors.iter().enumerate() {
        let (row, col) = (k / 19, k % 19);
        if row > 3 {
            break;
        }
        let mut p = piece(d.name);
        p.pts = vec![pm(5.0 + col as f32 * 6.0 + if row % 2 == 1 { 3.0 } else { 0.0 }, 11.0 + row as f32 * 5.0)];
        p.yaw = std::f32::consts::PI;
        p.h = 4.5;
        out.push(p);
    }
    // tower tops and corners
    let tops: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Top).collect();
    let corners: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Corner).collect();
    for k in 0..towers {
        let x0 = 6 + k * 12;
        if let Some(d) = tops.get(k as usize) {
            if let Some(r) = trace::top_outline(w, at(x0 + 2, 10, 33), m(at(x0 + 2, 10, 31)), 2000) {
                let mut p = piece(d.name);
                p.pts = r.pts;
                p.closed = r.closed;
                if d.name == "Spire" || d.name == "Conical Roof" {
                    p.w = 0.0;
                }
                out.push(p);
            }
        }
        if let Some(d) = corners.get(k as usize) {
            if let Some((bb, tt, na, nb)) = trace::outside_corner(w, at(x0, 5, 31), v(0, 0, -1)) {
                let mut p = piece(d.name);
                p.pts = vec![bb, tt];
                p.nrm = na;
                p.dir = nb;
                out.push(p);
            }
        }
    }
    // openings: fitted by the opening trace from the wall beside each
    for (k, d) in openings.iter().enumerate() {
        let x0 = 4 + k as i32 * 7;
        let aim = m(at(x0 + 1, 3, 42)) - Vec3::Z * (VOXEL * 0.5);
        let hit = at(x0 - 1, 3, 42);
        if let Some((lo, hi, u, t)) = trace::opening(w, hit, v(0, 0, -1), aim) {
            let mut p = piece(d.name);
            p.pts = vec![lo, hi];
            p.nrm = Vec3::NEG_Z;
            p.dir = u;
            p.w = t;
            out.push(p);
        }
    }
    // wall pieces above the openings on the back wall; full-height ones on the end wall
    let walls: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Wall && !d.auto_h).collect();
    for (k, d) in walls.iter().enumerate() {
        let mut p = piece(d.name);
        p.pts = vec![m(at(6 + k as i32 * 7, 9, 42)) - Vec3::Z * (VOXEL * 0.5)];
        p.nrm = Vec3::NEG_Z;
        if d.name == "Rose Window" {
            p.scale = 0.55;
            p.pts[0] += Vec3::Y * 0.6;
        }
        out.push(p);
    }
    let tall: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Wall && d.auto_h).collect();
    for (k, d) in tall.iter().enumerate() {
        let face = m(at(1, 3, 5 + k as i32 * 5)) + Vec3::X * (VOXEL * 0.5);
        let mut p = piece(d.name);
        p.pts = vec![Vec3::new(face.x, floor_y, face.z), Vec3::new(face.x, (a.y + 12) as f32 * VOXEL, face.z)];
        p.nrm = Vec3::X;
        out.push(p);
    }
    // the loggia: one room piece and the hanging pieces under its roof
    if let Some((lo, hi, floor)) = trace::ceiling_room(w, at(114, 10, 34), 3000) {
        let mut p = piece("Coffered Ceiling");
        p.pts = vec![lo, hi];
        p.h = lo.y - floor;
        out.push(p);
        let hangs: Vec<&Def> = DEFS.iter().filter(|d| d.mode == Mode::Hang).collect();
        for (k, d) in hangs.iter().enumerate() {
            let mut p = piece(d.name);
            p.pts = vec![Vec3::new(lo.x + 0.9 + (k % 4) as f32 * 1.2, lo.y - 0.25, lo.z + 1.2 + (k / 4) as f32 * 2.6)];
            p.h = lo.y - floor;
            out.push(p);
        }
    }
    (out, pm(0.0, 0.0))
}

/// Dressing for the demo crypt corridor (a -> b, metres): chains and lanterns hung from the
/// vault, candles along the walls, a tomb at the far end.
pub fn crypt_dressing(w: &VWorld, a: Vec3, b: Vec3) -> Vec<Piece> {
    let mut out = Vec::new();
    let d = (b - a).normalize_or(Vec3::Z);
    let side = Vec3::new(-d.z, 0.0, d.x).normalize_or(Vec3::X);
    let vox = |p: Vec3| IVec3::new((p.x / VOXEL).floor() as i32, (p.y / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32);
    let n = (((b - a).length() / 3.0) as usize).max(2);
    for i in 1..n {
        let c = a.lerp(b, i as f32 / n as f32);
        if w.solid(vox(c)) {
            continue;
        }
        let floor = trace::floor_row(w, vox(c)) as f32 * VOXEL;
        if let Some(ceil) = trace::ceiling_above(w, Vec3::new(c.x, floor + 0.3, c.z), 6.0) {
            let mut h = piece(if i % 2 == 0 { "Hanging Chains" } else { "Hanging Lantern" });
            h.pts = vec![Vec3::new(c.x, ceil, c.z)];
            h.h = ceil - floor;
            h.seed = 70 + i as u32;
            out.push(h);
        }
        let sgn = if i % 2 == 0 { 1.0 } else { -1.0 };
        let cp = c + side * (sgn * 1.0);
        if !w.solid(vox(Vec3::new(cp.x, floor + 0.3, cp.z))) {
            let mut cn = piece("Candles");
            cn.pts = vec![Vec3::new(cp.x, floor, cp.z)];
            cn.seed = 90 + i as u32;
            out.push(cn);
        }
    }
    // roots pushing through the vault near the mouth
    for t in [0.2f32, 0.55] {
        let c = a.lerp(b, t);
        let floor = trace::floor_row(w, vox(c)) as f32 * VOXEL;
        if let Some(ceil) = trace::ceiling_above(w, Vec3::new(c.x, floor + 0.3, c.z), 6.0) {
            let mut r = piece("Hanging Roots");
            r.pts = vec![Vec3::new(c.x, ceil, c.z) + side * 0.6];
            r.h = ceil - floor;
            r.seed = (t * 100.0) as u32 + 5;
            out.push(r);
        }
    }
    let end = b - d * 1.2;
    if !w.solid(vox(end)) {
        let floor = trace::floor_row(w, vox(end)) as f32 * VOXEL;
        let mut t = piece("Sarcophagus");
        t.pts = vec![Vec3::new(end.x, floor, end.z)];
        t.yaw = d.x.atan2(d.z);
        t.ruin = 0.6;
        out.push(t);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_places_every_kind() {
        let mut w = VWorld::default();
        let ground = crate::voxel::Vox { mat: crate::voxel::mats_of(crate::voxel::Family::Terrain)[0], den: 255 };
        for x in -10..140 {
            for z in -10..60 {
                w.set(IVec3::new(x, 0, z), ground);
            }
        }
        let (ps, _) = gallery(&mut w, Vec3::new(30.0, 0.5, 10.0));
        let mut by: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for p in &ps {
            *by.entry(format!("{:?}", p.def().mode)).or_default() += 1;
        }
        eprintln!("gallery {} pieces: {by:?}", ps.len());
        assert!(ps.len() > 110);
    }

    #[test]
    fn chapter_house_traces_work() {
        let mut w = VWorld::default();
        let bp = chapter_house();
        bp.paste(&mut w, IVec3::new(0, 0, 0), 0, false);
        let crown = trace::trim_run(&w, v(35, 10, 10), v(0, 0, -1), TrimAt::Ceiling, 0.0, 400);
        let wains = trace::trim_run(&w, v(35, 2, 10), v(0, 0, -1), TrimAt::Floor, 0.0, 400);
        let room = trace::ceiling_room(&w, v(35, 12, 5), 6000);
        eprintln!("crown {:?}", crown.as_ref().map(|r| (r.pts.len(), r.closed)));
        eprintln!("wainscot {:?}", wains.as_ref().map(|r| (r.pts.len(), r.closed, r.pts.clone())));
        eprintln!("room {:?}", room);
        assert!(crown.is_some());
    }
}
