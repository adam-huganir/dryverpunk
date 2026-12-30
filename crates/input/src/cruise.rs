//! Cruise control: holds a speed with the throttle alone, never the brakes.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_logic::units::SpeedUnit;

use crate::gearbox::car::Car;
use crate::gearbox::input::Controls;

/// The button held this long sets the speed. Shorter is a tap.
const SET_SPEED_HOLD_TIME: Duration = Duration::from_millis(500);
/// Faster or slower held steps this often.
const HELD_STEP_INTERVAL: Duration = Duration::from_millis(500);
/// In the driver's unit.
const PRESS_STEP: f32 = 1.0;
const HELD_STEP: f32 = 5.0;

/// Under the pedal's own press point: a light touch is enough.
const CANCEL_MIN_BRAKE: f32 = 0.05;
/// About 2 g, more than the brakes or a hill can do.
const IMPACT_MIN_DECELERATION_M_S2: f32 = 20.0;
const LUGGING_MAX_RPM_OVER_IDLE: f32 = 200.0;

const DEFAULT_MIN_SPEED_M_S: f32 = SpeedUnit::KmH.to_m_s(30.0);
const DEFAULT_TOO_SLOW_MARGIN_M_S: f32 = SpeedUnit::KmH.to_m_s(5.0);
const DEFAULT_THROTTLE_PER_M_S: f32 = 0.3;
const DEFAULT_THROTTLE_PER_M_S_PER_S: f32 = 0.1;
const DEFAULT_MAX_STARTING_THROTTLE: f32 = 0.3;

/// A longer tick counts as this long.
const MAX_TICK_S: f32 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct CruiseConfig {
    /// What the driver sees, and what the speed is set in steps of.
    pub unit: SpeedUnit,
    /// The slowest speed it can be set to.
    pub min_speed_m_s: f32,
    /// It switches off this far under that.
    pub too_slow_margin_m_s: f32,
    /// For the speed the car lacks now.
    pub throttle_per_m_s: f32,
    /// Added each second while the car lacks speed.
    pub throttle_per_m_s_per_s: f32,
    /// The most it takes over from the pedal, which may be speeding the car up.
    pub max_starting_throttle: f32,
}

impl Default for CruiseConfig {
    fn default() -> Self {
        Self {
            unit: SpeedUnit::default(),
            min_speed_m_s: DEFAULT_MIN_SPEED_M_S,
            too_slow_margin_m_s: DEFAULT_TOO_SLOW_MARGIN_M_S,
            throttle_per_m_s: DEFAULT_THROTTLE_PER_M_S,
            throttle_per_m_s_per_s: DEFAULT_THROTTLE_PER_M_S_PER_S,
            max_starting_throttle: DEFAULT_MAX_STARTING_THROTTLE,
        }
    }
}

/// Why it can't hold a speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CruiseBlock {
    Brake,
    Clutch,
    Handbrake,
    NotInGear,
    EngineOff,
    Impact,
    Lugging,
    TooSlow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CruiseChange {
    /// On, or at another speed.
    SpeedSet,
    /// By the button.
    SwitchedOff,
    Cancelled(CruiseBlock),
    Refused(CruiseBlock),
    /// Tapped before any speed was set.
    NothingToResume,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CruiseState {
    Off,
    On {
        /// What holds the speed once the car is at it.
        steady_throttle: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ButtonPress {
    Tap,
    Hold,
}

/// For one car: the next one starts without a set speed.
#[derive(Clone, Copy, Debug)]
pub struct Cruise {
    pub config: CruiseConfig,
    state: CruiseState,
    /// Kept while off, to resume.
    set_speed_m_s: Option<f32>,
    throttle: Option<f32>,
    /// The press that is a tap or a hold. `None` once it was a hold.
    pressed_at: Option<Instant>,
    next_held_step_at: Option<Instant>,
    /// The last tick's speed, and when.
    last_speed_m_s: Option<(f32, Instant)>,
}

impl Cruise {
    pub fn new(config: CruiseConfig) -> Self {
        Self {
            config,
            state: CruiseState::Off,
            set_speed_m_s: None,
            throttle: None,
            pressed_at: None,
            next_held_step_at: None,
            last_speed_m_s: None,
        }
    }

    /// `None` while off.
    pub fn set_speed_m_s(&self) -> Option<f32> {
        self.set_speed_m_s.filter(|_| self.on())
    }

    /// In place of the driver's, or theirs if it is more. `None` while off or in a menu.
    pub fn throttle(&self) -> Option<f32> {
        self.throttle
    }

    /// Once per tick, with the driver's own throttle. `in_gear`: the engine can drive the car.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        in_gear: bool,
        menu_open: bool,
        now: Instant,
    ) -> Option<CruiseChange> {
        if menu_open {
            self.pressed_at = None;
            self.next_held_step_at = None;
            self.last_speed_m_s = None;
            self.throttle = None;
            return None;
        }
        let last_speed_m_s = self.last_speed_m_s.replace((car.motion.speed_m_s, now));
        let dt = last_speed_m_s.map_or(Duration::ZERO, |(_, at)| now - at);
        let block = if Self::hit_something(last_speed_m_s, car, now) {
            Some(CruiseBlock::Impact)
        } else {
            Self::block(controls, car, in_gear)
        };
        // Both every tick, to keep track of the buttons.
        let press = self.button_press(controls, now);
        let step = self.speed_step(controls, now);

        let change = if self.on() {
            self.change_while_on(press, step, block, controls, car)
        } else {
            self.change_while_off(press, block, controls, car)
        };
        self.throttle = self.hold_speed(controls, car, dt);
        change
    }

    fn on(&self) -> bool {
        self.state != CruiseState::Off
    }

    fn change_while_on(
        &mut self,
        press: Option<ButtonPress>,
        step: Option<f32>,
        block: Option<CruiseBlock>,
        controls: &Controls,
        car: &Car,
    ) -> Option<CruiseChange> {
        let min_speed_m_s = self.config.min_speed_m_s - self.config.too_slow_margin_m_s;
        if let Some(block) = block.or(Self::too_slow(car, min_speed_m_s)) {
            self.state = CruiseState::Off;
            return Some(CruiseChange::Cancelled(block));
        }
        match press {
            Some(ButtonPress::Tap) => {
                self.state = CruiseState::Off;
                Some(CruiseChange::SwitchedOff)
            }
            Some(ButtonPress::Hold) => Some(self.start(car.motion.speed_m_s, block, controls, car)),
            None => {
                let set_speed_m_s = self.set_speed_m_s?;
                let stepped_m_s = set_speed_m_s + self.config.unit.to_m_s(step?);
                // Never slower with the faster button: it may have been set above, downhill.
                let max_m_s = car.gearbox().top_speed().map(|top| top.max(set_speed_m_s));
                let speed_m_s = max_m_s.map_or(stepped_m_s, |max| stepped_m_s.min(max));
                self.set_speed_m_s = Some(self.settable(speed_m_s));
                Some(CruiseChange::SpeedSet)
            }
        }
    }

    fn change_while_off(
        &mut self,
        press: Option<ButtonPress>,
        block: Option<CruiseBlock>,
        controls: &Controls,
        car: &Car,
    ) -> Option<CruiseChange> {
        let speed_m_s = match press? {
            ButtonPress::Hold => Some(car.motion.speed_m_s),
            ButtonPress::Tap => self.set_speed_m_s,
        };
        Some(match speed_m_s {
            Some(speed_m_s) => self.start(speed_m_s, block, controls, car),
            None => CruiseChange::NothingToResume,
        })
    }

    /// Or at another speed, when it is on.
    fn start(
        &mut self,
        speed_m_s: f32,
        block: Option<CruiseBlock>,
        controls: &Controls,
        car: &Car,
    ) -> CruiseChange {
        if let Some(block) = block.or(Self::too_slow(car, self.config.min_speed_m_s)) {
            return CruiseChange::Refused(block);
        }
        let steady_throttle = match self.state {
            CruiseState::On { steady_throttle } => steady_throttle,
            // From the pedal, so it doesn't jolt.
            CruiseState::Off => {
                let driver = controls.throttle.position();
                driver.min(self.config.max_starting_throttle)
            }
        };
        self.state = CruiseState::On { steady_throttle };
        self.set_speed_m_s = Some(self.settable(speed_m_s));
        CruiseChange::SpeedSet
    }

    /// To a whole number of the driver's unit.
    fn settable(&self, speed_m_s: f32) -> f32 {
        let CruiseConfig {
            unit,
            min_speed_m_s,
            ..
        } = self.config;
        unit.to_m_s(unit.from_m_s(speed_m_s).round())
            .max(min_speed_m_s)
    }

    fn hold_speed(&mut self, controls: &Controls, car: &Car, dt: Duration) -> Option<f32> {
        let CruiseState::On { steady_throttle } = &mut self.state else {
            return None;
        };
        let missing_m_s = self.set_speed_m_s? - car.motion.speed_m_s;
        let wanted = self.config.throttle_per_m_s * missing_m_s + *steady_throttle;
        let throttle = wanted.clamp(0.0, 1.0);
        let driver = controls.throttle.position();

        // Not while the driver goes faster, nor with no throttle left to give or take.
        if driver <= throttle && wanted == throttle {
            let change_per_s = self.config.throttle_per_m_s_per_s * missing_m_s;
            let dt_s = dt.as_secs_f32().min(MAX_TICK_S);
            *steady_throttle = (*steady_throttle + change_per_s * dt_s).clamp(0.0, 1.0);
        }
        Some(throttle.max(driver))
    }

    /// A hold counts while the button is still down, a tap once it is let go.
    fn button_press(&mut self, controls: &Controls, now: Instant) -> Option<ButtonPress> {
        if controls.cruise.just_pressed() {
            self.pressed_at = Some(now);
        }
        let pressed_at = self.pressed_at?;
        let press = if !controls.cruise.pressed() {
            ButtonPress::Tap
        } else if now - pressed_at >= SET_SPEED_HOLD_TIME {
            ButtonPress::Hold
        } else {
            return None;
        };
        self.pressed_at = None;
        Some(press)
    }

    /// In the driver's unit. Faster and slower together do nothing.
    fn speed_step(&mut self, controls: &Controls, now: Instant) -> Option<f32> {
        let (button, direction) = match (
            controls.cruise_faster.pressed(),
            controls.cruise_slower.pressed(),
        ) {
            (true, false) => (&controls.cruise_faster, 1.0),
            (false, true) => (&controls.cruise_slower, -1.0),
            (true, true) | (false, false) => {
                self.next_held_step_at = None;
                return None;
            }
        };
        let step = if button.just_pressed() {
            PRESS_STEP
        } else if self.next_held_step_at.is_some_and(|at| now >= at) {
            HELD_STEP
        } else {
            return None;
        };
        self.next_held_step_at = Some(now + HELD_STEP_INTERVAL);
        Some(direction * step)
    }

    fn block(controls: &Controls, car: &Car, in_gear: bool) -> Option<CruiseBlock> {
        if controls.brake.position() > CANCEL_MIN_BRAKE {
            Some(CruiseBlock::Brake)
        } else if controls.clutch.pressed() {
            Some(CruiseBlock::Clutch)
        } else if controls.handbrake.pressed() {
            Some(CruiseBlock::Handbrake)
        } else if !car.engine.simulated.running() {
            Some(CruiseBlock::EngineOff)
        } else if !in_gear {
            Some(CruiseBlock::NotInGear)
        } else if lugging(car) {
            Some(CruiseBlock::Lugging)
        } else {
            None
        }
    }

    fn too_slow(car: &Car, min_speed_m_s: f32) -> Option<CruiseBlock> {
        let fast_enough = car.motion.speed_m_s >= min_speed_m_s; // not for NaN
        (!fast_enough).then_some(CruiseBlock::TooSlow)
    }

    fn hit_something(last_speed_m_s: Option<(f32, Instant)>, car: &Car, now: Instant) -> bool {
        last_speed_m_s.is_some_and(|(speed_m_s, at)| {
            let lost_m_s = speed_m_s - car.motion.speed_m_s;
            lost_m_s > IMPACT_MIN_DECELERATION_M_S2 * (now - at).as_secs_f32()
        })
    }
}

/// About to stall in a gear of the manual gearbox. The game shifts down by itself.
fn lugging(car: &Car) -> bool {
    let manual_gear = matches!(car.gearbox().current_gear, Gear::Forward(_));
    let max_rpm = car.engine.spec.idle_rpm + LUGGING_MAX_RPM_OVER_IDLE;
    manual_gear
        && !car.clutch().disengaged()
        && car.engine.rpm.is_some_and(|rpm| rpm > 0.0 && rpm < max_rpm)
}
