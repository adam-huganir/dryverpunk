//! Stamps the build version into the plugin (`DRYVERPUNK_VERSION`) and into the DLL's Windows
//! version resource, so every DLL says which source it was built from.
//!
//! - On a clean checkout at the tag `v<crate version>`: `0.2.0`.
//! - Anywhere else: `0.2.0+g1a2b3c4`, with `.dirty` when the plugin's sources (`src/`,
//!   `plugin/`, `cet/`, the manifests) differ from that commit.
//! - Without git: `0.2.0+nogit`. Setting `DRYVERPUNK_VERSION` overrides all of this.
//!
//! The deploy and release tasks read the string back from the DLL (`ProductVersion`) to stamp
//! the CET mod. See docs/contributing/development.md#versions.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Paths whose changes make a build `.dirty`, relative to the repo root.
const SOURCE_PATHS: &[&str] = &[
    "src",
    "plugin",
    "cet",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
];

fn main() {
    let pkg = env!("CARGO_PKG_VERSION");
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.parent().unwrap().to_path_buf();

    println!("cargo:rerun-if-env-changed=DRYVERPUNK_VERSION");
    let version = match std::env::var("DRYVERPUNK_VERSION") {
        Ok(v) if !v.is_empty() => v,
        _ => git_version(&root, pkg).unwrap_or_else(|| format!("{pkg}+nogit")),
    };
    println!("cargo:rustc-env=DRYVERPUNK_VERSION={version}");

    let mut res = winresource::WindowsResource::new();
    res.set("ProductName", "Dryverpunk")
        .set("FileDescription", "Dryverpunk RED4ext plugin")
        .set("ProductVersion", &version)
        .set("FileVersion", &version)
        .set("LegalCopyright", "MIT License");
    if let Err(e) = res.compile() {
        // Builds without the Windows SDK's rc.exe still work; only the file properties are lost.
        println!("cargo:warning=no version resource in the DLL: {e}");
    }
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(root)
        // Keeps `git status` from refreshing .git/index, which would rerun this script.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn git_version(root: &Path, pkg: &str) -> Option<String> {
    let hash = git(root, &["rev-parse", "--short=7", "HEAD"])?;

    // Rerun on a commit, checkout or tag (refs live in the common dir in a worktree), and on
    // source edits, so the hash and the dirty flag stay current.
    let git_dir = PathBuf::from(git(root, &["rev-parse", "--absolute-git-dir"])?);
    let common = git(root, &["rev-parse", "--git-common-dir"])
        .map(|p| root.join(p))
        .unwrap_or_else(|| git_dir.clone());
    println!("cargo:rerun-if-changed={}", git_dir.join("HEAD").display());
    println!("cargo:rerun-if-changed={}", common.join("refs").display());
    // A missing watched file reruns every build, and packed-refs appears only after a gc.
    let packed = common.join("packed-refs");
    if packed.exists() {
        println!("cargo:rerun-if-changed={}", packed.display());
    }
    for p in SOURCE_PATHS {
        println!("cargo:rerun-if-changed={}", root.join(p).display());
    }

    let mut status = vec!["status", "--porcelain", "--"];
    status.extend_from_slice(SOURCE_PATHS);
    let dirty = !git(root, &status)?.is_empty();
    let tags = git(root, &["tag", "--points-at", "HEAD"])?;
    let tagged = tags.lines().any(|t| t == format!("v{pkg}"));

    Some(match (tagged, dirty) {
        (true, false) => pkg.to_string(),
        (_, false) => format!("{pkg}+g{hash}"),
        (_, true) => format!("{pkg}+g{hash}.dirty"),
    })
}
