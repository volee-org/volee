//! Records the commit the build was made from, so that two builds of the same
//! version can be told apart. It asks the local git only; a build from an
//! archive with no repository shows the version alone.

use std::process::Command;

#[allow(clippy::print_stdout)]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // The log of HEAD grows at each commit and checkout, in a worktree too.
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"])
        && std::path::Path::new(&log).is_file()
    {
        println!("cargo:rerun-if-changed={log}");
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let long = match git(&["rev-parse", "--short=7", "HEAD"]) {
        Some(commit) => format!("{version} (v2 {commit})"),
        None => version,
    };
    println!("cargo:rustc-env=VOLEE_LONG_VERSION={long}");
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}
