//! Embed a git-derived version string for `--version`.
//!
//! Tagged builds show the release tag (`v0.1.0`); other checkouts show a short
//! commit hash (with `-dirty` if needed). Override with `ANON_ZONEFILE_VERSION`
//! (release CI and Docker builds without a full `.git` tree).

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs");
    println!("cargo:rerun-if-env-changed=ANON_ZONEFILE_VERSION");

    let version = std::env::var("ANON_ZONEFILE_VERSION")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(git_version)
        .unwrap_or_else(|| format!("{}+unknown", env!("CARGO_PKG_VERSION")));

    println!("cargo:rustc-env=ANON_ZONEFILE_VERSION={version}");
}

fn git_version() -> Option<String> {
    if let Some(tag) = git_ok(&["describe", "--tags", "--exact-match", "--match", "v*"]) {
        return Some(tag);
    }

    let mut version = git_ok(&["rev-parse", "--short=12", "HEAD"])?;
    if worktree_dirty() {
        version.push_str("-dirty");
    }
    Some(version)
}

fn git_ok(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn worktree_dirty() -> bool {
    Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .map(|o| o.status.success() && !o.stdout.is_empty())
        .unwrap_or(false)
}
