//! Intent engine (round AN-A2): a verb x a persona compiles to a move spec aimed THROUGH a victim stand-in, and a
//! whole enemy (`assets/animator/enemies/<id>.enemy.json`, or any path, or inline) batch-compiles into clips, one index
//! contact sheet and one check report (`animator.moveset`). `animator.selftest` proves the tool: a reckless undead
//! passes every intent check on every verb, and an arm-only poke is a "fishing" FAIL.
use super::body::Model;
use super::math::*;
use super::render;
use super::solve::*;
use serde_json::{Value, json};

fn num(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(|x| x.as_f64()).unwrap_or(d)
}

/// The persona from JSON (missing fields keep the defaults: aggression 0.5, the rest 0, tempo 1).
pub fn persona(v: Option<&Value>) -> Persona {
    let d = Persona::default();
    let Some(v) = v else { return d };
    Persona {
        aggression: num(v, "aggression", d.aggression).clamp(0.0, 1.0),
        recklessness: num(v, "recklessness", d.recklessness).clamp(0.0, 1.0),
        rot: num(v, "rot", d.rot).clamp(0.0, 1.0),
        dead_arm: v.get("dead_arm").and_then(|x| x.as_bool()).unwrap_or(false),
        limp: num(v, "limp", d.limp).clamp(0.0, 1.0),
        tempo: num(v, "tempo", d.tempo).clamp(0.5, 2.0),
    }
}

pub fn persona_json(p: &Persona) -> Value {
    json!({"aggression": p.aggression, "recklessness": p.recklessness, "rot": p.rot, "dead_arm": p.dead_arm, "limp": p.limp, "tempo": p.tempo})
}

/// The norms table: `{"norms": <name | path | object>}` on the call, else the built-in standard (solve::STANDARD).
/// A standard file keeps `entries: {key: {lo, hi, c, src}}` and `bar: {value, src}`; missing keys keep the defaults.
pub fn load_norms(p: &Value) -> Norms {
    let v = match p.get("norms") {
        // a bare name is a standard: "fromsoft" -> assets/animator/standard/fromsoft.json
        Some(Value::String(s)) => std::fs::read_to_string(super::repo(&if s.ends_with(".json") { s.clone() } else { format!("assets/animator/standard/{s}.json") })).ok().and_then(|r| serde_json::from_str::<Value>(&r).ok()),
        Some(o @ Value::Object(_)) => Some(o.clone()),
        _ => None,
    };
    v.map(|v| norms_from(&v)).unwrap_or_default()
}

pub fn norms_from(v: &Value) -> Norms {
    let mut n = Norms::default();
    let val = |x: &Value| x.as_f64().or_else(|| x.get("value").and_then(|y| y.as_f64()));
    if let Some(b) = v.get("bar").and_then(val) {
        n.bar = b;
    }
    if let Some(o) = v.get("entries").unwrap_or(v).as_object() {
        for (k, x) in o {
            if let (Some(lo), Some(hi)) = (x.get("lo").and_then(|y| y.as_f64()), x.get("hi").and_then(|y| y.as_f64())) {
                let c = x.get("c").and_then(|y| y.as_f64()).unwrap_or(0.5 * (lo + hi));
                n.t.insert(k.clone(), [lo, hi, c]);
            }
        }
    }
    n
}

pub fn norms_json(n: &Norms) -> Value {
    json!({"bar": n.bar, "entries": n.t.iter().map(|(k, b)| (k.clone(), json!({"lo": b[0], "hi": b[1], "c": b[2]}))).collect::<serde_json::Map<_, _>>()})
}

pub const VERBS: [&str; 8] = ["overhead_smash", "flail_combo", "lunge_grab", "delayed_swing", "diagonal_chop", "horizontal_sweep", "thrust", "jump_slam"];

/// A verb's compiled defaults: the entry's chain, reach and tempo when it gives none, and how hard the verb leans on
/// the persona's aggression and recklessness (x k, clamped 0..1). Seeded from the tuner's winners for the reckless
/// persona (AN-A3 selftest_ana3_1.json detail.best), so a compiled verb passes with no tuning.
pub struct VerbDefaults {
    pub chain: f64,
    pub reach: f64,
    pub tempo: f64,
    pub agg_k: f64,
    pub reck_k: f64,
    /// style exaggeration and commitment (0 = from the persona: 1 + 0.3 a, 0.7 + 0.6 a)
    pub exag: f64,
    pub commit: f64,
}

pub fn verb_defaults(verb: &str) -> VerbDefaults {
    let d = |chain, reach, tempo, agg_k, reck_k, exag, commit| VerbDefaults { chain, reach, tempo, agg_k, reck_k, exag, commit };
    // AN-A4: re-tuned against the class-keyed, continuous standard (72-solve tunes from the compiled verb,
    // st_a4_5.json); tempo here x the selftest persona's 0.95 = the winner's total tempo
    match verb {
        "overhead_smash" => d(1.314, 0.741, 1.0, 1.053, 1.045, 0.842, 1.344),
        // chain 0.004: the chain is ON (chain > 0) with the links firing together, as the tuner found
        "flail_combo" => d(0.004, 0.6, 0.905, 0.842, 1.0, 1.195, 0.786),
        "lunge_grab" => d(1.368, 1.502, 1.148, 0.981, 1.11, 1.009, 1.071),
        "delayed_swing" => d(1.066, 0.703, 1.0, 0.84, 1.11, 0.5, 1.014),
        _ => d(1.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0),
    }
}

/// The kinematic core's verb defaults: one chain lag on the standard's centre (1.5 frames a link), the victim at the
/// verb's natural reach, tempo on the class centre, the persona as given. Nothing tuned: Direction 4 asks compiled
/// defaults to reach the bar by construction.
pub fn verb_defaults_kine(verb: &str) -> VerbDefaults {
    let d = |reach| VerbDefaults { chain: 1.5, reach, tempo: 1.0, agg_k: 1.0, reck_k: 1.0, exag: 0.0, commit: 0.0 };
    match verb {
        "lunge_grab" => d(1.2),
        _ => d(0.85),
    }
}

/// the kinematic core's hold share: a short moving hold, the rest of the class wind-up is motion
pub const KINE_HOLD_SHARE: f64 = 0.2;

/// the share of a wind-up the compiled hold takes (the coil arrives, then stands still and loaded)
pub const HOLD_SHARE: f64 = 0.3;

/// The attack class a verb compiles to: the standard keys timing by it (ANIMATION_RULES.md:9-13), not by weapon.
pub fn verb_class(verb: &str) -> &'static str {
    match verb {
        "overhead_smash" | "lunge_grab" | "horizontal_sweep" | "jump_slam" => "heavy",
        "delayed_swing" => "delayed",
        "flail_combo" => "combo",
        _ => "quick",
    }
}

/// One verb entry of an enemy -> a move spec (the same JSON a moves/<name>.move.json holds, plus victim, chain,
/// persona and attack class). Every strike target is written relative to the victim; wind-ups and feet relative to
/// the attacker, who stands at the origin facing +Z with the victim at (0, 0, range). The beat frames are laid out
/// on the centres of the standard's bands for the verb's class (x tempo), so timing is the standard's by
/// construction and the tuner moves it only through tempo.
pub fn compile(enemy: &Value, entry: &Value, nm: &Norms) -> Result<Value, String> {
    let verb = entry.get("verb").and_then(|x| x.as_str()).ok_or("verb entry: give `verb`")?;
    let mut p = persona(enemy.get("persona"));
    let core = entry.get("core").or_else(|| enemy.get("core")).and_then(|x| x.as_str()).unwrap_or("kinematic").to_string();
    let kine = core != "physics";
    let dv = if kine { verb_defaults_kine(verb) } else { verb_defaults(verb) };
    p.aggression = (p.aggression * dv.agg_k).clamp(0.0, 1.0);
    p.recklessness = (p.recklessness * dv.reck_k).clamp(0.0, 1.0);
    let weapon = enemy.get("weapon").cloned().ok_or("enemy: give `weapon` {kind, mass_kg, len_m, hands}")?;
    let body = enemy.get("body").cloned().unwrap_or(json!("mannequin_h180"));
    let bp = enemy.get("body_params").cloned().unwrap_or(json!({}));
    let probe = super::parse_spec(&json!({"body": body, "body_params": bp, "weapon": weapon, "beats": [{"name": "idle", "frames": 1}]}), "probe")?;
    let (h, len) = (probe.body.height, probe.weapon.len);
    let great = grammar(&probe.weapon).class == "greatweapon";
    let class = entry.get("class").and_then(|x| x.as_str()).unwrap_or(verb_class(verb)).to_string();
    let cen = |k: &str| nm.of(k, &class)[2];
    let a = p.aggression;
    let tempo = p.tempo * num(entry, "tempo", dv.tempo).clamp(0.5, 2.0);
    let reach = num(entry, "reach", dv.reach).clamp(0.6, 1.6);
    let chain = num(entry, "chain", dv.chain).clamp(0.0, 2.0);
    let sc = h / 1.8;
    // the kinematic core keeps tempo inside the class band (Direction 4: timing hits the standard by construction)
    let band_t = |k: &str| { let b = nm.of(k, &class); if kine && b[2] > 0.0 { tempo.clamp(b[0] / b[2], b[1] / b[2]) } else { tempo } };
    let (tw, tr) = (band_t("frames_windup"), band_t("frames_recovery"));
    let fr = |base: f64| (base * tw).round().max(1.0) as u32;
    let frr = |base: f64| (base * tr).round().max(1.0) as u32;
    let lead = (chain * CHAIN_LINKS).round();
    // a strike beat = the chain lead (the body fires first) + the weapon's own window, shorter when aggressive
    let act = |base: f64| ((base * (1.15 - 0.3 * a)).round().max(1.0) + lead) as u32;
    let (wtot, aw, rec) = (cen("frames_windup"), cen("frames_active"), cen("frames_recovery"));
    let hold = ((if kine { KINE_HOLD_SHARE } else { HOLD_SHARE }) * wtot).round().max(1.0);
    let rr = (0.36 * h + len) * reach;
    let step = (0.12 + 0.22 * a) * sc;
    let (hw, st) = if great { (0.095, 0.07) } else { (0.07, 0.04) };
    let f_r = [-hw * h, 0.0, -st * h + 0.045 * h];
    let f_l = [hw * h, 0.0, st * h + 0.045 * h];
    let fwd = |f: [f64; 3], dz: f64| json!([f[0], 0.0, f[2] + dz]);
    let head = VICTIM_HEAD;
    let bt = |n: &str, f: u32| json!({"name": n, "frames": f});
    // the recovery on the class's centre: follow-through, a stumble that catches the balance, the recover
    let tail = |v: &mut Vec<Value>| {
        let tot = frr(rec);
        let fo = (0.25 * rec * tr).round().max(1.0) as u32;
        let sb = (0.3 * rec * tr).round().max(1.0) as u32;
        v.push(bt("follow", fo));
        v.push(bt("stumble", sb));
        v.push(bt("recover", tot.saturating_sub(fo + sb).max(1)));
    };
    // the recovery is a stumble: the rear foot catches the balance the strike threw forward
    let catch = json!({"beat": "stumble", "foot_r": fwd(f_r, step + 0.12 * a * sc)});
    let (d, beats, tg) = match verb {
        "overhead_smash" => {
            let d = 0.3 + 0.5 * step + 0.95 * rr;
            let tip = v3(0.04, 1.08 * h, -0.05) + v3(0.0, 0.85 - 0.25 * a, -0.55 - 0.3 * a).norm() * len;
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold)), bt("strike", act(aw))];
            tail(&mut b);
            let t = vec![
                // a lower loop over the head than AN-A3's (the class wind-up is half as long: a shorter path keeps
                // the lift slow against the blow)
                json!({"beat": "windup", "weapon_via": [0.05, 1.05 * h + 0.45 * len, 0.12]}),
                json!({"beat": "hold", "weapon_tip": tip.arr()}),
                // through the head ...
                json!({"beat": "strike", "weapon_tip": [0.0, head - 0.05, d + 0.12], "foot_l": fwd(f_l, step)}),
                // ... into the ground at its feet
                json!({"beat": "follow", "weapon_tip": [0.0, 0.05, d - 0.1]}),
                catch,
            ];
            (d, b, t)
        }
        "flail_combo" => {
            let d = 0.3 + 0.85 * rr;
            let n = num(entry, "swings", (3.0 + (2.0 * a).round()).min(5.0)).clamp(3.0, 5.0) as usize;
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold))];
            let mut t = vec![json!({"beat": "windup", "weapon_via": [0.4 * sc, 1.1 * h, 0.3 * sc]}), json!({"beat": "hold", "weapon_tip": [0.45 * sc, 1.25 * h, -0.3 * sc]})];
            let link = if kine { (cen("frames_link") * (1.15 - 0.3 * a)).round().max(3.0) as u32 } else { act(cen("frames_link")) };
            for k in 0..n {
                let bn = format!("flail{}", k + 1);
                b.push(bt(&bn, link));
                // alternate through the victim: down-left through the head, up-right through the chest, and the last
                // one overhead into the ground at its feet; the feet stumble in, alternating
                let tip = if k + 1 == n {
                    json!([0.0, 0.08, d - 0.15])
                } else if k % 2 == 0 {
                    json!([-0.55 * sc, head - 0.6, d + 0.25])
                } else {
                    json!([0.6 * sc, 1.3 * sc + 0.35, d + 0.15])
                };
                let mut e = json!({"beat": bn, "weapon_tip": tip});
                let inch = step * 0.5 * (1 + k / 2) as f64;
                if k % 2 == 1 {
                    e["foot_l"] = fwd(f_l, inch);
                } else if k > 0 {
                    e["foot_r"] = fwd(f_r, inch);
                }
                t.push(e);
            }
            tail(&mut b);
            t.push(json!({"beat": "stumble", "foot_r": fwd(f_r, step * (0.5 * (1 + n / 2) as f64) + 0.12 * a * sc)}));
            (d, b, t)
        }
        "lunge_grab" => {
            let lunge = step * 1.6;
            let d = lunge + 0.25 * sc + 0.3 * h + 0.1;
            let throat = json!([0.0, head - 0.2, d - 0.08]);
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold)), bt("lunge", act(4.0)), bt("strike2", act(aw))];
            tail(&mut b);
            let t = vec![
                // the blade drawn back at the hip, the free hand reaching: the telegraph
                json!({"beat": "hold", "weapon_tip": [0.25 * sc, 1.1 * sc, -0.15 * sc + len], "weapon_dir": [0.0, 0.1, 1.0], "hand_l": [-0.2 * sc, 1.3 * sc, 0.35 * sc]}),
                // the lunge: a long step in, the free hand on the throat, the blade still cocked
                json!({"beat": "lunge", "weapon_tip": [0.25 * sc, 1.1 * sc, 0.8 * lunge - 0.65 * sc + len], "weapon_dir": [0.0, 0.05, 1.0], "hand_l": throat, "foot_l": fwd(f_l, lunge)}),
                // the thrust through the gut while it is held
                json!({"beat": "strike2", "weapon_tip": [0.0, 1.05 * sc, d + 0.3], "weapon_dir": [-0.1, 0.0, 1.0], "hand_l": throat}),
                json!({"beat": "follow", "weapon_tip": [0.0, 1.0 * sc, d + 0.4], "weapon_dir": [-0.1, -0.05, 1.0], "hand_l": throat}),
                json!({"beat": "stumble", "foot_r": fwd(f_r, lunge * 0.6 + 0.12 * a * sc)}),
            ];
            (d, b, t)
        }
        "delayed_swing" => {
            let d = 0.3 + 0.5 * step + 0.9 * rr;
            // the hitch: the wind-up stops part-way (at the class's delay_at of its motion), holds, then cocks fully
            let dl = cen("frames_delay");
            let pre = (cen("delay_at") * (wtot - dl)).round().max(1.0);
            let post = (wtot - dl - pre).max(1.0);
            let mut b = vec![bt("windup", fr(pre)), bt("delay", fr(dl)), bt("cock", fr(post)), bt("strike", act(aw))];
            tail(&mut b);
            let half = json!([0.45 * sc, 1.1 * h, 0.05 * sc]);
            let t = vec![
                // raised beside the shoulder, stopped there and staring while the victim waits ...
                json!({"beat": "windup", "weapon_tip": half}),
                json!({"beat": "delay", "weapon_tip": half}),
                // ... then cocked high over the right shoulder, far back
                json!({"beat": "cock", "weapon_tip": [0.5 * sc, 1.17 * h, -0.3 * sc - 0.15 * len]}),
                // the snap: diagonally down through the neck
                json!({"beat": "strike", "weapon_tip": [-0.2 * sc, head - 0.15, d + 0.1], "foot_l": fwd(f_l, step)}),
                json!({"beat": "follow", "weapon_tip": [-0.6 * sc, 0.45 * sc, d + 0.15]}),
                catch,
            ];
            (d, b, t)
        }
        "diagonal_chop" => {
            let d = 0.3 + 0.5 * step + 0.9 * rr;
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold)), bt("strike", act(aw))];
            tail(&mut b);
            let t = vec![
                // a short cock beside the right ear (a quick attack: the telegraph is small and fast)
                json!({"beat": "hold", "weapon_tip": [0.4 * sc, 1.12 * h, -0.05 * sc - 0.25 * len]}),
                // diagonally down through the neck and the far shoulder
                json!({"beat": "strike", "weapon_tip": [-0.15 * sc, head - 0.25, d + 0.1], "foot_l": fwd(f_l, step)}),
                json!({"beat": "follow", "weapon_tip": [-0.55 * sc, 0.5 * sc, d]}),
                catch,
            ];
            (d, b, t)
        }
        "horizontal_sweep" => {
            let d = 0.3 + 0.4 * step + 0.85 * rr;
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold)), bt("strike", act(aw))];
            tail(&mut b);
            let t = vec![
                // drawn far round to the right at chest height, the chest turned away: a wide, readable coil
                json!({"beat": "hold", "weapon_tip": [0.85 * sc, 1.25 * sc, -0.3 * sc]}),
                // flat through the victim's head and on round to the left
                json!({"beat": "strike", "weapon_tip": [-0.3 * sc, head - 0.1, d + 0.05], "foot_l": fwd(f_l, step)}),
                json!({"beat": "follow", "weapon_tip": [-0.95 * sc, 1.15 * sc, d - 0.45]}),
                catch,
            ];
            (d, b, t)
        }
        "thrust" => {
            let d = 0.3 + 0.6 * step + 0.85 * rr;
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold)), bt("strike", act(aw))];
            tail(&mut b);
            let t = vec![
                // drawn back at the hip, point on the victim
                json!({"beat": "hold", "weapon_tip": [0.2 * sc, 1.1 * sc, -0.1 * sc + 0.5 * len], "weapon_dir": [0.0, 0.05, 1.0]}),
                // through the chest with a long step in
                json!({"beat": "strike", "weapon_tip": [0.0, 1.3 * sc, d + 0.3], "weapon_dir": [0.0, 0.0, 1.0], "foot_l": fwd(f_l, 1.3 * step)}),
                json!({"beat": "follow", "weapon_tip": [0.0, 1.25 * sc, d + 0.45], "weapon_dir": [0.0, -0.05, 1.0]}),
                json!({"beat": "stumble", "foot_r": fwd(f_r, 1.3 * step + 0.12 * a * sc)}),
            ];
            (d, b, t)
        }
        "jump_slam" => {
            // a hop-step slam: the solver keeps a foot planted (no flight phase); the lead foot leaps in with the
            // blow and the rear foot lands after it
            let leap = 1.8 * step;
            let d = 0.3 + 0.5 * leap + 0.95 * rr;
            let tip = v3(0.04, 1.08 * h, -0.05) + v3(0.0, 0.85 - 0.25 * a, -0.55 - 0.3 * a).norm() * len;
            let mut b = vec![bt("windup", fr(wtot - hold)), bt("hold", fr(hold)), bt("strike", act(aw))];
            tail(&mut b);
            let t = vec![
                json!({"beat": "windup", "weapon_via": [0.05, 1.05 * h + 0.45 * len, 0.12]}),
                json!({"beat": "hold", "weapon_tip": tip.arr()}),
                json!({"beat": "strike", "weapon_tip": [0.0, head - 0.05, d + 0.12], "foot_l": fwd(f_l, leap)}),
                json!({"beat": "follow", "weapon_tip": [0.0, 0.05, d - 0.1], "foot_r": fwd(f_r, 0.8 * leap)}),
                json!({"beat": "stumble", "foot_r": fwd(f_r, leap + 0.12 * a * sc)}),
            ];
            (d, b, t)
        }
        _ => return Err(format!("unknown verb {verb}: {}", VERBS.join(" | "))),
    };
    // mirror: the same blow from the other side (x flipped, the feet swapped); the weapon stays in the right hand,
    // so this is the backhand twin of the verb, not a left-handed enemy
    let mirror = entry.get("mirror").and_then(|x| x.as_bool()).unwrap_or(false);
    let tg: Vec<Value> = if !mirror {
        tg
    } else {
        let flip = |v: &Value| -> Value {
            match v.as_array() {
                Some(a) if a.len() == 3 => json!([-a[0].as_f64().unwrap_or(0.0), a[1], a[2]]),
                _ => v.clone(),
            }
        };
        tg.into_iter()
            .map(|t| {
                let mut o = serde_json::Map::new();
                for (k, v) in t.as_object().cloned().unwrap_or_default() {
                    let k2 = match k.as_str() {
                        "foot_l" => "foot_r".to_string(),
                        "foot_r" => "foot_l".to_string(),
                        _ => k.clone(),
                    };
                    o.insert(k2, if k == "beat" { v } else { flip(&v) });
                }
                Value::Object(o)
            })
            .collect()
    };
    let names: Vec<Value> = beats.iter().map(|b| b["name"].clone()).collect();
    let name = match (entry.get("name").and_then(|x| x.as_str()), entry.get("suffix").and_then(|x| x.as_str())) {
        (Some(n), _) => n.to_string(),
        (None, Some(s)) => format!("{verb}_{s}"),
        _ if mirror => format!("{verb}_mirror"),
        _ => verb.to_string(),
    };
    Ok(json!({"name": name, "verb": verb, "class": class, "core": core, "body": body, "body_params": bp, "weapon": weapon, "persona": persona_json(&p),
        "victim": [0.0, 0.0, d], "chain": chain, "beats": beats, "targets": tg, "hitstop": cen("hitstop_frames").round().max(0.0) as u64,
        "stance": {"feet": if great { "wide" } else { "normal" }, "plant": names},
        "style": {"exaggeration": num(entry, "exaggeration", if dv.exag > 0.0 { dv.exag } else { 1.0 + 0.3 * a }), "commitment": num(entry, "commitment", if dv.commit > 0.0 { dv.commit } else { 0.7 + 0.6 * a })}}))
}

pub fn load_enemy(p: &Value) -> Result<Value, String> {
    match p.get("enemy") {
        Some(Value::String(s)) => {
            let path = if s.ends_with(".json") { super::repo(s) } else { super::repo(&format!("assets/animator/enemies/{s}.enemy.json")) };
            let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))
        }
        Some(v @ Value::Object(_)) => Ok(v.clone()),
        _ => Err("give `enemy` (an id in assets/animator/enemies, a .json path, or an inline object)".into()),
    }
}

pub struct Row {
    pub name: String,
    pub spec: Value,
    pub sol: Solved,
    pub ms: u64,
    /// the digest of a second solve (determinism), if asked
    pub again: Option<String>,
    /// the A/B candidates: [k, score, intent bar, FromSoft bar, j] (k 0 = the entry as written; the winner is the min j)
    pub cands: Vec<Value>,
}

/// The verb entries of an enemy, each variant expanded (a variant overrides fields of its verb entry).
fn entries(enemy: &Value) -> Vec<Value> {
    let list = enemy.get("verbs").and_then(|x| x.as_array()).cloned().unwrap_or_else(|| VERBS.iter().map(|v| json!({"verb": v})).collect());
    let mut out = Vec::new();
    for e in list {
        let vs = e.get("variants").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let mut base = e.clone();
        if let Some(o) = base.as_object_mut() {
            o.remove("variants");
        }
        out.push(base.clone());
        for v in vs {
            let mut m = base.clone();
            if let (Some(mo), Some(vo)) = (m.as_object_mut(), v.as_object()) {
                for (k, x) in vo {
                    mo.insert(k.clone(), x.clone());
                }
            }
            out.push(m);
        }
    }
    out
}

/// Compile and solve every verb (x variants) of an enemy; repeat >= 2 re-solves each clip to prove determinism.
/// `cands` >= 2 solves that many seeded variants of each entry (A/B) and keeps the best by the tuner's grade.
pub fn solve_enemy(enemy: &Value, repeat: u32, nm: &Norms, cands: usize) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for en in entries(enemy) {
        let mut best: Option<(f64, Value, Spec, Solved, u64)> = None;
        let mut runners = Vec::new();
        for k in 0..cands.max(1) {
            let e = if k == 0 { en.clone() } else { jitter(&en, k as u64) };
            let spec_v = compile(enemy, &e, nm)?;
            let spec = super::parse_spec(&spec_v, "verb")?;
            let t0 = std::time::Instant::now();
            let sol = run_with(&spec, nm);
            let ms = t0.elapsed().as_millis() as u64;
            let g = super::tune::grade(&sol);
            runners.push(json!([k, g.total, g.intent_bar, g.bar, (g.j * 10.0).round() / 10.0]));
            if best.as_ref().map(|b| g.j < b.0).unwrap_or(true) {
                best = Some((g.j, spec_v, spec, sol, ms));
            }
        }
        let Some((_, spec_v, spec, sol, ms)) = best else { continue };
        let again = (repeat >= 2).then(|| run_with(&spec, nm).digest);
        rows.push(Row { name: spec.name.clone(), spec: spec_v, sol, ms, again, cands: if cands > 1 { runners } else { Vec::new() } });
    }
    Ok(rows)
}

fn score_of(c: &Checks) -> f64 {
    c.numbers.iter().find(|x| x.0 == "intent_score").map(|x| x.1).unwrap_or(0.0)
}

fn fishing(c: &Checks) -> Vec<String> {
    c.fails.iter().filter(|f| f.starts_with("fishing")).cloned().collect()
}

/// `animator.moveset {enemy, out?, clips_out?, repeat?, videos?}`: the whole enemy -> clips, one index sheet, one report.
pub fn moveset(p: &Value) -> Result<Value, String> {
    let enemy = load_enemy(p)?;
    let id = enemy.get("id").and_then(|x| x.as_str()).unwrap_or("enemy").to_string();
    let out = super::repo(p.get("out").and_then(|x| x.as_str()).unwrap_or(&format!("scripts/out/animator/{id}")));
    let clips = p.get("clips_out").and_then(|x| x.as_str()).map(super::repo).unwrap_or_else(|| out.join("clips"));
    std::fs::create_dir_all(&clips).map_err(|e| format!("{}: {e}", clips.display()))?;
    let repeat = p.get("repeat").and_then(|x| x.as_u64()).unwrap_or(2) as u32;
    let videos = p.get("videos").and_then(|x| x.as_bool()).unwrap_or(false);
    let cands = p.get("candidates").and_then(|x| x.as_u64()).unwrap_or(1).clamp(1, 64) as usize;
    let t0 = std::time::Instant::now();
    let rows = solve_enemy(&enemy, repeat, &load_norms(p), cands)?;
    let mut report = Vec::new();
    let mut sheet: Vec<(String, &Model, &Clip)> = Vec::new();
    for r in &rows {
        let path = clips.join(format!("{}.clip.json", r.name));
        std::fs::write(&path, super::clip_json(&r.spec, &r.sol).to_string()).map_err(|e| format!("{}: {e}", path.display()))?;
        let mp4 = if videos { render::preview(&r.sol.model, &r.sol.clip, &out, &r.name).map(|x| x.0).unwrap_or_default() } else { String::new() };
        let ch = &r.sol.checks;
        let (score, fish) = (score_of(ch), fishing(ch));
        report.push(json!({"clip": r.name, "verb": r.spec["verb"], "file": path.display().to_string(), "frames": r.sol.clip.frames.len(),
            "solve_ms": r.ms, "digest": r.sol.digest, "deterministic": r.again.as_ref().map(|d| *d == r.sol.digest), "pass": ch.pass,
            "fishing": !fish.is_empty(), "intent_score": score, "score": ch.score.score, "candidates [k, score, intent_bar, bar, j]": r.cands, "checks": super::checks_json(ch), "mp4": mp4}));
        let verdict = if ch.pass { "PASS" } else if !fish.is_empty() { "FISHING" } else { "FAIL" };
        sheet.push((format!("{}   intent {:.2}   {}", r.name, score, verdict), &r.sol.model, &r.sol.clip));
    }
    let index = render::index_sheet(&sheet, &out.join(format!("{id}_index.png")))?;
    let all = rows.iter().all(|r| r.sol.checks.pass);
    let total = t0.elapsed().as_millis() as u64;
    let summary: Vec<Value> = report.iter().map(|r| json!([r["clip"], r["pass"], r["intent_score"], r["solve_ms"], r["deterministic"]])).collect();
    let rep = json!({"enemy": id, "pass": all, "total_ms": total, "clips": report});
    let rp = out.join(format!("{id}_report.json"));
    std::fs::write(&rp, serde_json::to_string_pretty(&rep).unwrap_or_default()).map_err(|e| format!("{}: {e}", rp.display()))?;
    Ok(json!({"enemy": id, "pass": all, "clips": rows.len(), "total_ms": total, "report": rp.display().to_string(), "index_sheet": index,
        "summary [clip, pass, intent, ms, deterministic]": summary}))
}

/// `animator.verb {enemy, verb, ...entry}`: the compiled move spec of one verb entry (to inspect or hand-edit).
pub fn verb(p: &Value) -> Result<Value, String> {
    let enemy = load_enemy(p)?;
    compile(&enemy, p, &load_norms(p))
}

fn push(tests: &mut Vec<Value>, ok: &mut bool, name: String, pass: bool, detail: Value) {
    *ok &= pass;
    tests.push(json!({"test": name, "pass": pass, "detail": detail}));
}

/// The persona the selftest holds to the intent bar: a reckless, rotting, limping undead with a club.
pub fn selftest_enemy() -> Value {
    json!({"id": "selftest_hollow", "body": "mannequin_h180", "body_params": {"mass_kg": 64, "shoulders": 0.95},
        "weapon": {"kind": "club", "mass_kg": 3.5, "len_m": 0.95, "hands": 1},
        "persona": {"aggression": 0.95, "recklessness": 0.9, "rot": 0.7, "limp": 0.3, "tempo": 0.95},
        "verbs": VERBS.iter().map(|v| if *v == "diagonal_chop" { json!({"verb": v, "variants": [{"mirror": true}]}) } else { json!({"verb": v}) }).collect::<Vec<_>>()})
}

/// The persona the selftest compares the hollow with: a trained knight with a sword, controlled and unhurried.
pub fn knight_enemy() -> Value {
    json!({"id": "selftest_knight", "body": "mannequin_h180", "body_params": {"mass_kg": 82, "shoulders": 1.05},
        "weapon": {"kind": "sword", "mass_kg": 1.6, "len_m": 0.95, "hands": 1},
        "persona": {"aggression": 0.55, "recklessness": 0.1, "rot": 0.0, "limp": 0.0, "tempo": 1.05},
        "verbs": VERBS.iter().map(|v| json!({"verb": v})).collect::<Vec<_>>()})
}

/// `animator.bench {enemy?: "hollow" | "knight" | {...}, verbs?: [..], core?}`: every verb solved once, compiled with
/// no tuning: [clip, class, score, FromSoft bar, intent bar, solve ms, out-of-band [metric, value, lo, hi]].
pub fn bench(p: &Value) -> Result<Value, String> {
    let nm = load_norms(p);
    let mut enemy = match p.get("enemy") {
        Some(Value::String(s)) if s == "knight" => knight_enemy(),
        Some(e @ Value::Object(_)) => e.clone(),
        _ => selftest_enemy(),
    };
    if let Some(vs) = p.get("verbs") {
        enemy["verbs"] = json!(vs.as_array().map(|a| a.iter().map(|v| json!({"verb": v})).collect::<Vec<_>>()).unwrap_or_default());
    }
    if let Some(c) = p.get("core") {
        enemy["core"] = c.clone();
    }
    let t0 = std::time::Instant::now();
    let rows = solve_enemy(&enemy, 1, &nm, 1)?;
    let rep: Vec<Value> = rows.iter().map(|r| {
        let sc = &r.sol.checks.score;
        let out: Vec<Value> = sc.metrics.iter().filter(|m| m.dist > 0.0).map(|m| json!([m.name, (m.value * 100.0).round() / 100.0, m.note])).collect();
        json!([r.name, r.spec["class"], sc.score, sc.bar, sc.intent_bar, r.ms, out])
    }).collect();
    let mut all = serde_json::Map::new();
    if p.get("metrics").and_then(|x| x.as_bool()).unwrap_or(false) {
        for r in &rows {
            all.insert(r.name.clone(), json!(r.sol.checks.score.metrics.iter().map(|m| json!([m.name, (m.value * 100.0).round() / 100.0, (m.score * 100.0).round() / 100.0])).collect::<Vec<_>>()));
        }
    }
    Ok(json!({"enemy": enemy["id"], "ms": t0.elapsed().as_millis() as u64, "rows": rep, "metrics": all}))
}

/// A timid, slow, chainless, short version of a verb: the fishing start the selftest tunes from, to measure how
/// much work the bar takes.
pub fn timid_candidate(enemy: &Value, verb: &str, mirror: bool) -> Value {
    let mut e = enemy.clone();
    e["persona"] = json!({"aggression": 0.1, "recklessness": 0.0, "rot": 0.7, "limp": 0.3, "tempo": 1.3});
    json!({"enemy": e, "entry": {"verb": verb, "mirror": mirror, "chain": 0.0, "tempo": 1.5, "reach": 0.7}})
}

/// one metric as [name, value, score] (compact, for reports)
pub fn metric_rows(c: &Checks) -> Vec<Value> {
    c.score.metrics.iter().map(|m| json!([m.name, m.value, m.score])).collect()
}

/// `animator.selftest`: the standard file agrees with the built-in table; every compiled verb of a reckless persona
/// reaches the bar with no tuning and is deterministic; from a timid start the tuner needs real work to reach it
/// (solves to the bar are reported per verb); an arm-only poke short of the victim is a fishing FAIL far below it.
pub fn selftest() -> Result<Value, String> {
    use super::tune::{grade, grade_json, tune_candidate};
    let (mut tests, mut ok) = (Vec::new(), true);
    let nm = load_norms(&json!({"norms": "fromsoft"}));
    let same = norms_json(&nm) == norms_json(&Norms::default());
    push(&mut tests, &mut ok, "the standard file and the built-in table agree".into(), same, json!({"entries": nm.t.len(), "bar": nm.bar}));
    let budget = std::env::var("WP_ANIMATOR_TUNE_BUDGET").ok().and_then(|x| x.parse().ok()).unwrap_or(300usize);
    let from_compiled = std::env::var("WP_ANIMATOR_TUNE_FROM").map(|x| x == "compiled").unwrap_or(false);
    let enemy = selftest_enemy();
    let rows = solve_enemy(&enemy, 2, &nm, 1)?;
    let mut table = Vec::new();
    let mut proof = None;
    for r in &rows {
        let ch = &r.sol.checks;
        let cg = grade(&r.sol);
        let out: Vec<&'static str> = ch.score.metrics.iter().filter(|m| m.dist > 0.0).map(|m| m.name).collect();
        push(&mut tests, &mut ok, format!("reckless {}: compiled has killing intent with no tuning (intent bar)", r.name), cg.intent_bar,
            json!({"grade": grade_json(&cg), "out_of_band": out, "metrics": metric_rows(ch), "notes": ch.score.metrics.iter().filter(|m| m.dist > 0.0).map(|m| m.note.clone()).collect::<Vec<_>>()}));
        push(&mut tests, &mut ok, format!("reckless {}: compiled reaches the FromSoft bar with no tuning", r.name), cg.bar, json!({"score": cg.total, "bar": nm.bar, "core": r.spec["core"]}));
        push(&mut tests, &mut ok, format!("reckless {}: deterministic", r.name), r.again.as_deref() == Some(r.sol.digest.as_str()), json!(r.sol.digest));
        let verb = r.spec["verb"].as_str().unwrap_or("");
        let mut start = if from_compiled { super::tune::enemy_candidate(&enemy, verb) } else { timid_candidate(&enemy, verb, r.name.ends_with("_mirror")) };
        if from_compiled && r.name.ends_with("_mirror") {
            start["entry"]["mirror"] = json!(true);
        }
        let t = tune_candidate(&start, budget, 1, &nm)?;
        table.push(json!([r.name, r.spec["class"], cg.total, t.end.total, t.to_intent, t.to_bar, r.ms, out]));
        tests.push(json!({"test": format!("{}: tuned from a timid start (info)", r.name), "pass": t.end.bar,
            "detail": {"start": grade_json(&t.start), "end": grade_json(&t.end), "to_intent": t.to_intent, "to_bar": t.to_bar, "evals": t.evals, "ms": t.ms,
                "best": t.best.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()}}));
        if verb == "lunge_grab" {
            proof = Some(t);
        }
    }
    // the review pack (tool output for the lead to inspect): one strip + one small JSON per compiled verb
    let rdir = std::path::PathBuf::from(std::env::var("WP_ANIMATOR_REVIEW_DIR").unwrap_or_else(|_| "D:/WorldPlanner_bench/animator/review5".into()));
    let (mut packs, mut pk_ok) = (Vec::new(), true);
    for r in &rows {
        let pk = review_pack(&r.name, r.spec["class"].as_str().unwrap_or(""), &r.sol.model, &r.sol.clip, &r.sol.checks, &nm, &rdir)?;
        pk_ok &= pk["worst"].as_array().map(|a| a.len() == 3).unwrap_or(false)
            && pk["json_lines"].as_u64().unwrap_or(99) <= 30
            && pk["strip"].as_str().map(|s| s.ends_with(".png") && std::path::Path::new(s).exists()).unwrap_or(false);
        packs.push(json!([pk["strip"], pk["json_lines"]]));
    }
    push(&mut tests, &mut ok, "animator.review: a strip PNG + <= 30 JSON lines with the 3 worst frames, per verb".into(), pk_ok, json!(packs));
    // the knight against the hollow: the same verbs, another persona, must read differently on the persona metrics
    let mut kn = knight_enemy();
    kn["verbs"] = json!([{"verb": "overhead_smash"}, {"verb": "delayed_swing"}, {"verb": "horizontal_sweep"}]);
    let krows = solve_enemy(&kn, 1, &nm, 1)?;
    let pm = ["spacing_strike_late", "overshoot_m", "settle_frames", "hold_still_mps", "intent_contact_mps", "windup_hip_share", "telegraph_deg_6m"];
    let (mut kd, mut k_ok) = (Vec::new(), true);
    for kr in &krows {
        let pk = review_pack(&format!("knight_{}", kr.name), kr.spec["class"].as_str().unwrap_or(""), &kr.sol.model, &kr.sol.clip, &kr.sol.checks, &nm, &rdir)?;
        let Some(hr) = rows.iter().find(|r| r.name == kr.name) else { continue };
        let val = |c: &Checks, k: &str| c.score.metrics.iter().find(|m| m.name == k).map(|m| m.value).unwrap_or(f64::NAN);
        let cmp: Vec<Value> = pm.iter().map(|k| { let (a, b) = (val(&hr.sol.checks, k), val(&kr.sol.checks, k)); json!([k, (a * 100.0).round() / 100.0, (b * 100.0).round() / 100.0, (a - b).abs() > 0.1 * a.abs().max(b.abs()).max(1e-3)]) }).collect();
        let differ = cmp.iter().filter(|c| c[3].as_bool().unwrap_or(false)).count();
        k_ok &= differ >= 4;
        kd.push(json!({"verb": kr.name, "differ": differ, "hollow_score": hr.sol.checks.score.score, "knight_score": kr.sol.checks.score.score, "knight_bar": kr.sol.checks.score.bar, "[metric, hollow, knight, differs]": cmp, "strip": pk["strip"]}));
    }
    push(&mut tests, &mut ok, "the knight persona reads differently from the hollow (>= 4 of 7 persona metrics differ by > 10 %)".into(), k_ok, json!(kd));
    // A/B: 4 seeded candidates of the smash; the clip kept is the best of them and the runners-up are recorded
    let mut ab_enemy = selftest_enemy();
    ab_enemy["verbs"] = json!([{"verb": "overhead_smash"}]);
    let ab = solve_enemy(&ab_enemy, 1, &nm, 8)?;
    let c0 = ab.first().map(|r| r.cands.clone()).unwrap_or_default();
    let best_j = c0.iter().map(|c| c[4].as_f64().unwrap_or(f64::MAX)).fold(f64::MAX, f64::min);
    let win_j = ab.first().map(|r| (grade(&r.sol).j * 10.0).round() / 10.0).unwrap_or(-1.0);
    push(&mut tests, &mut ok, "animator.moveset candidates: the best of N seeded variants is kept, the runners-up recorded".into(),
        c0.len() == 8 && (win_j - best_j).abs() < 0.11 && c0[0][4] != c0[1][4], json!({"candidates [k, score, intent_bar, bar, j]": c0, "winner_j": win_j}));
    let fish = json!({"name": "selftest_fishing", "body": "mannequin_h180", "weapon": {"kind": "club", "mass_kg": 3.5, "len_m": 0.95, "hands": 1},
        "persona": {"aggression": 0.0}, "victim": [0.0, 0.0, 2.0], "chain": 0.0,
        "beats": [{"name": "windup", "frames": 18}, {"name": "hold", "frames": 4}, {"name": "strike", "frames": 6}, {"name": "follow", "frames": 8}, {"name": "recover", "frames": 24}],
        "targets": [{"beat": "hold", "weapon_tip": [0.3, 1.5, 0.3]}, {"beat": "strike", "weapon_tip": [0.0, 1.2, 1.1]}],
        "stance": {"feet": "normal", "plant": ["windup", "hold", "strike", "follow", "recover"]},
        "style": {"exaggeration": 0.6, "commitment": 0.0}});
    let sol = run_with(&super::parse_spec(&fish, "fishing")?, &nm);
    let ff = fishing(&sol.checks);
    let fs = sol.checks.score.score;
    push(&mut tests, &mut ok, "an arm-only poke short of the victim is a fishing FAIL far below the bar".into(), !ff.is_empty() && !sol.checks.score.intent_bar && fs <= nm.bar - 0.2,
        json!({"fishing": ff.len(), "score": fs, "intent": sol.checks.score.intent, "bar": nm.bar}));
    // the tune proof: the timid lunge starts fishing, far below the bar, and the seeded search lifts it to the bar
    if let Some(t) = proof {
        push(&mut tests, &mut ok, "animator.tune lifts a fishing verb from far below the bar to the FromSoft bar".into(), !t.start.intent_bar && t.start.total <= nm.bar - 0.15 && t.end.bar,
            json!({"start": grade_json(&t.start), "end": grade_json(&t.end), "to_intent": t.to_intent, "to_bar": t.to_bar, "evals": t.evals, "ms": t.ms, "trace": t.trace.iter().step_by(4).collect::<Vec<_>>()}));
    }
    Ok(json!({"pass": ok, "table [verb, class, compiled score, tuned score (timid start), solves to intent bar, solves to FromSoft bar, solve ms, out of band]": table, "tests": tests}))
}

/// splitmix64 for the A/B candidates (seeded by the candidate index and the verb: a pure function of the enemy)
fn mix(mut z: u64) -> f64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// candidate k (k >= 1) of a verb entry: its chain, reach, tempo, exaggeration and commitment each jittered by up to
/// +-12 % around the entry (or the verb's defaults), seeded by k and the verb name
fn jitter(en: &Value, k: u64) -> Value {
    let verb = en.get("verb").and_then(|x| x.as_str()).unwrap_or("");
    let dv = verb_defaults(verb);
    let seed = verb.bytes().fold(k.wrapping_mul(0x51_7CC1_B727_220A), |h, b| h.rotate_left(7) ^ b as u64);
    let mut e = en.clone();
    for (i, (key, d)) in [("chain", dv.chain), ("reach", dv.reach), ("tempo", dv.tempo), ("exaggeration", dv.exag), ("commitment", dv.commit)].iter().enumerate() {
        let base = e.get(*key).and_then(|x| x.as_f64()).unwrap_or(*d);
        if base > 0.0 {
            let r = mix(seed ^ ((i as u64 + 1) << 40));
            e[*key] = json!(((base * (1.0 + 0.12 * (2.0 * r - 1.0))) * 1e4).round() / 1e4);
        }
    }
    e
}

/// `animator.review {clip | enemy + verb (+ entry fields), out?, norms?}`: a compact pack for an AI critic: one PNG
/// strip of 8 key frames (side + front, the victim in each, the 3 worst frames flagged red) and ~20 lines of JSON
/// (the score, both bars, the 3 worst frames with their metric, the 14 lowest metrics against the standard).
pub fn review(p: &Value) -> Result<Value, String> {
    let mut q = p.clone();
    if q.get("norms").is_none() {
        q["norms"] = json!("fromsoft");
    }
    let nm = load_norms(&q);
    let out = p.get("out").and_then(|x| x.as_str()).map(super::repo).unwrap_or_else(|| super::repo("scripts/out/animator/review"));
    if let Some(cp) = p.get("clip").and_then(|x| x.as_str()) {
        let path = if cp.ends_with(".json") { super::repo(cp) } else { super::repo(&format!("assets/animator/clips/{cp}.clip.json")) };
        let (spec, model, clip) = super::load_clip(&path)?;
        let ch = check(&model, &spec, &clip, &nm);
        return review_pack(&spec.name, &spec.class, &model, &clip, &ch, &nm, &out);
    }
    let enemy = load_enemy(p)?;
    let sv = compile(&enemy, p, &nm)?;
    let spec = super::parse_spec(&sv, "review")?;
    let sol = run_with(&spec, &nm);
    review_pack(&spec.name, &spec.class, &sol.model, &sol.clip, &sol.checks, &nm, &out)
}

pub fn review_pack(name: &str, class: &str, model: &Model, clip: &Clip, ch: &Checks, nm: &Norms, out: &std::path::Path) -> Result<Value, String> {
    let sc = &ch.score;
    let n = clip.frames.len();
    let by_score = |a: &&Metric, b: &&Metric| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal);
    // the 3 worst frames: the lowest-scoring metrics that point at a frame, one per frame (2+ frames apart)
    let mut ms: Vec<&Metric> = sc.metrics.iter().filter(|m| m.frame.is_some()).collect();
    ms.sort_by(by_score);
    let mut worst: Vec<(usize, &Metric)> = Vec::new();
    for m in ms {
        let f = m.frame.unwrap_or(0).min(n - 1);
        if worst.iter().all(|w| w.0.abs_diff(f) > 1) {
            worst.push((f, m));
        }
        if worst.len() == 3 {
            break;
        }
    }
    // the key frames around them: start, the coil, the blow's start, the hit, the follow, the end, then even fill
    let end_of = |b: &str| clip.beats.iter().find(|x| x.0 == b).map(|x| x.2.saturating_sub(1));
    let blow = clip.beats.iter().find(|b| is_strike(&b.0)).map(|b| b.1).unwrap_or(0);
    let keys = [(0, "start"), (end_of("windup").unwrap_or(0), "windup"), (blow.saturating_sub(1), "coiled"), (clip.hit, "hit"), (end_of("follow").unwrap_or(clip.hit), "follow"), (n - 1, "end")];
    let mut picks: Vec<(usize, String, bool)> = worst.iter().map(|(f, m)| (*f, format!("f{f} WORST {} {}", m.name, m.value), true)).collect();
    for (f, l) in keys {
        if picks.len() < 8 && picks.iter().all(|p| p.0 != f) {
            picks.push((f, format!("f{f} {l}"), false));
        }
    }
    for k in 1..16 {
        let f = k * (n - 1) / 16;
        if picks.len() < 8 && picks.iter().all(|p| p.0.abs_diff(f) > 1) {
            picks.push((f, format!("f{f}"), false));
        }
    }
    picks.sort_by_key(|p| p.0);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let png = render::review_strip(model, clip, &picks, &out.join(format!("{name}_review.png")))?;
    let mut rows: Vec<&Metric> = sc.metrics.iter().collect();
    rows.sort_by(by_score);
    let kind = |k: Kind| match k {
        Kind::Intent => "intent",
        Kind::Standard => "standard",
        Kind::Sanity => "sanity",
        Kind::Physics => "physics",
    };
    let table: Vec<Value> = rows.iter().take(14).map(|m| json!([m.name, m.value, [m.band[0], m.band[1], m.band[2]], m.score, kind(m.kind)])).collect();
    let in_band = sc.metrics.iter().filter(|m| m.dist <= 0.0).count();
    let head = json!({"clip": name, "class": class, "score": sc.score, "intent": sc.intent, "intent_bar": sc.intent_bar, "fromsoft_bar": sc.bar, "bar": nm.bar,
        "in_band": format!("{in_band}/{}", sc.metrics.len()), "strip": png,
        "frames": picks.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>()});
    let worst_v: Vec<Value> = worst.iter().map(|(f, m)| json!({"frame": f, "metric": m.name, "value": m.value, "band": [m.band[0], m.band[1]], "score": m.score, "note": m.note})).collect();
    // ~20 lines: the head keys one per line, then the 3 worst, then the table one row per line
    let mut lines = vec!["{".to_string()];
    if let Some(o) = head.as_object() {
        for (k, v) in o {
            lines.push(format!(" {}: {v},", json!(k)));
        }
    }
    lines.push(format!(" \"worst\": {},", json!(worst_v)));
    lines.push(" \"table [metric, value, [lo, hi, centre], score, kind] (14 lowest)\": [".into());
    for (i, r) in table.iter().enumerate() {
        lines.push(format!("  {r}{}", if i + 1 < table.len() { "," } else { "" }));
    }
    lines.push(" ]".into());
    lines.push("}".into());
    let jp = out.join(format!("{name}_review.json"));
    std::fs::write(&jp, lines.join("\n")).map_err(|e| format!("{}: {e}", jp.display()))?;
    let mut pack = head;
    pack["worst"] = json!(worst_v);
    pack["table"] = json!(table);
    pack["json"] = json!(jp.display().to_string());
    pack["json_lines"] = json!(lines.len());
    Ok(pack)
}
