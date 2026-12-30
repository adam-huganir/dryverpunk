//! What the driver does.

use std::time::{Duration, Instant};

use dryverpunk_core::input::{AXIS_MAX, AXIS_MIN};
use dryverpunk_logic::time::Since;

use super::shifter::Step;

/// Reverse and up to 7 forward gears.
pub const MAX_SHIFTER_GATES: usize = 8;

const DEFAULT_PRESS_POINT: f32 = 0.5;
const DEFAULT_RELEASE_MARGIN: f32 = 0.0;
/// So a low press point can still be released.
const MAX_RELEASE_MARGIN_AS_SHARE_OF_PRESS_POINT: f32 = 0.5;
/// The throttle's and the brake's.
const DEFAULT_PEDAL_PRESS_POINT: f32 = 0.1;
const DEFAULT_CLUTCH_PRESS_POINT: f32 = 0.5;
const DEFAULT_CLUTCH_RELEASE_MARGIN: f32 = 0.08;
const DEFAULT_HANDBRAKE_PRESS_POINT: f32 = 0.3;
const DEFAULT_HANDBRAKE_RELEASE_MARGIN: f32 = 0.1;
const DEFAULT_SHIFTER_MIN_TIME_IN_GATE: Duration = Duration::from_millis(40);

/// The controls as read this tick, each in its [`AxisRange`]. One not seen yet is 0.
#[derive(Clone, Copy, Debug, Default)]
pub struct RawControls {
    pub throttle: i32,
    pub brake: i32,
    pub clutch: i32,
    /// With any of its inputs, or latched as the parking brake.
    pub handbrake: i32,
    /// Only its button, which latches the parking brake: a lever stays where it is put.
    pub handbrake_button: i32,
    /// The engine start input.
    pub start: i32,
    /// The H-shifter's gates: reverse, then 1st and up. `None` without a reading.
    pub shifter: Option<[i32; MAX_SHIFTER_GATES]>,
    pub paddle_up: i32,
    pub paddle_down: i32,
    /// Cruise control's one button.
    pub cruise: i32,
    pub cruise_faster: i32,
    pub cruise_slower: i32,
}

/// The driver's controls, which know what changed this tick.
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub throttle: Axis,
    pub brake: Axis,
    /// Pressed, it is disengaged.
    pub clutch: Axis,
    /// With any of its inputs, or latched as the parking brake.
    pub handbrake: Axis,
    /// Only its button, which latches the parking brake.
    pub handbrake_button: Axis,
    /// The engine start input.
    pub start: Axis,
    /// The H-shifter's gates: reverse, then 1st and up.
    pub shifter: AxisGroup<MAX_SHIFTER_GATES>,
    pub paddle_up: Axis,
    pub paddle_down: Axis,
    /// Cruise control's one button.
    pub cruise: Axis,
    pub cruise_faster: Axis,
    pub cruise_slower: Axis,
}

impl Default for Controls {
    fn default() -> Self {
        let pedal = Axis::new(AxisConfig {
            range: AxisRange::PEDAL,
            press_point: DEFAULT_PEDAL_PRESS_POINT,
            ..AxisConfig::default()
        });
        Self {
            throttle: pedal,
            brake: pedal,
            clutch: Axis::new(AxisConfig {
                range: AxisRange::PEDAL,
                press_point: DEFAULT_CLUTCH_PRESS_POINT,
                release_margin: DEFAULT_CLUTCH_RELEASE_MARGIN,
            }),
            handbrake: Axis::new(AxisConfig {
                press_point: DEFAULT_HANDBRAKE_PRESS_POINT,
                release_margin: DEFAULT_HANDBRAKE_RELEASE_MARGIN,
                ..AxisConfig::default()
            }),
            handbrake_button: Axis::default(),
            start: Axis::default(),
            shifter: AxisGroup::new(DEFAULT_SHIFTER_MIN_TIME_IN_GATE),
            paddle_up: Axis::default(),
            paddle_down: Axis::default(),
            cruise: Axis::default(),
            cruise_faster: Axis::default(),
            cruise_slower: Axis::default(),
        }
    }
}

impl Controls {
    /// Once per tick, before anything reads them.
    pub fn update(&mut self, raw: &RawControls, now: Instant) {
        self.throttle.update(raw.throttle, now);
        self.brake.update(raw.brake, now);
        self.clutch.update(raw.clutch, now);
        self.handbrake.update(raw.handbrake, now);
        self.handbrake_button.update(raw.handbrake_button, now);
        self.start.update(raw.start, now);
        self.shifter.update(raw.shifter, now);
        self.paddle_up.update(raw.paddle_up, now);
        self.paddle_down.update(raw.paddle_down, now);
        self.cruise.update(raw.cruise, now);
        self.cruise_faster.update(raw.cruise_faster, now);
        self.cruise_slower.update(raw.cruise_slower, now);
    }

    /// With the brake or the handbrake.
    pub fn braking(&self) -> bool {
        self.brake.pressed() || self.handbrake.pressed()
    }

    /// The paddle pressed this tick. A press while a menu is open isn't a step, then or after it
    /// closes.
    pub fn shift_step(&self, menu_open: bool) -> Option<Step> {
        if menu_open {
            None
        } else if self.paddle_up.just_pressed() {
            Some(Step::Up) // up wins
        } else if self.paddle_down.just_pressed() {
            Some(Step::Down)
        } else {
            None
        }
    }
}

/// An input's value, starting from its default, and whether it changed this tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tracked<T> {
    value: T,
    changed: bool,
}

impl<T: Copy + PartialEq> Tracked<T> {
    pub fn update(&mut self, value: T) {
        self.changed = value != self.value;
        self.value = value;
    }

    pub fn get(&self) -> T {
        self.value
    }

    pub fn changed(&self) -> bool {
        self.changed
    }
}

/// What an input reads at the ends of its travel. At rest it reads 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisRange {
    /// 0, or under it for an axis that goes both ways.
    pub min: i32,
    pub max: i32,
}

impl AxisRange {
    pub const BUTTON: Self = Self { min: 0, max: 1 };
    /// A pedal or a hand lever.
    pub const PEDAL: Self = Self {
        min: 0,
        max: AXIS_MAX - AXIS_MIN,
    };

    /// The reading at this share of the travel, rounded towards rest.
    pub fn value_at(&self, position: f32) -> i32 {
        (position * self.end(position < 0.0) as f32) as i32
    }

    /// The share of the travel at this reading.
    pub fn position_of(&self, value: i32) -> f32 {
        value as f32 / self.end(value < 0) as f32
    }

    /// How far it goes that way.
    fn end(&self, negative: bool) -> i32 {
        if negative { -self.min } else { self.max }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AxisConfig {
    pub range: AxisRange,
    /// Pressed over this share of the travel, either way.
    pub press_point: f32,
    /// Released this far below that.
    pub release_margin: f32,
}

impl Default for AxisConfig {
    fn default() -> Self {
        Self {
            range: AxisRange::BUTTON,
            press_point: DEFAULT_PRESS_POINT,
            release_margin: DEFAULT_RELEASE_MARGIN,
        }
    }
}

/// A button, a pedal, a hand lever or a wheel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Axis {
    pub config: AxisConfig,
    value: i32,
    pressed: Tracked<bool>,
    last_pressed_at: Option<Instant>,
}

impl Axis {
    pub fn new(config: AxisConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn update(&mut self, value: i32, now: Instant) {
        let AxisConfig {
            range,
            press_point,
            release_margin,
        } = self.config;
        self.value = value.clamp(range.min, range.max);
        let threshold = if self.pressed() {
            press_point
                - release_margin.min(press_point * MAX_RELEASE_MARGIN_AS_SHARE_OF_PRESS_POINT)
        } else {
            press_point
        };
        let pressed = if self.value < 0 {
            self.value < range.value_at(-threshold)
        } else {
            self.value > range.value_at(threshold)
        };
        self.pressed.update(pressed);
        if pressed {
            self.last_pressed_at = Some(now);
        }
    }

    /// 0 at rest, 1 all the way. Down to -1 for an axis that goes both ways.
    pub fn position(&self) -> f32 {
        self.config.range.position_of(self.value)
    }

    pub fn pressed(&self) -> bool {
        self.pressed.get()
    }

    pub fn just_pressed(&self) -> bool {
        self.pressed.changed() && self.pressed()
    }

    pub fn just_released(&self) -> bool {
        self.pressed.changed() && !self.pressed()
    }

    /// Now, or let go up to `time` ago.
    pub fn pressed_within(&self, time: Duration, now: Instant) -> bool {
        self.last_pressed_at.is_some_and(|at| now - at <= time)
    }
}

/// Axes of which at most one is pressed at a time, such as an H-shifter's gates.
#[derive(Clone, Copy, Debug)]
pub struct AxisGroup<const N: usize> {
    pub axes: [Axis; N],
    /// How long one must stay pressed before it counts. Letting go counts at once.
    pub min_time_pressed: Duration,
    newest: Since<Option<usize>>,
    pressed: Tracked<Option<usize>>,
}

impl<const N: usize> AxisGroup<N> {
    /// Of buttons.
    pub fn new(min_time_pressed: Duration) -> Self {
        Self {
            axes: [Axis::default(); N],
            min_time_pressed,
            newest: Since::default(),
            pressed: Tracked::default(),
        }
    }

    /// Without a reading it stays as it was. What the first one finds pressed isn't a change.
    pub fn update(&mut self, values: Option<[i32; N]>, now: Instant) {
        let Some(values) = values else {
            self.pressed.update(self.pressed());
            return;
        };
        for (axis, value) in self.axes.iter_mut().zip(values) {
            axis.update(value, now);
        }
        let newest = self.axes.iter().position(Axis::pressed); // the first wins
        let first_reading = self.newest.get().is_none();
        self.newest.update(newest, now);

        if first_reading {
            self.pressed = Tracked {
                value: newest,
                changed: false,
            };
            return;
        }
        let settled = newest.is_none()
            || self
                .newest
                .elapsed(now)
                .is_some_and(|time| time >= self.min_time_pressed);
        self.pressed
            .update(if settled { newest } else { self.pressed() });
    }

    /// Which one is pressed.
    pub fn pressed(&self) -> Option<usize> {
        self.pressed.get()
    }

    pub fn changed(&self) -> bool {
        self.pressed.changed()
    }
}
