//! Setting `physics.air_drag`: the player car's air drag from its own size
//! (`dryverpunk_core::drag`), in place of the game's balance value.
//!
//! The game reads the factor from the car's wheeled physics each step, so the plugin writes its
//! own there while the player drives the car and puts the game's back after. Only downward: a
//! factor already under ours (a mod's) is left alone.

use dryverpunk_core::drag;
use red4ext_rs::PluginOps;

use super::mem::{f32_at, ptr_at, u32_at, write};
use super::offsets::{
    AIR_DRAG, DATA_BOX_MAX, DATA_BOX_MIN, DATA_VEHICLE, PHYS_OWNER_B, PHYSICS_BEFORE_DATA,
    PHYSICS_DATA, WHEEL_COUNT,
};
use crate::Dryverpunk;
use crate::log::info;

/// The car whose air drag is the plugin's.
#[derive(Default)]
pub struct AirDrag {
    /// The car, the game's factor and ours.
    set: Option<(usize, f32, f32)>,
    /// The last car looked at, so one that can't be done is tried and logged once.
    seen: usize,
}

/// Where `vehicle`'s air resistance factor is, if its physics point back at it (a car that is
/// gone doesn't).
fn factor_at(vehicle: usize) -> Option<usize> {
    let physics = ptr_at(vehicle + PHYSICS_DATA - PHYSICS_BEFORE_DATA)?;
    (ptr_at(physics + PHYS_OWNER_B) == Some(vehicle)).then_some(physics + AIR_DRAG)
}

/// The body's width and height (m) from its bounding box, and whether it is a motorcycle.
fn body(vehicle: usize) -> Option<(f32, f32, bool)> {
    let data = ptr_at(vehicle + PHYSICS_DATA)?;
    if ptr_at(data + DATA_VEHICLE) != Some(vehicle) {
        return None;
    }
    let physics = ptr_at(vehicle + PHYSICS_DATA - PHYSICS_BEFORE_DATA)?;
    let width = f32_at(data + DATA_BOX_MAX) - f32_at(data + DATA_BOX_MIN);
    let height = f32_at(data + DATA_BOX_MAX + 8) - f32_at(data + DATA_BOX_MIN + 8);
    Some((width, height, u32_at(physics + WHEEL_COUNT) == Some(2)))
}

impl AirDrag {
    /// Put our drag on `car` (`None`: the setting is off or nobody drives), and the game's back on
    /// the last one.
    pub fn update(&mut self, car: Option<usize>) {
        if let Some((last, own, ours)) = self.set
            && car != Some(last)
        {
            if let Some(at) = factor_at(last).filter(|&at| f32_at(at) == ours) {
                write(at, &own.to_le_bytes());
            }
            self.set = None;
        }
        let Some(car) = car else {
            self.seen = 0;
            return;
        };
        if std::mem::replace(&mut self.seen, car) == car {
            return;
        }
        let Some(at) = factor_at(car) else { return };
        let own = f32_at(at);
        let size = body(car);
        let ours = size.and_then(|(width, height, bike)| drag::factor(width, height, bike));
        match ours {
            Some(ours) if own > ours && own < 50.0 => {
                if write(at, &ours.to_le_bytes()) {
                    self.set = Some((car, own, ours));
                }
                info!(
                    Dryverpunk::env(),
                    "air drag: factor {own:.2} -> {ours:.2} for a body {size:.2?} (width, height, bike)"
                );
            }
            _ => info!(
                Dryverpunk::env(),
                "air drag: left at the game's factor {own:.2}, body {size:.2?}, ours {ours:.2?}"
            ),
        }
    }
}
