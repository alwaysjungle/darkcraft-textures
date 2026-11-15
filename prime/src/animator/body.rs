//! The mannequin: 16 rigid segments plus the weapon. Masses are de Leva / Winter fractions of the body mass,
//! lengths are fractions of the height, inertias are boxes, the look is capsules (no art model). Proportions are
//! parameters, so a giant or a hunched husk is the same code. In the rest pose every segment has the identity
//! rotation: standing, arms down, facing +Z, the character's right side at -X.
use super::math::*;
use super::xpbd::Touch;

pub const PELVIS: usize = 0;
pub const CHEST: usize = 2;
pub const HEAD: usize = 3;
pub const HAND_R: usize = 6;
pub const HAND_L: usize = 9;
pub const FOOT_R: usize = 12;
pub const FOOT_L: usize = 15;
pub const WEAPON: usize = 16;

#[derive(Clone, Debug)]
pub struct BodyParams {
    pub height: f64,
    pub mass: f64,
    pub strength: f64,
    pub shoulders: f64,
}

#[derive(Clone, Debug)]
pub struct WeaponParams {
    pub kind: String,
    pub mass: f64,
    pub len: f64,
    pub hands: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum Limit {
    /// swing-twist: `max` bounds the whole rotation from `center`, `twist` the turn about the bone (local Y)
    Ball { center: Q, max: f64, twist: f64 },
    Hinge { axis: V3, lo: f64, hi: f64 },
    Weld,
}

impl Limit {
    /// the nearest allowed relative rotation
    pub fn project(&self, q: Q) -> Q {
        let q = if q.w < 0.0 { -q } else { q };
        match *self {
            Limit::Weld => q,
            Limit::Hinge { axis, lo, hi } => Q::axis_angle(axis, (2.0 * q.v().dot(axis).atan2(q.w)).clamp(lo, hi)),
            Limit::Ball { center, max, twist } => {
                let mut rq = center.conj() * q;
                if rq.w < 0.0 {
                    rq = -rq;
                }
                // the whole rotation first: bounding it keeps the twist below well defined. A rotation near 180 deg has
                // no stable twist (w and y both ~0): extracting one there flipped the clamp from +twist to -twist in
                // one substep, the free-arm pop of AN-A3 (shoulder.L 110-140 deg in a frame)
                let r = rq.log();
                let l = r.len();
                if l > max {
                    rq = Q::exp(r * (max / l)).norm();
                    if rq.w < 0.0 {
                        rq = -rq;
                    }
                }
                // then the twist about the bone: a limb spins on its long axis only as far as the joint lets it
                let tn = (rq.w * rq.w + rq.y * rq.y).sqrt();
                let tw = 2.0 * rq.y.atan2(rq.w);
                if tn > 0.3 && tw.abs() > twist {
                    let t = Q::axis_angle(V3::Y, tw);
                    rq = (rq * t.conj() * Q::axis_angle(V3::Y, tw.clamp(-twist, twist))).norm();
                }
                (center * rq).norm()
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Spine,
    Neck,
    Shoulder,
    Elbow,
    Wrist,
    Hip,
    Knee,
    Ankle,
    Grip,
}

impl Group {
    /// tracking bandwidth (rad/s): how fast this joint chases its key pose with its own load on it
    fn omega(self) -> f64 {
        match self {
            Group::Spine => 34.0,
            Group::Neck => 70.0,
            Group::Shoulder => 15.0,
            Group::Elbow => 17.0,
            Group::Wrist => 20.0,
            Group::Hip | Group::Knee | Group::Ankle => 30.0,
            Group::Grip => 45.0,
        }
    }
    pub fn leg(self) -> bool {
        matches!(self, Group::Hip | Group::Knee | Group::Ankle)
    }
    pub fn arm(self) -> bool {
        matches!(self, Group::Shoulder | Group::Elbow | Group::Wrist)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cap {
    pub a: V3,
    pub b: V3,
    pub r: f64,
    pub col: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub name: &'static str,
    pub mass: f64,
    pub inertia: V3,
    /// rest-pose world centre of mass
    pub rest: V3,
    pub caps: Vec<Cap>,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub name: &'static str,
    pub parent: usize,
    pub child: usize,
    pub ap: V3,
    pub ac: V3,
    pub limit: Limit,
    pub group: Group,
    /// drive stiffness (N m/rad), strength limit (N m), bandwidth (rad/s)
    pub k: f64,
    pub tau: f64,
    pub omega: f64,
    /// the damper's strength (N m): tissue viscosity, not muscle, so rot and limp never lower it
    pub dtau: f64,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub h: f64,
    pub mass_total: f64,
    pub segs: Vec<Seg>,
    /// joint j drives body j + 1
    pub joints: Vec<Joint>,
    pub touches: Vec<Touch>,
    /// [right, left] foot bodies and their sole centres (body local)
    pub foot: [usize; 2],
    pub sole: [V3; 2],
    /// weapon-local points: tip, right-hand grip, left-hand grip (two hands)
    pub tip: V3,
    pub grip_r: V3,
    pub grip_l: Option<V3>,
    pub tip_from_grip: f64,
    /// the weapon's rotation in the right hand
    pub weld: Q,
    pub two_hand: bool,
    pub weapon_kind: String,
    /// whole-body inertia about the feet, for the balance assist
    pub balance_i: f64,
}

const TORSO: [u8; 3] = [150, 152, 160];
const SKIN: [u8; 3] = [196, 186, 172];
const RIGHT: [u8; 3] = [196, 120, 84];
const LEFT: [u8; 3] = [86, 128, 192];
const BLADE: [u8; 3] = [214, 218, 226];
const HILT: [u8; 3] = [128, 96, 60];

fn boxi(m: f64, d: V3) -> V3 {
    v3(m * (d.y * d.y + d.z * d.z) / 12.0, m * (d.x * d.x + d.z * d.z) / 12.0, m * (d.x * d.x + d.y * d.y) / 12.0)
}

fn seg(name: &'static str, mass: f64, rest: V3, dims: V3, caps: &[(V3, V3, f64, [u8; 3])]) -> Seg {
    Seg {
        name,
        mass,
        inertia: boxi(mass, dims),
        rest,
        caps: caps.iter().map(|&(a, b, r, col)| Cap { a: a - rest, b: b - rest, r, col }).collect(),
    }
}

pub fn mannequin(bp: &BodyParams, wp: &WeaponParams) -> Model {
    let h = bp.height;
    let mb = bp.mass;
    let (hip_y, lum_y, t12_y, neck_y, sh_y) = (0.53 * h, 0.60 * h, 0.70 * h, 0.82 * h, 0.81 * h);
    let (sh_x, hip_x) = (0.105 * h * bp.shoulders, 0.05 * h);
    let el_y = sh_y - 0.186 * h;
    let wr_y = el_y - 0.146 * h;
    let hand_y = wr_y - 0.054 * h;
    let (kn_y, an_y) = (0.285 * h, 0.039 * h);
    let p = |x: f64, y: f64, z: f64| v3(x, y, z);
    let mut segs = vec![
        seg("pelvis", 0.142 * mb, p(0.0, 0.565 * h, -0.005 * h), p(0.17, 0.07, 0.11) * h, &[(p(-0.055 * h, 0.56 * h, 0.0), p(0.055 * h, 0.56 * h, 0.0), 0.05 * h, TORSO)]),
        seg("abdomen", 0.139 * mb, p(0.0, 0.65 * h, 0.0), p(0.15, 0.1, 0.1) * h, &[(p(0.0, 0.615 * h, 0.0), p(0.0, 0.69 * h, 0.005 * h), 0.058 * h, TORSO)]),
        seg(
            "chest",
            0.216 * mb,
            p(0.0, 0.755 * h, 0.005 * h),
            p(0.18, 0.12, 0.11) * h,
            &[
                (p(0.0, 0.72 * h, 0.01 * h), p(0.0, 0.775 * h, 0.005 * h), 0.068 * h, TORSO),
                (p(-0.085 * h * bp.shoulders, 0.8 * h, 0.0), p(0.085 * h * bp.shoulders, 0.8 * h, 0.0), 0.035 * h, TORSO),
            ],
        ),
        seg(
            "head",
            0.081 * mb,
            p(0.0, 0.925 * h, 0.01 * h),
            p(0.09, 0.13, 0.11) * h,
            &[(p(0.0, 0.82 * h, 0.0), p(0.0, 0.875 * h, 0.005 * h), 0.026 * h, SKIN), (p(0.0, 0.925 * h, 0.014 * h), p(0.0, 0.94 * h, 0.01 * h), 0.058 * h, SKIN)],
        ),
    ];
    for s in [-1.0, 1.0] {
        let x = s * sh_x;
        let col = if s < 0.0 { RIGHT } else { LEFT };
        let (nu, nf, nh) = if s < 0.0 { ("upperarm.R", "forearm.R", "hand.R") } else { ("upperarm.L", "forearm.L", "hand.L") };
        segs.push(seg(nu, 0.028 * mb, p(x, (sh_y + el_y) * 0.5, 0.0), p(0.06, 0.186, 0.06) * h, &[(p(x, sh_y, 0.0), p(x, el_y, 0.0), 0.03 * h, col)]));
        segs.push(seg(nf, 0.016 * mb, p(x, (el_y + wr_y) * 0.5, 0.0), p(0.05, 0.146, 0.05) * h, &[(p(x, el_y, 0.0), p(x, wr_y, 0.0), 0.025 * h, col)]));
        segs.push(seg(nh, 0.006 * mb, p(x, hand_y, 0.0), p(0.05, 0.108, 0.03) * h, &[(p(x, wr_y, 0.0), p(x, hand_y - 0.03 * h, 0.0), 0.022 * h, SKIN)]));
    }
    for s in [-1.0, 1.0] {
        let x = s * hip_x;
        let col = if s < 0.0 { RIGHT } else { LEFT };
        let (nt, ns, nf) = if s < 0.0 { ("thigh.R", "shin.R", "foot.R") } else { ("thigh.L", "shin.L", "foot.L") };
        segs.push(seg(nt, 0.100 * mb, p(x, (hip_y + kn_y) * 0.5, 0.0), p(0.08, 0.245, 0.08) * h, &[(p(x, hip_y, 0.0), p(x, kn_y, 0.0), 0.042 * h, col)]));
        segs.push(seg(ns, 0.0465 * mb, p(x, (kn_y + an_y) * 0.5, 0.0), p(0.06, 0.246, 0.06) * h, &[(p(x, kn_y, 0.0), p(x, an_y, 0.0), 0.032 * h, col)]));
        segs.push(seg(
            nf,
            0.0145 * mb,
            p(x, 0.02 * h, 0.045 * h),
            p(0.055, 0.04, 0.152) * h,
            &[(p(x, 0.022 * h, -0.02 * h), p(x, 0.016 * h, 0.115 * h), 0.018 * h, col), (p(x, an_y, 0.0), p(x, 0.022 * h, -0.02 * h), 0.02 * h, col)],
        ));
    }
    // the weapon: local +Y runs pommel -> tip; s is the distance from the pommel
    let two = wp.hands >= 2;
    let l = wp.len;
    let grip_len = if two { 0.22 * l } else { 0.18 * l };
    let s_c = grip_len + if two { 0.28 } else { 0.15 } * (l - grip_len);
    let s_r = grip_len - 0.05;
    let s_l = (s_r - 0.13 * (l / 1.6).max(0.6)).max(0.04);
    let wy = |s: f64| v3(0.0, s - s_c, 0.0);
    let blade_r = if two { 0.028 } else { 0.02 };
    let guard = 0.1 + 0.04 * l;
    let weld = Q::axis_angle(V3::X, std::f64::consts::FRAC_PI_2);
    let i_perp = wp.mass * (l * l / 12.0 + (l * 0.5 - s_c).powi(2));
    let hand_r_rest = segs[HAND_R].rest;
    let weapon_rest = hand_r_rest - weld.rot(wy(s_r));
    segs.push(Seg {
        name: "weapon",
        mass: wp.mass,
        inertia: v3(i_perp, wp.mass * 0.002, i_perp),
        rest: weapon_rest,
        caps: vec![
            Cap { a: wy(0.0), b: wy(grip_len), r: 0.017, col: HILT },
            Cap { a: wy(0.0), b: wy(0.0), r: 0.028, col: HILT },
            Cap { a: wy(grip_len) + v3(-guard, 0.0, 0.0), b: wy(grip_len) + v3(guard, 0.0, 0.0), r: 0.018, col: HILT },
            Cap { a: wy(grip_len), b: wy(l - 0.03), r: blade_r, col: BLADE },
            Cap { a: wy(l - 0.03), b: wy(l - 0.005), r: blade_r * 0.5, col: BLADE },
        ],
    });
    // joints (world rest anchors); joint j drives body j + 1
    let mut joints = Vec::new();
    let mut add = |name: &'static str, parent: usize, child: usize, anchor: V3, limit: Limit, group: Group, segs: &Vec<Seg>| {
        joints.push(Joint { name, parent, child, ap: anchor - segs[parent].rest, ac: anchor - segs[child].rest, limit, group, k: 0.0, tau: 0.0, omega: group.omega(), dtau: 0.0 });
    };
    let ball = |max: f64| Limit::Ball { center: Q::ID, max, twist: max };
    add("lumbar", 0, 1, p(0.0, lum_y, 0.0), ball(0.6), Group::Spine, &segs);
    add("thorax", 1, 2, p(0.0, t12_y, 0.0), ball(0.5), Group::Spine, &segs);
    add("neck", 2, 3, p(0.0, neck_y, 0.0), ball(0.8), Group::Neck, &segs);
    for (k, s) in [-1.0f64, 1.0].iter().enumerate() {
        let b = 4 + 3 * k;
        let x = s * sh_x;
        let names = if k == 0 { ["shoulder.R", "elbow.R", "wrist.R"] } else { ["shoulder.L", "elbow.L", "wrist.L"] };
        add(names[0], CHEST, b, p(x, sh_y, 0.0), Limit::Ball { center: Q::axis_angle(V3::X, -1.2), max: 2.2, twist: 1.4 }, Group::Shoulder, &segs);
        add(names[1], b, b + 1, p(x, el_y, 0.0), Limit::Hinge { axis: -V3::X, lo: 0.0, hi: 2.5 }, Group::Elbow, &segs);
        add(names[2], b + 1, b + 2, p(x, wr_y, 0.0), ball(1.1), Group::Wrist, &segs);
    }
    for (k, s) in [-1.0f64, 1.0].iter().enumerate() {
        let b = 10 + 3 * k;
        let x = s * hip_x;
        let names = if k == 0 { ["hip.R", "knee.R", "ankle.R"] } else { ["hip.L", "knee.L", "ankle.L"] };
        add(names[0], PELVIS, b, p(x, hip_y, 0.0), Limit::Ball { center: Q::axis_angle(V3::X, -0.7), max: 1.4, twist: 0.8 }, Group::Hip, &segs);
        add(names[1], b, b + 1, p(x, kn_y, 0.0), Limit::Hinge { axis: V3::X, lo: 0.0, hi: 2.5 }, Group::Knee, &segs);
        add(names[2], b + 1, b + 2, p(x, an_y, 0.0), ball(0.7), Group::Ankle, &segs);
    }
    joints.push(Joint { name: "grip", parent: HAND_R, child: WEAPON, ap: V3::ZERO, ac: wy(s_r), limit: Limit::Weld, group: Group::Grip, k: 0.0, tau: 0.0, omega: Group::Grip.omega(), dtau: 0.0 });
    // drive stiffness from the load each joint carries: k = I_eff w^2, strength = k x 0.6 rad
    let mt = mb + wp.mass;
    let mut parent = vec![usize::MAX; segs.len()];
    for jt in &joints {
        parent[jt.child] = jt.parent;
    }
    let under = |b: usize, root: usize| {
        let mut c = b;
        loop {
            if c == root {
                return true;
            }
            if parent[c] == usize::MAX {
                return false;
            }
            c = parent[c];
        }
    };
    for jt in joints.iter_mut() {
        let anchor = segs[jt.parent].rest + jt.ap;
        let share = |s: &Seg| s.mass * (s.rest - anchor).dot(s.rest - anchor) + (s.inertia.x + s.inertia.y + s.inertia.z) / 3.0;
        let mut ieff: f64 = (0..segs.len()).filter(|&b| under(b, jt.child)).map(|b| share(&segs[b])).sum();
        if two && jt.group.arm() && under(HAND_L, jt.child) {
            ieff += 0.5 * share(&segs[WEAPON]);
        }
        if matches!(jt.group, Group::Hip | Group::Knee | Group::Ankle) {
            ieff = mt * (0.25 * h).powi(2);
        }
        // a floor, so light distal parts (a free hand, the head) carry muscle tone instead of flopping
        ieff = ieff.max(0.012 * mb * (0.1 * h).powi(2) * 10.0);
        jt.k = ieff * jt.omega * jt.omega * bp.strength;
        jt.tau = jt.k * 0.6;
        jt.dtau = jt.tau;
    }
    // ground contact spheres
    let mut touches = Vec::new();
    let mut tch = |body: usize, world: V3, r: f64, mu: f64, segs: &Vec<Seg>| touches.push(Touch { body, local: world - segs[body].rest, r, mu });
    tch(PELVIS, p(-0.055 * h, 0.56 * h, 0.0), 0.05 * h, 0.6, &segs);
    tch(PELVIS, p(0.055 * h, 0.56 * h, 0.0), 0.05 * h, 0.6, &segs);
    tch(HEAD, p(0.0, 0.925 * h, 0.014 * h), 0.058 * h, 0.6, &segs);
    for s in [-1.0, 1.0] {
        let (x, k) = (s * sh_x, if s < 0.0 { 0 } else { 3 });
        tch(5 + k, p(x, el_y, 0.0), 0.025 * h, 0.6, &segs);
        tch(6 + k, p(x, hand_y - 0.03 * h, 0.0), 0.022 * h, 0.6, &segs);
        let (x, k) = (s * hip_x, if s < 0.0 { 0 } else { 3 });
        tch(11 + k, p(x, kn_y, 0.0), 0.032 * h, 0.6, &segs);
        for (dx, z) in [(-0.025, -0.02), (0.025, -0.02), (-0.025, 0.115), (0.025, 0.115)] {
            tch(12 + k, p(x + dx * h, 0.008, z * h), 0.008, 1.2, &segs);
        }
    }
    for s in [0.0, grip_len, grip_len + 0.3 * (l - grip_len), grip_len + 0.65 * (l - grip_len), l - 0.01] {
        touches.push(Touch { body: WEAPON, local: wy(s), r: if s == 0.0 { 0.028 } else { blade_r }, mu: 1.0 });
    }
    let sole = |f: usize| v3(segs[f].rest.x, 0.0, 0.0475 * h) - segs[f].rest;
    Model {
        h,
        mass_total: mt,
        foot: [FOOT_R, FOOT_L],
        sole: [sole(FOOT_R), sole(FOOT_L)],
        tip: wy(l),
        grip_r: wy(s_r),
        grip_l: two.then(|| wy(s_l)),
        tip_from_grip: l - s_r,
        weld,
        two_hand: two,
        weapon_kind: wp.kind.clone(),
        balance_i: mt * (0.55 * h).powi(2),
        segs,
        joints,
        touches,
    }
}
