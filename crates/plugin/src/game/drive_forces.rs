//! What the game's engine does to the driven wheels, for recordings: shows whether the game holds
//! a car back past a gear's top speed, and with what (docs/internals/memory-layout.md#the-engine-tick).
//! Only reads.

use super::mem::{f32_at, i32_at, ptr_at};
use super::offsets::{
    ENGAGED_GEAR, ENGINE, ENGINE_CLUTCH, ENGINE_MAX_RPM, ENGINE_MAX_TORQUE, ENGINE_TORQUE,
    ENGINE_TORQUE_FACTORS, ENGINE_VEHICLE, ENGINE_WHEEL_BRAKE, ENGINE_WHEEL_REACTION,
    ENGINE_WHEEL_TARGET, GEAR_DATA_SIZE, GEAR_LINE_RPM, GEAR_LINE_SLOPE, GEAR_MAX_RPM,
    GEAR_MAX_SPEED, GEAR_TORQUE_MUL, MAX_GEARS, TRANSMISSION, TRANSMISSION_GEARS,
    TRANSMISSION_VEHICLE, VEH_THROTTLE, VEH_TORQUE_FACTOR,
};
use super::resistance;

/// NaN for what can't be read.
#[derive(Clone, Copy, Debug)]
pub struct DriveForces {
    /// The throttle the engine gets, after everything the game does to it.
    pub throttle: f32,
    pub clutch: f32,
    pub wheel_rpm: f32,
    /// The engine's, times the gear's ratio.
    pub torque: f32,
    /// This and the brake torque are added up over the driven wheels.
    pub reaction: f32,
    pub brake: f32,
    pub max_torque: f32,
    /// Two of the engine's and the car's.
    pub torque_factors: [f32; 3],
    pub engine_max_rpm: f32,
    pub air_drag: f32,
    pub gear: EngagedGear,
}

/// The engaged gear as it is in the game's table now. NaN with none in.
#[derive(Clone, Copy, Debug)]
pub struct EngagedGear {
    pub max_speed_m_s: f32,
    pub max_rpm: f32,
    pub torque_multiplier: f32,
    pub standstill_rpm: f32,
    pub rpm_per_wheel_rpm: f32,
}

/// `None` without a readable engine.
pub fn read(vehicle: usize) -> Option<DriveForces> {
    let engine = ptr_at(vehicle.checked_add(ENGINE)?)?;
    if vehicle == 0 || ptr_at(engine + ENGINE_VEHICLE) != Some(vehicle) {
        return None;
    }
    let at = |offset| f32_at(engine + offset);
    let [a, b] = ENGINE_TORQUE_FACTORS;
    Some(DriveForces {
        throttle: f32_at(vehicle + VEH_THROTTLE),
        clutch: at(ENGINE_CLUTCH),
        wheel_rpm: at(ENGINE_WHEEL_TARGET),
        torque: at(ENGINE_TORQUE),
        reaction: at(ENGINE_WHEEL_REACTION),
        brake: at(ENGINE_WHEEL_BRAKE),
        max_torque: at(ENGINE_MAX_TORQUE),
        torque_factors: [at(a), at(b), f32_at(vehicle + VEH_TORQUE_FACTOR)],
        engine_max_rpm: at(ENGINE_MAX_RPM),
        air_drag: resistance::air_drag(vehicle).unwrap_or(f32::NAN),
        gear: EngagedGear::read(vehicle).unwrap_or(EngagedGear::NONE),
    })
}

impl DriveForces {
    pub const NONE: Self = Self {
        throttle: f32::NAN,
        clutch: f32::NAN,
        wheel_rpm: f32::NAN,
        torque: f32::NAN,
        reaction: f32::NAN,
        brake: f32::NAN,
        max_torque: f32::NAN,
        torque_factors: [f32::NAN; 3],
        engine_max_rpm: f32::NAN,
        air_drag: f32::NAN,
        gear: EngagedGear::NONE,
    };
}

impl EngagedGear {
    const NONE: Self = Self {
        max_speed_m_s: f32::NAN,
        max_rpm: f32::NAN,
        torque_multiplier: f32::NAN,
        standstill_rpm: f32::NAN,
        rpm_per_wheel_rpm: f32::NAN,
    };

    fn read(vehicle: usize) -> Option<Self> {
        let transmission = ptr_at(vehicle + TRANSMISSION)?;
        if ptr_at(transmission + TRANSMISSION_VEHICLE) != Some(vehicle) {
            return None;
        }
        // Reverse is 0, neutral -1.
        let gear = usize::try_from(i32_at(transmission + ENGAGED_GEAR)?).ok()?;
        if gear >= MAX_GEARS {
            return None;
        }
        let at =
            |offset| f32_at(transmission + TRANSMISSION_GEARS + gear * GEAR_DATA_SIZE + offset);
        Some(Self {
            max_speed_m_s: at(GEAR_MAX_SPEED),
            max_rpm: at(GEAR_MAX_RPM),
            torque_multiplier: at(GEAR_TORQUE_MUL),
            standstill_rpm: at(GEAR_LINE_RPM),
            rpm_per_wheel_rpm: at(GEAR_LINE_SLOPE),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_engaged_gear_and_nothing_from_a_car_that_is_gone() {
        let mut vehicle = Box::new([0u64; 0x200]);
        let mut transmission = Box::new([0u64; 0x40]);
        let mut engine = Box::new([0u64; 0x20]);
        let address = vehicle.as_ptr() as usize;
        assert!(read(0).is_none());
        assert!(read(address).is_none());

        vehicle[ENGINE / 8] = engine.as_ptr() as u64;
        vehicle[TRANSMISSION / 8] = transmission.as_ptr() as u64;
        engine[ENGINE_VEHICLE / 8] = address as u64;
        transmission[TRANSMISSION_VEHICLE / 8] = address as u64;
        let base = transmission.as_ptr() as usize;
        let gear_2 = base + TRANSMISSION_GEARS + 2 * GEAR_DATA_SIZE;
        assert!(super::super::mem::write(
            gear_2 + GEAR_MAX_RPM,
            &4600f32.to_le_bytes()
        ));
        assert!(super::super::mem::write(
            base + ENGAGED_GEAR,
            &2i32.to_le_bytes()
        ));
        assert_eq!(read(address).unwrap().gear.max_rpm, 4600.0);
        // Neutral.
        assert!(super::super::mem::write(
            base + ENGAGED_GEAR,
            &(-1i32).to_le_bytes()
        ));
        assert!(read(address).unwrap().gear.max_rpm.is_nan());
    }
}
