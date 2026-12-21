//! The game controllers attached when the plugin loaded.

use std::sync::OnceLock;

use dryverpunk_core::directinput::{DeviceInfo, list_devices};

static DEVICES: OnceLock<Vec<DeviceInfo>> = OnceLock::new();

/// List the controllers on a background thread, so the first drive's metadata doesn't wait on
/// DirectInput on the game thread. Call once from `on_load`.
pub fn warm() {
    let _ = std::thread::Builder::new()
        .name("dryverpunk-devices".into())
        .spawn(|| {
            DEVICES.get_or_init(|| list_devices().unwrap_or_default());
        });
}

/// The attached controllers ([`warm`]); empty until that's done. The wheel, pedals and lever
/// in use are reported live elsewhere in the metadata.
pub fn devices() -> &'static [DeviceInfo] {
    DEVICES.get().map_or(&[], Vec::as_slice)
}
