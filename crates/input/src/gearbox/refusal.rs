//! Gears that won't go in.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

pub use dryverpunk_core::gearbox::Refused;

use super::clutch::ClutchMode;
use super::input::Car;
use super::shifter::Selection;

/// Rolling against a gear faster than this is too fast for it.
pub(crate) const WRONG_WAY_SPEED_M_S: f32 = 1.0;
/// The limits without the guard.
const MAX_SHARE_OF_LIMITER_SPEED: f32 = 1.05;
const MAX_SHARE_OF_TOP_SPEED: f32 = 1.5;

#[derive(Clone, Copy, Debug)]
pub struct RefusalConfig {
    pub over_rev_guard: bool,
    /// The guard's limits.
    pub max_share_of_top_speed: f32,
    pub max_share_of_top_speed_downshift: f32,
    /// Also without strict clutch.
    pub lever_needs_clutch: bool,
    /// A clutch press this long before the lever arrives counts.
    pub clutch_press_valid_for: Duration,
    /// The buzz waits this long for the clutch.
    pub clutch_wait_before_buzz: Duration,
    pub refusal_buzz_time: Duration,
    /// Revs this close to the gear's go in without the clutch.
    pub rev_match_tolerance: f32,
}

impl Default for RefusalConfig {
    fn default() -> Self {
        Self {
            over_rev_guard: false,
            max_share_of_top_speed: 1.25,
            max_share_of_top_speed_downshift: 0.97,
            lever_needs_clutch: false,
            clutch_press_valid_for: Duration::from_millis(400),
            clutch_wait_before_buzz: Duration::from_millis(200),
            refusal_buzz_time: Duration::from_millis(350),
            rev_match_tolerance: 0.05,
        }
    }
}

pub struct RefusalInput<'a> {
    pub selection: Selection,
    /// Last tick.
    pub engaged_gear: Option<Gear>,
    pub last_forward_gear: Option<u8>,
    pub clutch_disengaged: bool,
    pub clutch_mode: ClutchMode,
    pub car: &'a Car<'a>,
}

/// R while rolling forward, for every shifter.
pub fn reverse_allowed(speed_m_s: f32) -> bool {
    speed_m_s <= WRONG_WAY_SPEED_M_S || speed_m_s.is_nan() // unknown doesn't block
}

/// Whether `gear` would over-rev the engine. Never the top gear.
pub fn over_revs(gear: u8, downshift: bool, car: &Car, config: &RefusalConfig) -> bool {
    if gear >= car.gears.top_gear() {
        return false;
    }
    let Some(top_speed_m_s) = car.gears.top_speed_for(gear) else {
        return false;
    };
    let max_speed_m_s = if !config.over_rev_guard {
        let limiter_speed_m_s = car
            .gears
            .speed_for(gear, car.gears.engine.max_rpm)
            .filter(|speed| *speed >= top_speed_m_s)
            .unwrap_or(f32::INFINITY);
        (MAX_SHARE_OF_LIMITER_SPEED * limiter_speed_m_s).min(MAX_SHARE_OF_TOP_SPEED * top_speed_m_s)
    } else if downshift {
        config.max_share_of_top_speed_downshift * top_speed_m_s
    } else {
        config.max_share_of_top_speed * top_speed_m_s
    };
    car.speed_m_s.abs() > max_speed_m_s
}

#[derive(Default)]
pub struct Refusals {
    /// Refused for the car's speed, until the clutch is pressed again or the lever moves.
    gear_refused_for_speed: Option<Gear>,
    no_clutch: NoClutch,
    refusal_buzz_until: Option<Instant>,
}

impl Refusals {
    pub fn update(
        &mut self,
        input: &RefusalInput,
        config: &RefusalConfig,
        now: Instant,
    ) -> Option<Refused> {
        todo!()
    }

    pub fn buzzing(&self, now: Instant) -> bool {
        todo!()
    }
}

/// The lever moved into a gear without the clutch.
#[derive(Default)]
struct NoClutch {
    gear_blocked: bool,
    clutch_pressed_at: Option<Instant>,
    refusal_buzz_at: Option<Instant>,
}
