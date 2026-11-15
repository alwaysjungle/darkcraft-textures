//! see/observe.rs: which parameters can the input SEE? Perturb each by sigma/4 (both ways); if the loss moves by
//! less than 2x the measured noise floor, the parameter is unobserved: it is frozen and labelled observed:false,
//! never fitted and never silently guessed.
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct Obs { pub name: String, pub value: f64, pub sigma: f64, pub dloss: f64, pub floor: f64, pub observed: bool }

pub fn observe(names: &[&str], x: &[f64], sigma: &[f64], floor: f64, loss: &mut dyn FnMut(&[f64]) -> f64) -> Vec<Obs> {
    let l0 = loss(x);
    (0..x.len()).map(|i| {
        let mut d = 0f64;
        for s in [-0.25, 0.25] {
            let mut y = x.to_vec();
            y[i] += s * sigma[i];
            d = d.max((loss(&y) - l0).abs());
        }
        Obs { name: names[i].into(), value: x[i], sigma: sigma[i], dloss: d, floor, observed: d >= 2.0 * floor }
    }).collect()
}

/// Noise floor: the standard deviation of a set of loss samples taken under nuisance changes only.
pub fn floor_of(samples: &[f64]) -> f64 {
    let n = samples.len() as f64;
    if n < 2.0 { return 0.0; }
    let m = samples.iter().sum::<f64>() / n;
    (samples.iter().map(|s| (s - m) * (s - m)).sum::<f64>() / (n - 1.0)).sqrt()
}

pub fn table(obs: &[Obs]) -> Value {
    Value::Array(obs.iter().map(|o| json!({"param": o.name, "value": o.value, "sigma": o.sigma, "dloss": o.dloss,
        "floor": o.floor, "observed": o.observed})).collect())
}
