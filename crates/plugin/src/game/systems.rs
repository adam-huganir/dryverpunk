//! The game's native systems: photo mode and the time system, asked each tick for the FFB
//! safety gate.

use red4ext_rs::types::{CName, GameEngine, Ref, ScriptableSystem};
use red4ext_rs::{RttiSystem, call};

/// A native game system, looked up by its interface type first (where the game registers
/// systems), then its class. Null if absent. Call from the game thread.
fn system(interface: &str, class: &str) -> Ref<ScriptableSystem> {
    let rtti = RttiSystem::get();
    let Some(game) = GameEngine::get().and_then(|engine| engine.game_instance()) else {
        return Ref::default();
    };
    [interface, class]
        .into_iter()
        .filter_map(|name| rtti.get_class(CName::new(name)))
        .map(|class| game.get_system(class.as_type()))
        .find(|system| !system.is_null())
        .unwrap_or_default()
}

/// Whether photo mode is on. Photo mode doesn't stop `UpdateVehicleCameraInput`, so the FFB
/// watchdog misses it. `None` = couldn't ask.
pub fn photo_mode() -> Option<bool> {
    let system = system("gameIPhotoModeSystem", "gamePhotoModeSystem");
    let system = unsafe { system.instance() }?;
    call!(system, "IsPhotoModeActive" () -> bool).ok()
}

/// The time system's paused state (false in the hub menus: map, inventory...).
/// `None` = couldn't ask.
pub fn paused() -> Option<bool> {
    let system = system("gameITimeSystem", "gameTimeSystem");
    let system = unsafe { system.instance() }?;
    call!(system, "IsPausedState" () -> bool).ok()
}

/// The world's active time dilation (1 = normal), for the radial menu and the scanner,
/// which slow time without pausing. `None` = couldn't ask.
pub fn time_dilation() -> Option<f32> {
    let system = system("gameITimeSystem", "gameTimeSystem");
    let system = unsafe { system.instance() }?;
    call!(system, "GetActiveTimeDilation" (CName::default(), false) -> f32).ok()
}
