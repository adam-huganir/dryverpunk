//! The plugin's version.

/// The build's version, set by `build.rs`: `0.2.0` for a tagged release, `0.2.0+g1a2b3c4`
/// (`.dirty` with local changes) otherwise. Also in the DLL's file properties.
pub const BUILD_VERSION: &str = env!("DRYVERPUNK_VERSION");

/// Cargo's version as RED4ext's `SemVer`, written by `build.rs`.
pub const SEMVER: red4ext_rs::SemVer = include!(concat!(env!("OUT_DIR"), "/semver.rs"));
