//! Road speed and engine speed in each forward gear, from the car's spec.

use dryverpunk_core::input::Gear;
use dryverpunk_logic::car::GearSpec;

use super::car::{Car, Gearbox, InCar};

/// The game's top speed for a gear is only usable over this.
const MIN_USABLE_TOP_SPEED_M_S: f32 = 1.0;

/// A forward gear that can reach the rest of its car. Its stall speed is in `stall.rs`, and
/// whether it fits the car's speed in `refusal.rs` and `lever.rs`.
#[derive(Clone, Copy)]
pub struct ForwardGear<'a> {
    /// From 1.
    pub number: u8,
    pub spec: &'a GearSpec,
    pub car: &'a Car,
}

impl<'a> InCar<'a, Gearbox> {
    pub fn top_gear(&self) -> u8 {
        self.gears.len() as u8
    }

    /// The road speed at the engine's max in top gear.
    pub fn top_speed(&self) -> Option<f32> {
        self.gear(self.top_gear())?
            .speed_for(self.car.engine.spec.max_rpm)
    }

    /// The top gear for one the car doesn't have, as from a lever with more. Any gear until the
    /// car's gears are read.
    pub fn limit_to_top_gear(&self, gear: Gear) -> Gear {
        match gear {
            Gear::Forward(number) if !self.gears.is_empty() => {
                Gear::Forward(number.min(self.top_gear()))
            }
            Gear::Forward(_) | Gear::Reverse | Gear::Neutral => gear,
        }
    }

    /// `None` if the car doesn't have it. Gears count from 1.
    pub fn gear(&self, number: u8) -> Option<ForwardGear<'a>> {
        let car = self.car;
        let index = usize::from(number).checked_sub(1)?;
        Some(ForwardGear {
            number,
            spec: car.drivetrain.gearbox.gears.get(index)?,
            car,
        })
    }
}

impl ForwardGear<'_> {
    pub fn top_speed(&self) -> Option<f32> {
        Some(self.spec.max_speed_m_s)
            .filter(|speed| speed.is_finite() && *speed > MIN_USABLE_TOP_SPEED_M_S)
    }

    /// The engine speed it needs at this road speed, within idle and max.
    pub fn rpm_for(&self, speed_m_s: f32) -> Option<f32> {
        let rpm = self.line()?.rpm_at(speed_m_s.abs());
        let engine = &self.car.engine.spec;
        Some(rpm.clamp(engine.idle_rpm, engine.max_rpm))
    }

    /// The road speed where it turns the engine at `rpm`. Negative when it turns faster than
    /// that even at a standstill.
    pub fn speed_for(&self, rpm: f32) -> Option<f32> {
        self.known_max_rpm()?;
        Some(self.line()?.speed_at(rpm))
    }

    /// How far the engine is over the speed it needs, as a share of the engine's range.
    pub fn rpm_error_for(&self, speed_m_s: f32, rpm: f32) -> Option<f32> {
        let matched = self.rpm_for(speed_m_s)?;
        let engine = &self.car.engine.spec;
        Some((rpm - matched) / engine.rpm_range())
    }

    fn known_max_rpm(&self) -> Option<f32> {
        Some(self.spec.max_rpm)
            .filter(|rpm| rpm.is_finite() && *rpm > self.car.engine.spec.idle_rpm)
    }

    fn line(&self) -> Option<GearLine> {
        let high = Point {
            speed_m_s: self.top_speed()?,
            rpm: self.known_max_rpm().unwrap_or(self.car.engine.spec.max_rpm),
        };
        let low = Point {
            speed_m_s: self.spec.min_speed_m_s,
            rpm: self.spec.min_rpm,
        };
        // 1st's min_rpm is wrong at a standstill, so it runs from 0.
        let usable = low.speed_m_s > 0.0
            && low.speed_m_s < high.speed_m_s
            && (0.0..high.rpm).contains(&low.rpm);
        Some(GearLine {
            low: if usable { low } else { Point::default() },
            high,
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Point {
    speed_m_s: f32,
    rpm: f32,
}

/// The game's straight line between a gear's two ends, carried on past both.
struct GearLine {
    low: Point,
    high: Point,
}

impl GearLine {
    fn rpm_at(&self, speed_m_s: f32) -> f32 {
        let GearLine { low, high } = self;
        let share = (speed_m_s - low.speed_m_s) / (high.speed_m_s - low.speed_m_s);
        low.rpm + share * (high.rpm - low.rpm)
    }

    fn speed_at(&self, rpm: f32) -> f32 {
        let GearLine { low, high } = self;
        let share = (rpm - low.rpm) / (high.rpm - low.rpm);
        low.speed_m_s + share * (high.speed_m_s - low.speed_m_s)
    }
}
