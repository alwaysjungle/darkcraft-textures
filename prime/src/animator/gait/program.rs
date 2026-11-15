//! gait/program.rs: the gait PROGRAM. Every input (video, frames, GIF, sheet, text) becomes one of these; the
//! compiler makes every frame from it. Limbs carry phase, duty, clearance, step length and plant style; the body
//! carries COM model, bob, sway, trunk, arms, head, a Fourier style residual (K <= 3 on 8 DOFs), persona, the
//! observability labels, the source digest and the fold facts.
use serde_json::{json, Map, Value};

pub const STYLE_DOFS: [&str; 8] = ["root_y", "root_x", "trunk_pitch", "trunk_roll", "pelvis_yaw", "arm_swing", "knee_flex", "head_pitch"];

#[derive(Clone, Debug)]
pub struct Limb { pub name: String, pub role: String, pub phase: f64, pub duty: f64, pub clearance_h: f64, pub step_len_h: f64,
    pub plant: String, pub fore_h: f64, pub side_h: f64, pub pole_h: f64, pub drop_h: f64 }

#[derive(Clone, Debug)]
pub struct Program {
    pub name: String, pub period_s: f64, pub speed_h_per_s: f64, pub height_m: f64,
    pub legs: Vec<Limb>, pub arms: Vec<Limb>,
    pub com_model: String, pub bob_h: f64, pub bob_phase: f64, pub bob_freq: f64, pub sway_h: f64,
    pub lean_deg: f64, pub roll_deg: f64, pub twist_deg: f64, pub arm_swing_deg: f64, pub arm_hold_deg: f64, pub elbow_deg: f64, pub head_stab: f64,
    pub limp: f64, pub limp_limb: usize, pub rot: f64,
    pub body_kind: String, pub body_len_h: f64, pub body_thick_h: f64, pub hip_h: f64, pub head_r_h: f64, pub torso_r_h: f64, pub girth: f64,
    pub style: Vec<[f64; 6]>,
    /// weak-perspective camera of the input: yaw, pitch (rad), scale, dx, dy (h)
    pub cam: [f64; 5],
    pub observed: Map<String, Value>, pub source: Value, pub fold: Value, pub persona: String,
}

pub fn limb(name: &str, role: &str, phase: f64, duty: f64, fore: f64, side: f64) -> Limb {
    Limb { name: name.into(), role: role.into(), phase, duty, clearance_h: if role == "leg" { 0.06 } else { 0.0 }, step_len_h: 0.0,
           plant: "heel".into(), fore_h: fore, side_h: side, pole_h: 0.0, drop_h: 0.0 }
}

impl Program {
    pub fn biped(name: &str) -> Program {
        Program {
            name: name.into(), period_s: 1.1, speed_h_per_s: 0.7, height_m: 1.8,
            legs: vec![limb("L", "leg", 0.0, 0.62, 0.0, 0.09), limb("R", "leg", 0.5, 0.62, 0.0, -0.09)],
            arms: vec![limb("La", "arm", 0.5, 0.0, 0.0, 0.17), limb("Ra", "arm", 0.0, 0.0, 0.0, -0.17)],
            com_model: "lipm".into(), bob_h: 0.025, bob_phase: 0.0, bob_freq: 2.0, sway_h: 0.02,
            lean_deg: 3.0, roll_deg: 2.0, twist_deg: 6.0, arm_swing_deg: 20.0, arm_hold_deg: 0.0, elbow_deg: 15.0, head_stab: 0.7,
            limp: 0.0, limp_limb: 0, rot: 0.0,
            body_kind: "biped".into(), body_len_h: 0.0, body_thick_h: 0.0, hip_h: 0.5, head_r_h: 0.065, torso_r_h: 0.11, girth: 1.0,
            style: vec![[0.0; 6]; 8], cam: [0.0, 0.0, 1.0, 0.0, 0.0],
            observed: Map::new(), source: Value::Null, fold: Value::Null, persona: "neutral".into(),
        }
    }
    pub fn gait(&self) -> &'static str {
        let d = self.legs.iter().map(|l| l.duty).sum::<f64>() / self.legs.len().max(1) as f64;
        if d >= 0.5 { "walk" } else { "run" }
    }
    pub fn style_at(&self, dof: usize, phi: f64) -> f64 {
        let tau = std::f64::consts::TAU;
        let c = &self.style[dof];
        (0..3).map(|k| c[2 * k] * (tau * (k + 1) as f64 * phi).cos() + c[2 * k + 1] * (tau * (k + 1) as f64 * phi).sin()).sum()
    }
    pub fn to_json(&self) -> Value {
        let lj = |l: &Limb| json!({"name": l.name, "role": l.role, "phase": l.phase, "duty": l.duty, "clearance_h": l.clearance_h,
            "step_len_h": l.step_len_h, "plant": l.plant, "fore_h": l.fore_h, "side_h": l.side_h, "pole_h": l.pole_h, "drop_h": l.drop_h});
        json!({"format": "gait.program/1", "name": self.name, "period_s": self.period_s, "speed_h_per_s": self.speed_h_per_s,
            "height_m": self.height_m, "speed_m_s": self.speed_h_per_s * self.height_m, "gait": self.gait(),
            "limbs": self.legs.iter().chain(self.arms.iter()).map(lj).collect::<Vec<_>>(),
            "com": {"model": self.com_model, "bob_h": self.bob_h, "bob_phase": self.bob_phase, "bob_freq": self.bob_freq, "sway_h": self.sway_h},
            "trunk": {"lean_deg": self.lean_deg, "roll_deg": self.roll_deg, "twist_deg": self.twist_deg},
            "arms": {"swing_deg": self.arm_swing_deg, "hold_deg": self.arm_hold_deg, "elbow_deg": self.elbow_deg},
            "head": {"stab": self.head_stab},
            "persona": {"name": self.persona, "limp": self.limp, "limp_limb": self.limp_limb, "rot": self.rot},
            "body": {"kind": self.body_kind, "len_h": self.body_len_h, "thick_h": self.body_thick_h, "hip_h": self.hip_h,
                     "head_r_h": self.head_r_h, "torso_r_h": self.torso_r_h, "girth": self.girth},
            "style": {"fourier_k": 3, "dofs": STYLE_DOFS.iter().zip(&self.style).map(|(n, c)| json!({"dof": n, "ab": c.to_vec()})).collect::<Vec<_>>()},
            "camera": {"yaw": self.cam[0], "pitch": self.cam[1], "scale": self.cam[2], "dx_h": self.cam[3], "dy_h": self.cam[4]},
            "observed": self.observed, "source": self.source, "fold": self.fold})
    }
    pub fn from_json(v: &Value) -> Program {
        let mut p = Program::biped(v["name"].as_str().unwrap_or("program"));
        let f = |o: &Value, k: &str, d: f64| o[k].as_f64().unwrap_or(d);
        p.period_s = f(v, "period_s", p.period_s);
        p.height_m = f(v, "height_m", p.height_m);
        p.speed_h_per_s = v["speed_m_s"].as_f64().map(|s| s / p.height_m).unwrap_or(f(v, "speed_h_per_s", p.speed_h_per_s));
        if let Some(ls) = v["limbs"].as_array() {
            let all: Vec<Limb> = ls.iter().map(|l| Limb {
                name: l["name"].as_str().unwrap_or("limb").into(), role: l["role"].as_str().unwrap_or("leg").into(),
                phase: f(l, "phase", 0.0), duty: f(l, "duty", 0.6), clearance_h: f(l, "clearance_h", 0.06), step_len_h: f(l, "step_len_h", 0.0),
                plant: l["plant"].as_str().unwrap_or("heel").into(), fore_h: f(l, "fore_h", 0.0), side_h: f(l, "side_h", 0.0),
                pole_h: f(l, "pole_h", 0.0), drop_h: f(l, "drop_h", 0.0) }).collect();
            p.legs = all.iter().filter(|l| l.role == "leg").cloned().collect();
            p.arms = all.iter().filter(|l| l.role == "arm").cloned().collect();
        }
        let c = &v["com"];
        p.com_model = c["model"].as_str().unwrap_or(&p.com_model).to_string();
        p.bob_h = f(c, "bob_h", p.bob_h); p.bob_phase = f(c, "bob_phase", p.bob_phase); p.bob_freq = f(c, "bob_freq", p.bob_freq); p.sway_h = f(c, "sway_h", p.sway_h);
        let t = &v["trunk"];
        p.lean_deg = f(t, "lean_deg", p.lean_deg); p.roll_deg = f(t, "roll_deg", p.roll_deg); p.twist_deg = f(t, "twist_deg", p.twist_deg);
        p.arm_swing_deg = f(&v["arms"], "swing_deg", p.arm_swing_deg); p.elbow_deg = f(&v["arms"], "elbow_deg", p.elbow_deg); p.arm_hold_deg = f(&v["arms"], "hold_deg", 0.0);
        p.head_stab = f(&v["head"], "stab", p.head_stab);
        let pe = &v["persona"];
        p.persona = pe["name"].as_str().unwrap_or("neutral").into();
        p.limp = f(pe, "limp", 0.0); p.limp_limb = pe["limp_limb"].as_u64().unwrap_or(0) as usize; p.rot = f(pe, "rot", 0.0);
        let b = &v["body"];
        p.body_kind = b["kind"].as_str().unwrap_or("biped").into();
        p.body_len_h = f(b, "len_h", 0.0); p.body_thick_h = f(b, "thick_h", 0.0); p.hip_h = f(b, "hip_h", p.hip_h);
        p.head_r_h = f(b, "head_r_h", p.head_r_h); p.torso_r_h = f(b, "torso_r_h", p.torso_r_h); p.girth = f(b, "girth", 1.0);
        if let Some(d) = v["style"]["dofs"].as_array() {
            for (i, e) in d.iter().enumerate().take(8) { if let Some(ab) = e["ab"].as_array() { for k in 0..6 { p.style[i][k] = ab.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0); } } }
        }
        let cm = &v["camera"];
        p.cam = [f(cm, "yaw", 0.0), f(cm, "pitch", 0.0), f(cm, "scale", 1.0), f(cm, "dx_h", 0.0), f(cm, "dy_h", 0.0)];
        if let Some(o) = v["observed"].as_object() { p.observed = o.clone(); }
        p.source = v["source"].clone();
        p.fold = v["fold"].clone();
        p
    }
}
