//! see/: the input side of the animator (owned by locomotion, shared with fighting). Frames from any medium, the
//! figure's masks, time signals (energy, period, fold) and observability, plus PNG/JSON review packs. Everything is
//! ours (Media Foundation is the OS's own decoder); nothing here drives a rig frame: it measures.
pub mod frames;
pub mod mask;
pub mod observe;
pub mod pack;
pub mod signal;

use serde_json::{json, Value};

/// `animator.ingest {path, fps?, grid?, range?, downscale?, sheet_out?, every?}`: the Frames summary (and a gridded
/// contact sheet with source-pixel rulers for the agent's clicks).
/// `animator.mask {.. same, mask:{mode,..}, out?}`: masks, energy and period estimates (and a mask sheet).
pub fn call(method: &str, p: &Value) -> Option<Result<Value, String>> {
    match method {
        "animator.ingest" => Some(ingest(p)),
        "animator.mask" => Some(mask_cmd(p)),
        _ => None,
    }
}

fn ingest(p: &Value) -> Result<Value, String> {
    let fr = frames::load(p)?;
    let mut out = fr.summary();
    if let Some(s) = p["sheet_out"].as_str() {
        let every = p["every"].as_u64().unwrap_or(1).max(1) as usize;
        let idx: Vec<usize> = (0..fr.n()).step_by(every).collect();
        pack::contact_sheet(&fr, None, &idx, p["cell"].as_u64().unwrap_or(200) as usize, p["cols"].as_u64().unwrap_or(8) as usize).save(s)?;
        out["sheet"] = json!(s);
    }
    Ok(out)
}

fn mask_cmd(p: &Value) -> Result<Value, String> {
    let fr = frames::load(p)?;
    let ms = mask::build(&fr, p)?;
    let nm = signal::norm(&ms, &fr.t_s);
    let feats: Vec<Vec<f32>> = (0..fr.n()).map(|f| signal::grid(&ms, &nm, f, 16, 16)).collect();
    let dt = fr.dt_median().max(1e-6);
    let (lag, _) = signal::ss_period(&feats, (0.15 / dt).ceil() as usize, (2.5 / dt) as usize);
    let (pp, th) = signal::pdm(&feats, &fr.t_s, 0.85 * lag * dt, 1.18 * lag * dt, 8);
    let mut out = json!({"frames": fr.summary(), "mask": ms.summary(), "energy": signal::energy(&ms),
        "ss_lag_frames": lag, "ss_period_s": lag * dt, "pdm_period_s": pp, "pdm_theta": th,
        "norm": {"ground": nm.ground, "height": nm.height, "vx_px_s": nm.vx_px_s}});
    if let Some(s) = p["out"].as_str() {
        let every = p["every"].as_u64().unwrap_or(1).max(1) as usize;
        let idx: Vec<usize> = (0..fr.n()).step_by(every).collect();
        pack::contact_sheet(&fr, Some(&ms), &idx, p["cell"].as_u64().unwrap_or(160) as usize, p["cols"].as_u64().unwrap_or(8) as usize).save(s)?;
        out["sheet"] = json!(s);
    }
    Ok(out)
}
