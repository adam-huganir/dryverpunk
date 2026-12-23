//! Road speed and engine speed in each forward gear, from the car's spec.

use dryverpunk_logic::car::{EngineSpec, GearSpec};

/// Gears count from 1.
#[derive(Clone, Copy)]
pub struct GearTable<'a> {
    pub gears: &'a [GearSpec],
    pub engine: &'a EngineSpec,
}

impl GearTable<'_> {
    pub fn top_gear(&self) -> u8 {
        self.gears.len() as u8
    }

    pub fn get(&self, gear: u8) -> Option<&GearSpec> {
        self.gears.get(usize::from(gear).checked_sub(1)?)
    }

    pub fn top_speed_for(&self, gear: u8) -> Option<f32> {
        Some(self.get(gear)?.max_speed_m_s).filter(|speed| speed.is_finite() && *speed > 1.0)
    }

    /// The engine speed `gear` needs at this road speed, within idle and max.
    pub fn rpm_for(&self, gear: u8, speed_m_s: f32) -> Option<f32> {
        let rpm = self.line(gear)?.rpm_at(speed_m_s.abs());
        Some(rpm.clamp(self.engine.idle_rpm, self.engine.max_rpm))
    }

    /// The road speed where `gear` turns the engine at `rpm`. Negative when it turns faster
    /// than that even at a standstill.
    pub fn speed_for(&self, gear: u8, rpm: f32) -> Option<f32> {
        self.known_max_rpm(self.get(gear)?)?;
        Some(self.line(gear)?.speed_at(rpm))
    }

    /// How far the engine is over the speed `gear` needs, as a share of its range.
    pub fn rpm_error_for(&self, gear: u8, speed_m_s: f32, rpm: f32) -> Option<f32> {
        let matched = self.rpm_for(gear, speed_m_s)?;
        Some((rpm - matched) / (self.engine.max_rpm - self.engine.idle_rpm))
    }

    fn known_max_rpm(&self, spec: &GearSpec) -> Option<f32> {
        Some(spec.max_rpm).filter(|rpm| rpm.is_finite() && *rpm > self.engine.idle_rpm)
    }

    fn line(&self, gear: u8) -> Option<GearLine> {
        let spec = self.get(gear)?;
        let high = Point {
            speed_m_s: self.top_speed_for(gear)?,
            rpm: self.known_max_rpm(spec).unwrap_or(self.engine.max_rpm),
        };
        let low = Point {
            speed_m_s: spec.min_speed_m_s,
            rpm: spec.min_rpm,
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
