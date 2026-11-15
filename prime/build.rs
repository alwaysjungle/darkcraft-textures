// The git sha baked into the exe (crash reports, engine.ping): src/keeper.rs GIT_SHA
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn main() {
    let sha = git(&["rev-parse", "--short=10", "HEAD"]).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=WP_GIT_SHA={sha}");
    println!("cargo:rerun-if-changed=build.rs");
    // the reflog grows on every commit and checkout, so the sha follows HEAD
    if let Some(gd) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={gd}/logs/HEAD");
        println!("cargo:rerun-if-changed={gd}/HEAD");
    }
}
