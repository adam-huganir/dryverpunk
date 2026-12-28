use serde::Serialize;

use super::PerWheel;

/// A car's fixed values, read once per car from the engine's copies of its TweakDB records.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Spec {
    pub mass_kg: f32,
    pub chassis_mass_kg: f32,
    pub max_wheel_turn_deg: f32,
    pub engine: EngineSpec,
    /// Forward gears, first to top.
    pub gears: Vec<GearSpec>,
    pub wheels: PerWheel<WheelSpec>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct EngineSpec {
    pub idle_rpm: f32,
    pub max_rpm: f32,
    pub max_torque_nm: f32,
    pub flywheel_inertia: f32,
    pub shift_time_s: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct GearSpec {
    pub min_speed_m_s: f32,
    pub max_speed_m_s: f32,
    pub min_rpm: f32,
    pub max_rpm: f32,
    pub torque_multiplier: f32,
}

/// One wheel's preset. Stiffness and damping are in the engine's own units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct WheelSpec {
    pub driven: bool,
    pub handbrake: bool,
    pub tire_radius_m: f32,
    pub rim_radius_m: f32,
    pub tire_width_m: f32,
    pub suspension_travel_m: f32,
    pub mass_kg: f32,
    pub rolling_resistance: f32,
    pub friction_longitudinal: f32,
    pub friction_lateral: f32,
    pub max_brake_torque_nm: f32,
    pub spring_stiffness: f32,
    pub spring_damping: f32,
    pub rebound_damping: f32,
    pub swaybar_stiffness: f32,
}

impl EngineSpec {
    /// From idle to max.
    pub fn rpm_range(&self) -> f32 {
        self.max_rpm - self.idle_rpm
    }
}

impl Spec {
    /// The engine's greatest torque at the wheels in `gear` (1 = first).
    pub fn gear_torque_nm(&self, gear: usize) -> Option<f32> {
        let multiplier = self.gears.get(gear.checked_sub(1)?)?.torque_multiplier;
        Some(self.engine.max_torque_nm * multiplier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_torque_is_the_engine_torque_times_the_gear() {
        let spec = Spec {
            engine: EngineSpec {
                max_torque_nm: 400.0,
                ..EngineSpec::default()
            },
            gears: vec![GearSpec {
                torque_multiplier: 3.0,
                ..GearSpec::default()
            }],
            ..Spec::default()
        };
        assert_eq!(spec.gear_torque_nm(1), Some(1200.0));
        assert_eq!(spec.gear_torque_nm(0), None);
        assert_eq!(spec.gear_torque_nm(2), None);
    }
}
