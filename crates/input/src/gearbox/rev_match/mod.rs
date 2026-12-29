//! Matching the engine's speed to a gear going in.

mod clutch_pull;
mod free_rev;
mod gear_engage;
mod shift_throttle_cut;

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_logic::time::Rate;

use super::car::Car;
use super::clutch::ClutchMode;
use super::input::Controls;
use super::shifter::Selection;

pub use clutch_pull::ClutchPull;
pub use free_rev::FreeRev;
pub use gear_engage::{GearEngageWait, RevMatchThrottle};
pub use shift_throttle_cut::ShiftThrottleCut;

/// Under this speed the driver is pulling away, not shifting.
pub(super) const REV_MATCH_MIN_SPEED_M_S: f32 = 3.0;
/// The engine counts as at the gear's speed within this share of its range.
const MATCHED_RPM_MARGIN: f32 = 0.05;
/// A longer tick is a hitch.
const MAX_TICK_S: f32 = 0.1;
/// The game can update the engine speed less often than the mod ticks.
const REV_RATE_SMOOTHING_S: f32 = 0.04;

/// After this long the driver is holding the clutch down, not shifting.
const MAX_THROTTLE_CUT_WITH_GEAR_OUT: Duration = Duration::from_millis(600);
const THROTTLE_RETURN_TIME: Duration = Duration::from_millis(100);
/// Otherwise the game keeps the last engine speed written while the gear was out.
const SHIFT_RPM_WRITE_TIME: Duration = Duration::from_millis(300);
/// After this long, a slow engine is the brakes' doing.
const MAX_CLUTCH_PULL_TIME: Duration = Duration::from_millis(1000);

const DEFAULT_MAX_THROTTLE_CUT_AFTER_ENGAGING: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug)]
pub struct RevMatchConfig {
    pub enabled: bool,
    /// The engine follows the throttle with the clutch pressed.
    pub free_rev: bool,
    pub clutch_pull: bool,
    pub max_throttle_cut_after_engaging: Duration,
}

impl Default for RevMatchConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            free_rev: false,
            clutch_pull: true,
            max_throttle_cut_after_engaging: DEFAULT_MAX_THROTTLE_CUT_AFTER_ENGAGING,
        }
    }
}

pub struct RevMatchInput<'a> {
    pub selection: Selection,
    /// The gear to write if it doesn't have to wait.
    pub game_gear: Option<Gear>,
    pub clutch_mode: ClutchMode,
    pub controls: &'a Controls,
    pub car: &'a Car,
}

/// What to do with the engine this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevMatched {
    /// The gear stays out until the engine is near its speed.
    pub gear_waits: bool,
    /// The engine speed to write into the game's gear change.
    pub shift_rpm: Option<f32>,
    /// The speed to write to the engine itself.
    pub engine_rpm: Option<f32>,
    /// The driver's, cut or raised.
    pub throttle: f32,
}

#[derive(Default)]
pub struct RevMatch {
    shift_throttle_cut: ShiftThrottleCut,
    gear_engage_wait: GearEngageWait,
    free_rev: FreeRev,
    clutch_pull: ClutchPull,
    rev_rate: Rate,
    last_tick_at: Option<Instant>,
    /// After any wait. `None` before the first tick.
    last_game_gear: Option<Option<Gear>>,
    /// `None` too for a gear that went in too slow to match.
    gear_engaged_at: Option<Instant>,
    /// A gear selected but not in.
    gear_out_since: Option<Instant>,
    throttle_cut_at: Option<Instant>,
}

impl RevMatch {
    pub fn update(
        &mut self,
        input: &RevMatchInput,
        config: &RevMatchConfig,
        now: Instant,
    ) -> RevMatched {
        let RevMatchInput {
            selection,
            controls,
            car,
            ..
        } = *input;
        if !config.enabled {
            *self = Self::default();
            return RevMatched {
                gear_waits: false,
                shift_rpm: None,
                engine_rpm: None,
                throttle: controls.throttle.position(),
            };
        }
        let last_tick_at = self.last_tick_at.replace(now);
        let dt = last_tick_at.map_or(0.0, |at| (now - at).as_secs_f32());
        let rev_rate_per_s = self.track_rev_rate(car, dt);

        let speed_m_s = car.motion.speed_m_s;
        let engine_running = car.engine.simulated.running();
        let gear = selection
            .gear
            .forward()
            .filter(|_| engine_running && speed_m_s >= REV_MATCH_MIN_SPEED_M_S)
            .and_then(|number| car.gearbox().gear(number));
        let matched_rpm = gear.and_then(|gear| gear.rpm_for(speed_m_s));
        let rev_match_throttle = gear
            .zip(car.engine.rpm)
            .and_then(|(gear, rpm)| gear.rpm_error_for(speed_m_s, rpm))
            .map(|rpm_error| RevMatchThrottle {
                rpm_error,
                rev_rate_per_s,
            });

        let engaging_gear = self.gear_to_match(input).filter(|_| matched_rpm.is_some());
        let gear_waits = self.gear_waits(engaging_gear, rev_match_throttle, controls, now);
        let game_gear = input.game_gear.filter(|_| !gear_waits);
        self.track_gear(game_gear, selection.gear, matched_rpm.is_some(), now);

        let free_revving = config.free_rev
            && self.gear_out_since.is_some()
            && engine_running
            && controls.clutch.pressed()
            && speed_m_s.abs() >= REV_MATCH_MIN_SPEED_M_S;
        let free_rpm = self.free_rev.update(free_revving, controls, car, dt);
        let writes_matched_rpm =
            gear_waits || within(SHIFT_RPM_WRITE_TIME, self.gear_engaged_at, now);
        let shift_rpm = free_rpm.or(matched_rpm.filter(|_| writes_matched_rpm));

        // The mod's own clutch pulls the engine up itself.
        let own_clutch = car.drivetrain.clutch.slip_state.is_some();
        let clutch_pulls = config.clutch_pull
            && !own_clutch
            && matched_rpm.is_some()
            && within(MAX_CLUTCH_PULL_TIME, self.gear_engaged_at, now);
        let engine_rpm = clutch_pulls
            .then(|| self.clutch_pull.rpm(car, dt))
            .flatten();

        let rpm_error = rev_match_throttle.map(|matching| matching.rpm_error);
        if self.throttle_cut(input, rpm_error, config, now) && !free_revving {
            self.throttle_cut_at = Some(now);
        }
        let rev_up_throttle = rev_match_throttle
            .filter(|_| gear_waits)
            .map_or(0.0, |matching| matching.throttle());
        let throttle = controls.throttle.position() * self.throttle_share(now);

        RevMatched {
            gear_waits,
            shift_rpm,
            engine_rpm,
            throttle: throttle.max(rev_up_throttle),
        }
    }

    /// In shares of the engine's range.
    fn track_rev_rate(&mut self, car: &Car, dt: f32) -> f32 {
        let engine = &car.engine.spec;
        let share_of_range = car
            .engine
            .rpm
            .filter(|_| engine.rpm_range() > 0.0)
            .map(|rpm| (rpm - engine.idle_rpm) / engine.rpm_range());
        self.rev_rate
            .update(share_of_range, dt, REV_RATE_SMOOTHING_S)
    }

    /// The gear going in, if the engine is matched to it first. One from the clutch pedal goes
    /// in at once, as in a real car.
    fn gear_to_match(&self, input: &RevMatchInput) -> Option<u8> {
        let gear = input.game_gear?.forward()?;
        let clutch = &input.controls.clutch;
        let gear_was_out = self.last_game_gear == Some(None);
        let from_neutral = gear_was_out && !clutch.just_released();
        let downshift = self
            .last_game_gear
            .flatten()
            .and_then(Gear::forward)
            .is_some_and(|last_gear| last_gear > gear);
        let waits = input.clutch_mode != ClutchMode::Strict
            && !clutch.pressed()
            && (from_neutral || downshift);
        waits.then_some(gear)
    }

    fn gear_waits(
        &mut self,
        engaging_gear: Option<u8>,
        rev_match_throttle: Option<RevMatchThrottle>,
        controls: &Controls,
        now: Instant,
    ) -> bool {
        let Some(gear) = engaging_gear else {
            self.gear_engage_wait.clear();
            return false;
        };
        let rpm_error = rev_match_throttle.map(|matching| matching.rpm_error);
        let may_wait = self.gear_engage_wait.update(gear, rpm_error, controls, now);
        may_wait && rev_match_throttle.is_none_or(|matching| matching.gear_should_wait())
    }

    fn track_gear(
        &mut self,
        game_gear: Option<Gear>,
        selected_gear: Gear,
        can_match: bool,
        now: Instant,
    ) {
        if game_gear.and_then(Gear::forward).is_none() {
            self.gear_engaged_at = None;
        } else if self.last_game_gear != Some(game_gear) {
            self.gear_engaged_at = can_match.then_some(now);
        }
        self.last_game_gear = Some(game_gear);

        if game_gear.is_none() && selected_gear != Gear::Neutral {
            self.gear_out_since.get_or_insert(now);
        } else {
            self.gear_out_since = None;
        }
    }

    /// The engine turns too fast for the gear, or would rev up between two gears.
    fn throttle_cut(
        &mut self,
        input: &RevMatchInput,
        rpm_error: Option<f32>,
        config: &RevMatchConfig,
        now: Instant,
    ) -> bool {
        let RevMatchInput { controls, car, .. } = *input;
        // Every tick, so it knows which gear was left.
        let between_gears =
            self.shift_throttle_cut
                .update(input.selection.gear, controls, car, now);

        let clutch = car.clutch();
        let over_matched_rpm = rpm_error.is_some_and(|error| error > MATCHED_RPM_MARGIN);
        let auto_clutch_open = clutch.disengaged_automatically && !controls.clutch.pressed();
        let shifting = auto_clutch_open
            || within(MAX_THROTTLE_CUT_WITH_GEAR_OUT, self.gear_out_since, now)
            || within(
                config.max_throttle_cut_after_engaging,
                self.gear_engaged_at,
                now,
            );
        let gear_in = self.last_game_gear.flatten().is_some();
        let clutch_slipping = gear_in && clutch.slipping() && !clutch.engine_near_stall();

        input.clutch_mode != ClutchMode::Strict
            && !clutch_slipping
            && (between_gears || (over_matched_rpm && shifting))
    }

    /// How much of the driver's throttle passes: it comes back gradually after a cut.
    fn throttle_share(&self, now: Instant) -> f32 {
        self.throttle_cut_at.map_or(1.0, |at| {
            ((now - at).as_secs_f32() / THROTTLE_RETURN_TIME.as_secs_f32()).min(1.0)
        })
    }
}

fn within(time: Duration, since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|since| now - since < time)
}
