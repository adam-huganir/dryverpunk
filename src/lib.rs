//! Dryverpunk: steering wheel input and force feedback for Cyberpunk 2077 (tested on the
//! Logitech G923). This core crate has no game dependency: the wheel's device layer, the wheel
//! profiles, and the pure logic the plugin runs each tick, so the probes (`examples/`) and unit
//! tests share it.

pub mod car;
pub mod clutch;
pub mod cruise;
#[cfg(windows)]
pub mod directinput;
pub mod drag;
pub mod drvp;
pub mod ffb;
pub mod gearbox;
pub mod input;
pub mod other_mods;
pub mod pad;
pub mod profile;
pub mod signal;
pub mod steering;
pub mod telemetry_export;
pub mod zip;
