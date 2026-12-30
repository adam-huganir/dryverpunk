//! The clutch pedal and the automatic clutch.

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::input::{Axis, Controls};
use super::shifter::Source;
use crate::gearbox::clutch::ClutchMode::{Assisted, DualClutch, Strict};

const DEFAULT_CLUTCH_SLIP_RANGE: f32 = 0.2;
const DEFAULT_AUTO_CLUTCH_DISENGAGE_SPEED_M_S: f32 = 4.0;

/// Of the travel from the press point to the nearest end, so the pedal always opens and closes the
/// clutch all the way.
const MAX_SLIP_RANGE_AS_SHARE_OF_TRAVEL: f32 = 0.9;
const MIN_SLIP_RANGE: f32 = 0.01;
/// Engaged less than this, the clutch is open and the gear stays out.
const MIN_ENGAGEMENT: f32 = 0.02;

/// Braking harder than this opens the automatic clutch at any speed.
const HARD_BRAKE: f32 = 0.6;

/// How much the clutch does by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClutchMode {
    /// It opens when braking hard or stopping.
    Assisted,
    /// The driver does everything.
    Strict,
    /// The paddles: it opens when needed, and never stalls the engine.
    DualClutch,
}

impl ClutchMode {
    pub fn new(strict_clutch: bool, source: Source) -> Self {
        match (source, strict_clutch) {
            (Source::Paddles, _) => DualClutch,
            (Source::Lever, true) => Strict,
            (Source::Lever, false) => Assisted,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClutchConfig {
    /// The mod's own clutch slips with the pedal. Without it the clutch is open or closed.
    pub slips: bool,
    /// Travel either side of the pedal's press point where the clutch slips. Less near an end.
    pub slip_range: f32,
    /// Braking opens the automatic clutch under this speed.
    pub auto_clutch_disengage_speed_m_s: f32,
}

impl Default for ClutchConfig {
    fn default() -> Self {
        ClutchConfig {
            slips: false,
            slip_range: DEFAULT_CLUTCH_SLIP_RANGE,
            auto_clutch_disengage_speed_m_s: DEFAULT_AUTO_CLUTCH_DISENGAGE_SPEED_M_S,
        }
    }
}

/// The clutch itself, whoever opens it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clutch {
    pub disengaged_by_pedal: bool,
    pub disengaged_automatically: bool,
    /// 0 open, 1 closed. `None` without the mod's own clutch.
    pub engagement: Option<f32>,
    /// `None` without the mod's own clutch.
    pub slip_state: Option<SlipState>,
}

impl Clutch {
    pub fn disengaged(&self) -> bool {
        self.disengaged_by_pedal || self.disengaged_automatically
    }

    /// Open all the way: the pedal can count as pressed while the mod's own clutch still slips.
    pub fn fully_disengaged(&self) -> bool {
        self.disengaged_automatically
            || self
                .engagement
                .map_or(self.disengaged_by_pedal, |engagement| {
                    engagement <= MIN_ENGAGEMENT
                })
    }

    // Never without the mod's own clutch.

    pub fn slipping(&self) -> bool {
        self.slip_state.is_some_and(|slip| slip.slipping)
    }

    pub fn engine_near_stall(&self) -> bool {
        self.slip_state.is_some_and(|slip| slip.engine_near_stall)
    }

    pub fn stalled_engine(&self) -> bool {
        self.slip_state.is_some_and(|slip| slip.stalled_engine)
    }
}

/// How far the clutch is engaged: 0 open, 1 closed.
pub fn engagement(pedal: &Axis, config: &ClutchConfig) -> f32 {
    let press_point = pedal.config.press_point;
    let travel_to_nearest_end = press_point.min(1.0 - press_point);
    let slip_range = config
        .slip_range
        .min(travel_to_nearest_end * MAX_SLIP_RANGE_AS_SHARE_OF_TRAVEL)
        .max(MIN_SLIP_RANGE);
    ((press_point + slip_range - pedal.position()) / (2.0 * slip_range)).clamp(0.0, 1.0)
}

/// When the mod's own clutch works the gear.
#[derive(Default)]
pub struct SlippingClutch {
    gear: Option<Gear>,
}

impl SlippingClutch {
    /// The clutch's state for this tick's rules, from the one read from the game: `None` for a
    /// gear the game's clutch works.
    pub fn slip_state(
        &self,
        source: Source,
        controls: &Controls,
        car: &Car,
        config: &ClutchConfig,
    ) -> Option<SlipState> {
        if self.gear.is_some() {
            return Some(car.drivetrain.clutch.slip_state.unwrap_or_default());
        }
        (config.slips && source == Source::Lever).then_some(SlipState {
            // The pedal came up in one tick.
            slipping: controls.clutch.just_released(),
            ..SlipState::default()
        })
    }

    /// How far the clutch engages the current gear, which is in even if the pedal counts as
    /// pressed. `None` with the gear out or worked by the game's clutch.
    pub fn update(
        &mut self,
        source: Source,
        holding: bool,
        controls: &Controls,
        car: &mut Car,
    ) -> Option<f32> {
        let gear = car.drivetrain.gearbox.current_gear;
        let engagement = car.drivetrain.clutch.engagement.filter(|engagement| {
            *engagement > MIN_ENGAGEMENT
                && gear.forward().is_some()
                && car.engine.simulated.running()
                && !car.drivetrain.clutch.disengaged_automatically
                && !holding
        });
        let last_gear = self.gear;
        // Once the pedal has slipped a paddle gear, it stays on this clutch.
        let works_gear = engagement.filter(|engagement| {
            source == Source::Lever
                || *engagement < 1.0
                || (last_gear.is_none() && controls.clutch.just_released())
                || last_gear == Some(gear)
        });
        self.gear = works_gear.map(|_| gear);
        if self.gear.is_some() && last_gear.is_none() {
            // Until the game's next physics step tells.
            car.drivetrain.clutch.slip_state = Some(SlipState {
                slipping: true,
                ..SlipState::default()
            });
        }
        works_gear
    }

    /// The gear doesn't go in after all.
    pub fn release(&mut self) {
        self.gear = None;
    }
}

#[derive(Default)]
pub struct AutoClutch {
    /// After a hard brake until it is released, or under the gear's stall speed until the throttle.
    kept_open: bool,
}

impl AutoClutch {
    /// Whether the clutch should be open. `stall_speed_m_s`: the selected gear's.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        stall_speed_m_s: Option<f32>,
        config: &ClutchConfig,
    ) -> bool {
        // At speed the gear stays in with the throttle pressed.
        let throttle_released = !controls.throttle.pressed();
        let speed_m_s = car.motion.speed_m_s.abs();
        // The gear would only stall if it came back in.
        let coasting_too_slow =
            throttle_released && stall_speed_m_s.is_some_and(|stall_speed| speed_m_s < stall_speed);
        if controls.brake.position() > HARD_BRAKE {
            if throttle_released {
                self.kept_open = true;
            }
        } else if !controls.brake.pressed() && !coasting_too_slow {
            self.kept_open = false;
        }

        let disengage_speed_m_s = stall_speed_m_s
            .unwrap_or(0.0)
            .max(config.auto_clutch_disengage_speed_m_s);
        let handbrake_turn = controls.handbrake.pressed() && throttle_released;

        let open = self.kept_open
            || handbrake_turn // not sure about this rule, revisit at some point
            || (controls.braking() && speed_m_s < disengage_speed_m_s);
        if open && coasting_too_slow {
            self.kept_open = true;
        }
        open
    }
}

/// How the mod's own slipping clutch left the engine last tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlipState {
    pub slipping: bool,
    /// It dragged the engine down to where it can stall.
    pub engine_near_stall: bool,
    /// It held the engine down until it died.
    pub stalled_engine: bool,
}
