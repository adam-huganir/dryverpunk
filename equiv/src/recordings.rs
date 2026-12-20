//! The `.drvp` recordings the replay tests drive both crates with: every file in
//! `equiv/recordings/` (git-ignored; copy real drives there). Replay tests pass when the folder
//! is empty, so CI runs only the other checks until recordings are committed.

use std::path::{Path, PathBuf};

use old::drvp::read::File;

/// The recordings folder.
pub fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("recordings")
}

/// Every recording in the folder, parsed by the old crate's reader, with its path. A file that
/// doesn't parse fails the test: a replay that silently skips a drive checks nothing.
pub fn all() -> Vec<(PathBuf, File)> {
    let Ok(entries) = std::fs::read_dir(dir()) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "drvp"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let bytes = std::fs::read(&path)
                .unwrap_or_else(|e| panic!("can't read {}: {e}", path.display()));
            let file = File::parse(&bytes)
                .unwrap_or_else(|| panic!("{} isn't a .drvp v3 file", path.display()));
            (path, file)
        })
        .collect()
}
