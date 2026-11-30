//! Dryverpunk: steering wheel input and force feedback for Cyberpunk 2077 (tested on the
//! Logitech G923).

#[cfg(windows)]
pub mod leds;
pub mod profile;
#[cfg(windows)]
pub mod wheel;
