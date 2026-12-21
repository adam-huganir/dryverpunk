//! Showing a file in Explorer.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

/// Open Explorer with `path` selected. Explorer comes to the front, so the game loses focus
/// (in exclusive fullscreen it minimizes).
pub fn reveal(path: &Path) -> Result<(), String> {
    // `raw_arg`: Explorer wants `/select,"<path>"` as one argument, quoted inside.
    Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(drop)
        .map_err(|e| format!("couldn't open Explorer: {e}"))
}
