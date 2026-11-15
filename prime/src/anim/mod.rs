//! Animation Kit (docs/ANIMATION_KIT.md, round AN1): rigs by ROLES, full-body IK, beats clips baked with feel
//! presets, springs, playback with inertialized blends, self-checks with fix hints and a software "anim studio"
//! sheet. Deterministic code plus authored JSON (no generative AI). Inert unless a rig or a clip is loaded: no
//! entity is spawned at startup (K1), so the goldens and the look gates do not move.
// The kit is a library surface for the later rounds (AN2-AN4); not every helper has a caller yet
#![allow(dead_code)]
pub mod api;
pub mod beats;
pub mod check;
pub mod crucible;
pub mod draft;
pub mod draft_ui;
mod font;
pub mod glb;
pub mod kata;
pub mod kata_anat;
pub mod kata_grad;
pub mod kata_hand;
pub mod laws;
pub mod lessons;
pub mod mods;
pub mod play;
pub mod rig;
pub mod sheet;
pub mod solve;
pub mod spring;
pub mod take;

pub use play::AnimPlugin;

use std::path::{Path, PathBuf};

/// A repo-relative path (assets/..., maps/...) against the asset root; absolute paths pass through
pub fn repo(p: &str) -> PathBuf {
    let q = Path::new(p);
    if q.is_absolute() { q.to_path_buf() } else { crate::textures::asset_root().join(q) }
}

/// `worldplanner --anim <method> ['{json}' | @params.json]`: one rig./anim. method headless (no window), the
/// reply printed as one JSON line. Exit 0 ok, 1 the reply is an error, 2 bad params.
pub fn cli() -> Option<i32> {
    let a: Vec<String> = std::env::args().collect();
    let i = a.iter().position(|s| s == "--anim")?;
    let Some(method) = a.get(i + 1) else {
        eprintln!("usage: worldplanner --anim <method> [json | @params.json]");
        return Some(2);
    };
    let raw = a.get(i + 2).cloned().unwrap_or_else(|| "{}".into());
    let raw = match raw.strip_prefix('@') {
        Some(f) => std::fs::read_to_string(f).unwrap_or_default(),
        None => raw,
    };
    let p: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", serde_json::json!({"error": format!("params: {e}")}));
            return Some(2);
        }
    };
    match api::call(method, &p) {
        Ok(v) => {
            println!("{v}");
            Some(0)
        }
        Err(e) => {
            println!("{}", serde_json::json!({"error": e}));
            Some(1)
        }
    }
}
