//! The plugin's log macros: each line goes to the RED4ext log (`red4ext\logs\`) and, while a
//! `.drvp` recording is open, to its `log` stream too (`natives::recording`), so a recording
//! shows what the plugin reported during the drive.

use std::fmt;

use red4ext_rs::SdkEnv;

/// A log line's level; the number is the `log` stream's `level` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info = 0,
    Warn = 1,
    Error = 2,
}

impl Level {
    pub const NAMES: [&'static str; 3] = ["info", "warn", "error"];
}

/// Write `args` at `level`: what [`info!`], [`warn!`] and [`error!`] call.
pub fn write(env: &SdkEnv, level: Level, args: fmt::Arguments<'_>) {
    let msg = args.to_string();
    match level {
        Level::Info => red4ext_rs::log::info!(env, "{msg}"),
        Level::Warn => red4ext_rs::log::warn!(env, "{msg}"),
        Level::Error => red4ext_rs::log::error!(env, "{msg}"),
    }
    crate::natives::recording::log_event(level, &msg);
}

/// Log at info level: `info!(env, "loaded {}", version)`.
#[doc(hidden)]
#[macro_export]
macro_rules! __log_info {
    ($env:expr, $($arg:tt)*) => {
        $crate::log::write($env, $crate::log::Level::Info, format_args!($($arg)*))
    };
}

/// Log a warning.
#[doc(hidden)]
#[macro_export]
macro_rules! __log_warn {
    ($env:expr, $($arg:tt)*) => {
        $crate::log::write($env, $crate::log::Level::Warn, format_args!($($arg)*))
    };
}

/// Log an error.
#[doc(hidden)]
#[macro_export]
macro_rules! __log_error {
    ($env:expr, $($arg:tt)*) => {
        $crate::log::write($env, $crate::log::Level::Error, format_args!($($arg)*))
    };
}

// Exported under hidden names and re-exported here, as red4ext_rs does: `warn` alone would
// clash with the built-in attribute.
pub use crate::{__log_error as error, __log_info as info, __log_warn as warn};
