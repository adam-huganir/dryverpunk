//! What slows the player's car, in one place: the game's neutral brake while the manual gearbox
//! lets the car roll free (setting `gearbox.free_roll`), the tires' rolling resistance in its
//! place, and the air drag from the car's own size (setting `physics.air_drag`).
//!
//! The neutral brake and the air drag factor are values in the car's wheeled physics that the
//! game reads each step. The plugin writes its own over them while it needs them and puts the
//! game's back after ([`Overwrite`]). The rolling resistance is taken off the car's momentum in
//! each physics step instead ([`step`]), from the clutch hook's torque detour: the game has next
//! to none of its own. Layout: docs/internals/memory-layout.md.

use std::sync::atomic::{AtomicBool, Ordering};

use dryverpunk_core::drag::{self, ROLLING_RESISTANCE};
use red4ext_rs::PluginOps;

use super::clutch_hook;
use super::mem::{Overwrite, f32_at, ptr_at, u32_at};
use super::offsets::{
    AIR_DRAG, DATA_BOX_MAX, DATA_BOX_MIN, DATA_TOTAL_MASS, DATA_VEHICLE, DATA_VELOCITY,
    NEUTRAL_BRAKE, PHYS_OWNER_B, PHYSICS_BEFORE_DATA, PHYSICS_DATA, WHEEL_COUNT,
};
use crate::Dryverpunk;
use crate::log::info;

/// The player's car gets a tire's rolling resistance in each physics step ([`step`]).
static ROLLING: AtomicBool = AtomicBool::new(false);

/// The player car's resistances. Game thread only.
pub struct Resistance {
    /// The game's neutral brake, off while the car rolls free.
    brake: Overwrite,
    /// The game's air drag factor, ours from the car's size.
    air: Overwrite,
    /// The car the air drag was decided for (written or left at the game's), logged once, and
    /// our factor on it, written again if the game puts its own back. A car whose physics or
    /// body can't be read yet is tried again each tick.
    air_seen: usize,
    air_ours: Option<f32>,
}

impl Default for Resistance {
    fn default() -> Self {
        Self {
            brake: Overwrite::new(|car| physics_at(car, NEUTRAL_BRAKE)),
            air: Overwrite::new(|car| physics_at(car, AIR_DRAG)),
            air_seen: 0,
            air_ours: None,
        }
    }
}

/// Where `offset` is in `vehicle`'s wheeled physics, if they point back at it (a car that is
/// gone doesn't).
fn physics_at(vehicle: usize, offset: usize) -> Option<usize> {
    let physics = ptr_at(vehicle + PHYSICS_DATA - PHYSICS_BEFORE_DATA)?;
    (ptr_at(physics + PHYS_OWNER_B) == Some(vehicle)).then_some(physics + offset)
}

/// The car's air drag factor now, the game's or ours.
pub fn air_drag(vehicle: usize) -> Option<f32> {
    physics_at(vehicle, AIR_DRAG).map(f32_at)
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

impl Resistance {
    /// Each tick: `car` is the player's (0 for none), `air_drag` the setting, and `free` whether
    /// the gearbox lets the car roll free this tick (`Decision::rolls_free`, with
    /// `gearbox.free_roll` on and the gearbox writing).
    pub fn update(&mut self, car: usize, air_drag: bool, free: bool) {
        self.air_drag((air_drag && car != 0).then_some(car));
        // With the hook the tires take over from the game's brake; without it, the game's brake
        // is left at a tire's worth.
        let ours = if clutch_hook::installed() {
            0.0
        } else {
            ROLLING_RESISTANCE
        };
        if free && car != 0 {
            self.brake.write(car, |game| {
                (game > ROLLING_RESISTANCE && game < 50.0).then_some(ours)
            });
        } else {
            self.brake.restore();
        }
        // Tires roll with a resistance: always with the air drag from the car's size, else while
        // the game's neutral brake is off.
        ROLLING.store(
            (air_drag && car != 0) || self.brake.game().is_some(),
            Ordering::Relaxed,
        );
    }

    /// The game's own neutral brake while it is off (m/s²), for recordings.
    pub fn neutral_brake(&self) -> Option<f32> {
        self.brake.game()
    }

    /// For the gearbox's status line.
    pub fn status(&self) -> String {
        self.brake.game().map_or_else(String::new, |game| {
            format!("  rolls free (game's brake {game:.2} m/s² off, tires {ROLLING_RESISTANCE:.2})")
        })
    }

    /// Our air drag on `car` (`None`: the setting is off or nobody drives), and the game's back
    /// on the last one. Only downward: a factor already under ours (a mod's) is left alone.
    fn air_drag(&mut self, car: Option<usize>) {
        let Some(car) = car else {
            self.air.restore();
            self.air_seen = 0;
            self.air_ours = None;
            return;
        };
        let lower = |ours: Option<f32>| move |game: f32| ours.filter(|&o| game > o && game < 50.0);
        if self.air_seen == car {
            // Ours stays on: a factor the game wrote again is overwritten again.
            if self.air_ours.is_some() {
                self.air.write(car, lower(self.air_ours));
            }
            return;
        }
        self.air.restore();
        let (Some(at), Some(size)) = (physics_at(car, AIR_DRAG), body(car)) else {
            return;
        };
        let game = f32_at(at);
        let ours = drag::factor(size.0, size.1, size.2);
        let on = self.air.write(car, lower(ours)).is_some();
        self.air_seen = car;
        self.air_ours = ours.filter(|_| on);
        let size = Some(size);
        match ours {
            Some(ours) if on => info!(
                Dryverpunk::env(),
                "air drag: factor {game:.2} -> {ours:.2} for a body {size:.2?} (width, height, bike)"
            ),
            _ => info!(
                Dryverpunk::env(),
                "air drag: left at the game's factor {game:.2}, body {size:.2?}, ours {ours:.2?}"
            ),
        }
    }
}

/// Whether the player's car gets the rolling resistance ([`step`]) this physics step.
pub fn rolling() -> bool {
    ROLLING.load(Ordering::Relaxed)
}

/// Take a step's rolling resistance off `vehicle`'s momentum, as the game's neutral brake and air
/// drag do: into the rigid body's force sum, which holds force × the step's time
/// (`drag::rolling_impulse`). The game's own neutral brake won't do for it: left at 0.012 g it
/// faded under about 35 km/h on four vehicles, and a car in neutral on a 2% slope crept at
/// 0.4 km/h for five minutes (G29, 2026-12-18).
/// SAFETY: `vehicle` is the car whose engine the game is ticking (the clutch hook's torque
/// detour).
pub(super) unsafe fn step(vehicle: usize, dt: f32) {
    unsafe {
        let data = ptr_in(vehicle + PHYSICS_DATA);
        if data == 0 || ptr_in(data + DATA_VEHICLE) != vehicle {
            return;
        }
        let velocity = [0, 4, 8].map(|o| f32_in(data + DATA_VELOCITY + o));
        let Some(impulse) = drag::rolling_impulse(velocity, f32_in(data + DATA_TOTAL_MASS), dt)
        else {
            return;
        };
        for (i, add) in impulse.into_iter().enumerate() {
            let at = (data + i * 4) as *mut f32;
            at.write_unaligned(at.read_unaligned() + add);
        }
    }
}

/// The f32 at `at`. SAFETY: `at` must be readable.
unsafe fn f32_in(at: usize) -> f32 {
    unsafe { (at as *const f32).read_unaligned() }
}

/// The pointer at `at`. SAFETY: as [`f32_in`].
unsafe fn ptr_in(at: usize) -> usize {
    unsafe { (at as *const usize).read_unaligned() }
}
