//! `animator.tune {enemy|spec, verb, budget, seed, norms}`: a seeded, deterministic search over persona and verb
//! parameters that maximises score() against a standard (default: assets/animator/standard/fromsoft.json). The
//! tuner lives outside solve(): it only builds candidate specs and calls the pure run_with, so solve stays pure.
//! Search: a (1+1) evolution strategy with the 1/5 success rule for the first half of the budget, then a
//! coordinate pattern search with step halving. Nobody hand-tunes; the machine searches its way to the standard.
use super::intent::{compile, load_enemy, load_norms};
use super::solve::{run_with, Kind, Norms, Solved};
use serde_json::{json, Value};
use std::time::Instant;

/// one tunable parameter: a JSON path in the candidate (enemy+entry or spec) and its search range
struct Param {
    name: &'static str,
    path: &'static [&'static str],
    lo: f64,
    hi: f64,
}

const ENEMY_PARAMS: [Param; 8] = [
    Param { name: "aggression", path: &["enemy", "persona", "aggression"], lo: 0.0, hi: 1.0 },
    Param { name: "recklessness", path: &["enemy", "persona", "recklessness"], lo: 0.0, hi: 1.0 },
    Param { name: "persona_tempo", path: &["enemy", "persona", "tempo"], lo: 0.6, hi: 1.4 },
    Param { name: "chain", path: &["entry", "chain"], lo: 0.0, hi: 2.0 },
    Param { name: "reach", path: &["entry", "reach"], lo: 0.6, hi: 1.6 },
    Param { name: "tempo", path: &["entry", "tempo"], lo: 0.5, hi: 2.0 },
    Param { name: "exaggeration", path: &["entry", "exaggeration"], lo: 0.5, hi: 1.8 },
    Param { name: "commitment", path: &["entry", "commitment"], lo: 0.3, hi: 1.5 },
];
const SPEC_PARAMS: [Param; 5] = [
    Param { name: "chain", path: &["spec", "chain"], lo: 0.0, hi: 2.0 },
    Param { name: "commitment", path: &["spec", "style", "commitment"], lo: 0.2, hi: 1.6 },
    Param { name: "exaggeration", path: &["spec", "style", "exaggeration"], lo: 0.5, hi: 1.6 },
    Param { name: "aggression", path: &["spec", "persona", "aggression"], lo: 0.0, hi: 1.0 },
    Param { name: "recklessness", path: &["spec", "persona", "recklessness"], lo: 0.0, hi: 1.0 },
];

/// splitmix64: the tuner's only randomness, seeded, so a tune is a pure function of its inputs
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn get(v: &Value, path: &[&str]) -> Option<f64> {
    path.iter().try_fold(v, |a, k| a.get(*k)).and_then(|x| x.as_f64())
}

fn set(v: &mut Value, path: &[&str], x: f64) {
    let mut cur = v;
    for k in &path[..path.len() - 1] {
        if cur.get(*k).is_none() {
            cur[*k] = json!({});
        }
        cur = &mut cur[*k];
    }
    cur[path[path.len() - 1]] = json!((x * 1e4).round() / 1e4);
}

/// one candidate's grade: lower `j` is better. Killing intent comes first (an intent metric outside its band
/// weighs 1000 per half-width: no trade of intent for polish), then the standard (100), then sanity (10), then the
/// continuous score itself (100 x (1 - score)), so the search keeps pulling every metric toward its centre.
#[derive(Clone)]
pub struct Grade {
    pub j: f64,
    pub intent: f64,
    /// the clip's weighted score, 0..1
    pub total: f64,
    /// every intent and standard metric in band and the score at the standard's bar
    pub bar: bool,
    /// every intent metric in band (not fishing)
    pub intent_bar: bool,
}

pub fn grade(sol: &Solved) -> Grade {
    let sc = &sol.checks.score;
    let mut j = 100.0 * (1.0 - sc.score);
    for m in &sc.metrics {
        j += m.dist
            * match m.kind {
                Kind::Intent => 1000.0,
                Kind::Standard => 100.0,
                Kind::Sanity => 10.0,
                Kind::Physics => 100.0,
            };
    }
    Grade { j, intent: sc.intent, total: sc.score, bar: sc.bar, intent_bar: sc.intent_bar }
}

/// the candidate -> spec JSON (enemy mode compiles the verb entry; spec mode is the spec itself)
fn spec_of(c: &Value, nm: &Norms) -> Result<Value, String> {
    match c.get("spec") {
        Some(s) => Ok(s.clone()),
        None => compile(&c["enemy"], &c["entry"], nm),
    }
}

pub struct Tuned {
    pub spec: Value,
    pub sol: Solved,
    pub start: Grade,
    pub end: Grade,
    pub best: Vec<(&'static str, f64)>,
    pub trace: Vec<Value>,
    pub evals: usize,
    pub ms: u128,
    /// the solve (0 = the start) at which the search first reached the bar
    pub to_bar: Option<usize>,
    /// ... and the intent bar (every intent metric in band)
    pub to_intent: Option<usize>,
}

/// The search. `cand` = {"enemy", "entry"} or {"spec"}; `budget` = solves (each about 0.1-0.2 s). The score is
/// continuous, so the search runs its whole budget; `to_bar` records when it first reached the bar.
pub fn tune_candidate(cand: &Value, budget: usize, seed: u64, nm: &Norms) -> Result<Tuned, String> {
    let t0 = Instant::now();
    let ps: &[Param] = if cand.get("spec").is_some() { &SPEC_PARAMS } else { &ENEMY_PARAMS };
    let x_of = |c: &Value| -> Vec<f64> { ps.iter().map(|p| ((get(c, p.path).unwrap_or(0.5 * (p.lo + p.hi)) - p.lo) / (p.hi - p.lo)).clamp(0.0, 1.0)).collect() };
    let at = |x: &[f64]| -> Value {
        let mut c = cand.clone();
        for (p, u) in ps.iter().zip(x) {
            set(&mut c, p.path, p.lo + u.clamp(0.0, 1.0) * (p.hi - p.lo));
        }
        c
    };
    let eval = |c: &Value| -> Result<(Value, Solved, Grade), String> {
        let sv = spec_of(c, nm)?;
        let sol = run_with(&super::parse_spec(&sv, "tune")?, nm);
        let g = grade(&sol);
        Ok((sv, sol, g))
    };
    let mut rng = Rng(seed ^ 0xA5A5_5A5A_D00D_F00D);
    let mut bx = x_of(cand);
    let (mut bspec, mut bsol, mut bg) = eval(cand)?;
    let start = bg.clone();
    let mut trace = vec![json!([0, r3(bg.j), r3(bg.intent), r3(bg.total), bg.bar])];
    let mut evals = 1;
    let mut to_bar = bg.bar.then_some(0);
    let mut to_intent = bg.intent_bar.then_some(0);
    let mut sigma = 0.25;
    let (mut step, mut dim, mut stall) = (0.2, 0usize, 0usize);
    let n = ps.len();
    while evals < budget.max(1) {
        let x: Vec<f64> = if evals < budget / 2 {
            // (1+1)-ES: a seeded perturbation of the best
            bx.iter().map(|u| (u + sigma * (2.0 * rng.next() - 1.0)).clamp(0.0, 1.0)).collect()
        } else {
            // pattern search: +step then -step along each axis, halving the step after a full sweep
            let mut x = bx.clone();
            let sgn = if stall % 2 == 0 { 1.0 } else { -1.0 };
            x[dim] = (x[dim] + sgn * step).clamp(0.0, 1.0);
            x
        };
        let (sv, sol, g) = eval(&at(&x))?;
        evals += 1;
        let better = g.j < bg.j - 1e-9;
        if evals <= budget / 2 {
            sigma = if better { (sigma * 1.5).min(0.5) } else { (sigma * 0.85).max(0.03) };
        } else if !better {
            stall += 1;
            if stall % 2 == 0 {
                dim = (dim + 1) % n;
                if dim == 0 {
                    step *= 0.5;
                }
            }
        }
        if better {
            (bx, bspec, bsol, bg) = (x, sv, sol, g);
            stall = 0;
            if bg.bar && to_bar.is_none() {
                to_bar = Some(evals - 1);
            }
            if bg.intent_bar && to_intent.is_none() {
                to_intent = Some(evals - 1);
            }
        }
        trace.push(json!([evals - 1, r3(bg.j), r3(bg.intent), r3(bg.total), bg.bar]));
    }
    let best = ps.iter().zip(&bx).map(|(p, u)| (p.name, r3(p.lo + u * (p.hi - p.lo)))).collect();
    Ok(Tuned { spec: bspec, sol: bsol, start, end: bg, best, trace, evals, ms: t0.elapsed().as_millis(), to_bar, to_intent })
}

fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

pub fn grade_json(g: &Grade) -> Value {
    json!({"j": r3(g.j), "intent": r3(g.intent), "score": r3(g.total), "intent_bar": g.intent_bar, "bar": g.bar})
}

/// the verb entry of an enemy (or a bare {"verb"}), as the tuner's starting candidate
pub fn enemy_candidate(enemy: &Value, verb: &str) -> Value {
    let entry = enemy.get("verbs").and_then(|v| v.as_array()).and_then(|a| a.iter().find(|e| e.get("verb").and_then(|x| x.as_str()) == Some(verb))).cloned().unwrap_or(json!({"verb": verb}));
    // the search starts AT the compiled verb: missing entry knobs take the verb's defaults
    let mut entry = entry;
    let vd = super::intent::verb_defaults(verb);
    let a = (enemy.pointer("/persona/aggression").and_then(|x| x.as_f64()).unwrap_or(0.5) * vd.agg_k).clamp(0.0, 1.0);
    for (k, x) in [("chain", vd.chain), ("reach", vd.reach), ("tempo", vd.tempo), ("exaggeration", if vd.exag > 0.0 { vd.exag } else { 1.0 + 0.3 * a }), ("commitment", if vd.commit > 0.0 { vd.commit } else { 0.7 + 0.6 * a })] {
        if entry.get(k).is_none() {
            entry[k] = json!(x);
        }
    }
    json!({"enemy": enemy, "entry": entry})
}

/// `animator.tune {enemy, verb} | {spec}, budget (24), seed (1), norms ("fromsoft")`
pub fn tune(p: &Value) -> Result<Value, String> {
    let budget = p.get("budget").and_then(|x| x.as_u64()).unwrap_or(24) as usize;
    let seed = p.get("seed").and_then(|x| x.as_u64()).unwrap_or(1);
    let mut np = p.clone();
    if np.get("norms").is_none() {
        np["norms"] = json!("fromsoft");
    }
    let nm = load_norms(&np);
    let cand = match p.get("spec") {
        Some(s) => json!({"spec": s}),
        None => {
            let enemy = load_enemy(p)?;
            let verb = p.get("verb").and_then(|x| x.as_str()).ok_or("tune: give `spec`, or `enemy` + `verb`")?;
            enemy_candidate(&enemy, verb)
        }
    };
    let t = tune_candidate(&cand, budget, seed, &nm)?;
    Ok(json!({"start": grade_json(&t.start), "end": grade_json(&t.end), "to_bar": t.to_bar, "to_intent": t.to_intent, "evals": t.evals, "ms": t.ms, "ms_per_solve": t.ms / t.evals.max(1) as u128,
        "best": t.best.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(), "trace": t.trace, "digest": t.sol.digest, "spec": t.spec}))
}
