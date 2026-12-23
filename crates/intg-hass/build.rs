// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Gives the driver the version of the build.

use std::process::Command;

fn main() {
    println!("cargo:rustc-env=APP_VERSION={}", app_version());
}

/// The version from git, as `crates/legacy` determines it: from the last version tag, or else the
/// short commit identifier, or without git the version of the manifest with `-non-git`. `-dirty`
/// is added if there are uncommitted changes.
fn app_version() -> String {
    let version = git(&["describe", "--match", "v[0-9]*", "--tags", "HEAD"])
        .map(|version| version.trim_start_matches('v').to_string())
        .or_else(|| git(&["rev-parse", "--short", "HEAD"]))
        .unwrap_or_else(|| format!("{}-non-git", env!("CARGO_PKG_VERSION")));
    let dirty = git(&["diff-index", "--name-only", "HEAD", "--"]).is_some_and(|f| !f.is_empty());
    format!("{version}{}", if dirty { "-dirty" } else { "" })
}

/// What a git command prints, without white space around it. `None` if it fails.
fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_string())
}
