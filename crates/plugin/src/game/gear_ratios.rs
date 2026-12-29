//! A test (setting `debug.real_gear_ratios`): the player's car with real gear ratios, where half
//! the road speed is half the engine speed (docs/internals/memory-layout.md#transmission).
//!
//! The game runs each gear on a straight line that isn't 0 rpm at a standstill. This moves the
//! line there and keeps the gear's top speed and the engine speed at it. The game lets the top
//! gear turn the engine faster than the others, which would make it a shorter gear than the one
//! before, so it gets that one's engine speed. The car's own table is changed, so no other car's,
//! and its lines are put back.

use super::engine;
use super::mem::{f32_at, i32_at, ptr_at, write};
use super::offsets::{
    ENGAGED_GEAR, ENGINE, ENGINE_RPM, GEAR_DATA_SIZE, GEAR_LINE_RPM, GEAR_LINE_SLOPE, GEAR_MAX_RPM,
    GEAR_MAX_SPEED, GEAR_MAX_WHEEL_RPM, GEAR_MIN_RPM, GEAR_MIN_SPEED, SHIFT_TIMER, TRANSMISSION,
    TRANSMISSION_GEARS, TRANSMISSION_VEHICLE,
};
use super::transmission::read_state;

/// The table's line must meet the gear's top engine speed at its top wheel speed, within this
/// share of it. Otherwise the memory isn't what we think it is.
const MAX_LINE_ERROR: f32 = 0.02;

/// A gear's line in the game's table.
#[derive(Clone, Copy, Debug, PartialEq)]
struct GearLine {
    /// At the gear's lowest speed.
    min_rpm: f32,
    /// At its top speed.
    max_rpm: f32,
    /// At a standstill.
    standstill_rpm: f32,
    rpm_per_wheel_rpm: f32,
}

#[derive(Clone, Copy, Debug)]
struct ChangedGear {
    /// Its place in the game's table.
    record: usize,
    game: GearLine,
    ours: GearLine,
}

struct ChangedCar {
    vehicle: usize,
    transmission: usize,
    gears: Vec<ChangedGear>,
}

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum RatioError {
    #[error("transmission unreadable")]
    Unreadable,
    #[error("gear {0}'s line doesn't fit its top speed")]
    UnexpectedLine(usize),
    #[error("write failed")]
    Failed,
}

#[derive(Default)]
pub struct RealGearRatios {
    changed: Option<ChangedCar>,
    /// Not tried again on this car.
    failed_for: Option<usize>,
    /// The game's lines of the car last tried, reverse first.
    game_lines: Vec<GearLine>,
}

impl RealGearRatios {
    /// Once per tick, on the game thread. `vehicle`: the car to change, `None` for no car.
    /// Returns whether the ratios are real now, when that changed.
    ///
    /// # Errors
    ///
    /// Once per car, when its memory doesn't read as expected. The game's lines stay then.
    pub fn update(&mut self, vehicle: Option<usize>) -> Result<Option<bool>, RatioError> {
        if self.changed.as_ref().map(|car| car.vehicle) == vehicle {
            return Ok(None);
        }
        let restored = self.restore();
        let Some(vehicle) = vehicle else {
            self.failed_for = None;
            return Ok(restored.then_some(false));
        };
        if self.failed_for == Some(vehicle) {
            return Ok(None);
        }
        let result = self.change(vehicle);
        self.failed_for = result.is_err().then_some(vehicle);
        result.map(|()| Some(true))
    }

    /// The game's lines of the car last tried, for the log.
    pub fn game_lines(&self) -> String {
        let lines = self.game_lines.iter().enumerate().map(|(gear, line)| {
            let name = if gear == 0 {
                "R".to_string()
            } else {
                gear.to_string()
            };
            format!(
                "{name}: {:.0} rpm at 0, {:.3} rpm per wheel rpm, {:.0} to {:.0} rpm",
                line.standstill_rpm, line.rpm_per_wheel_rpm, line.min_rpm, line.max_rpm
            )
        });
        lines.collect::<Vec<_>>().join("; ")
    }

    fn change(&mut self, vehicle: usize) -> Result<(), RatioError> {
        let state = read_state(vehicle).ok_or(RatioError::Unreadable)?;
        let transmission = ptr_at(vehicle + TRANSMISSION).ok_or(RatioError::Unreadable)?;
        let n_forward_gears = state.gears().len();
        self.game_lines = (0..=n_forward_gears)
            .map(|gear| GearLine::read(gear_record(transmission, gear)))
            .collect();
        let gears = (1..=n_forward_gears)
            .map(|gear| {
                let record = gear_record(transmission, gear);
                let game = GearLine::read(record);
                let is_top_gear = gear == n_forward_gears && gear > 1;
                let max_rpm = if is_top_gear {
                    game.max_rpm.min(self.game_lines[gear - 1].max_rpm)
                } else {
                    game.max_rpm
                };
                let ours = game
                    .real_ratio(record, max_rpm)
                    .ok_or(RatioError::UnexpectedLine(gear))?;
                Ok(ChangedGear { record, game, ours })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let car = self.changed.insert(ChangedCar {
            vehicle,
            transmission,
            gears,
        });
        if car.write(|gear| (gear.game, gear.ours)) {
            Ok(())
        } else {
            self.restore();
            Err(RatioError::Failed)
        }
    }

    /// The game's lines again. Returns whether any were changed.
    fn restore(&mut self) -> bool {
        let Some(car) = self.changed.take() else {
            return false;
        };
        // Else the car is gone.
        if ptr_at(car.transmission + TRANSMISSION_VEHICLE) == Some(car.vehicle) {
            car.write(|gear| (gear.ours, gear.game));
        }
        true
    }
}

impl ChangedCar {
    /// `from_to`: the line that is there and the one to write. A line that is something else by
    /// now is left alone.
    fn write(&self, from_to: impl Fn(&ChangedGear) -> (GearLine, GearLine)) -> bool {
        self.gears.iter().all(|gear| {
            let (from, to) = from_to(gear);
            if GearLine::read(gear.record) != from {
                return true;
            }
            self.keep_wheel_speed(gear.record, from, to);
            to.write(gear.record)
        })
    }

    /// With the gear in, the game turns the wheels at what the line says for the engine speed, so
    /// that changes along with it.
    fn keep_wheel_speed(&self, record: usize, from: GearLine, to: GearLine) {
        let engaged = i32_at(self.transmission + ENGAGED_GEAR)
            .and_then(|gear| usize::try_from(gear).ok())
            .is_some_and(|gear| gear_record(self.transmission, gear) == record);
        let shifting = f32_at(self.transmission + SHIFT_TIMER) > 0.0;
        let state = engine::read(self.vehicle).filter(|state| state.engine_on);
        let (Some(state), Some(engine)) = (state, ptr_at(self.vehicle + ENGINE)) else {
            return;
        };
        if engaged && !shifting {
            let (idle_rpm, max_rpm) = state.range();
            let rpm = to.rpm_at(from.wheel_rpm_at(state.rpm));
            write(
                engine + ENGINE_RPM,
                &rpm.clamp(idle_rpm, max_rpm).to_le_bytes(),
            );
        }
    }
}

impl GearLine {
    fn read(record: usize) -> Self {
        Self {
            min_rpm: f32_at(record + GEAR_MIN_RPM),
            max_rpm: f32_at(record + GEAR_MAX_RPM),
            standstill_rpm: f32_at(record + GEAR_LINE_RPM),
            rpm_per_wheel_rpm: f32_at(record + GEAR_LINE_SLOPE),
        }
    }

    fn write(&self, record: usize) -> bool {
        [
            (GEAR_MIN_RPM, self.min_rpm),
            (GEAR_MAX_RPM, self.max_rpm),
            (GEAR_LINE_RPM, self.standstill_rpm),
            (GEAR_LINE_SLOPE, self.rpm_per_wheel_rpm),
        ]
        .into_iter()
        .all(|(offset, value)| write(record + offset, &value.to_le_bytes()))
    }

    /// The line from 0 rpm at a standstill to `max_rpm` at the gear's top speed. `None` if this
    /// one doesn't fit the rest of its `record`.
    fn real_ratio(&self, record: usize, max_rpm: f32) -> Option<Self> {
        let at = |offset| f32_at(record + offset);
        let max_wheel_rpm = at(GEAR_MAX_WHEEL_RPM);
        let (min_speed_m_s, max_speed_m_s) = (at(GEAR_MIN_SPEED), at(GEAR_MAX_SPEED));
        let fits = self.max_rpm > 0.0
            && max_rpm > 0.0
            && max_wheel_rpm > 0.0
            && max_speed_m_s > 0.0
            && self.rpm_per_wheel_rpm > 0.0
            && (self.rpm_at(max_wheel_rpm) - self.max_rpm).abs() <= self.max_rpm * MAX_LINE_ERROR;
        fits.then(|| Self {
            min_rpm: max_rpm * min_speed_m_s / max_speed_m_s,
            max_rpm,
            standstill_rpm: 0.0,
            rpm_per_wheel_rpm: max_rpm / max_wheel_rpm,
        })
    }

    fn rpm_at(&self, wheel_rpm: f32) -> f32 {
        self.standstill_rpm + self.rpm_per_wheel_rpm * wheel_rpm
    }

    fn wheel_rpm_at(&self, rpm: f32) -> f32 {
        (rpm - self.standstill_rpm) / self.rpm_per_wheel_rpm
    }
}

/// Reverse is 0.
fn gear_record(transmission: usize, gear: usize) -> usize {
    transmission + TRANSMISSION_GEARS + gear * GEAR_DATA_SIZE
}

#[cfg(test)]
mod tests {
    use super::super::offsets::{
        ENGINE_DISPLAY_RPM, ENGINE_MAX_RPM, ENGINE_MIN_RPM, ENGINE_ON, ENGINE_VEHICLE,
        GEAR_IS_REVERSE, GEAR_TORQUE_MUL, TARGET_GEAR, TRANSMISSION_GEAR_COUNT,
        TRANSMISSION_TIRE_RADIUS,
    };
    use super::*;

    const WHEEL_RPM_PER_M_S: f32 = 40.0;
    /// Speeds and engine speeds of the car driven on 2026-12-29: min and max.
    const GEARS: [((f32, f32), (f32, f32)); 3] = [
        ((0.0, 7.0), (0.0, 4600.0)),
        ((6.0, 13.0), (3220.0, 4600.0)),
        ((12.0, 18.0), (3348.0, 4650.0)),
    ];

    /// A car's memory, with only what is read and written.
    struct FakeCar {
        vehicle: Box<[u64; 0x200]>,
        transmission: Box<[u64; 0x40]>,
        engine: Box<[u64; 0x20]>,
    }

    impl FakeCar {
        /// In 2nd at 10 m/s.
        fn new() -> Self {
            let mut car = Self {
                vehicle: Box::new([0; 0x200]),
                transmission: Box::new([0; 0x40]),
                engine: Box::new([0; 0x20]),
            };
            car.vehicle[TRANSMISSION / 8] = car.transmission.as_ptr() as u64;
            car.vehicle[ENGINE / 8] = car.engine.as_ptr() as u64;
            car.transmission[TRANSMISSION_VEHICLE / 8] = car.address() as u64;
            car.engine[ENGINE_VEHICLE / 8] = car.address() as u64;

            let transmission = car.transmission_address();
            let int =
                |offset, value: i32| assert!(write(transmission + offset, &value.to_le_bytes()));
            int(TRANSMISSION_GEAR_COUNT, GEARS.len() as i32 + 1);
            int(TARGET_GEAR, 2);
            int(ENGAGED_GEAR, 2);
            int(TRANSMISSION_GEARS + GEAR_IS_REVERSE, 1);
            car.set(TRANSMISSION_TIRE_RADIUS, 0.23);
            car.set(SHIFT_TIMER, f32::MIN);
            for (i, ((min_speed, max_speed), (min_rpm, max_rpm))) in GEARS.into_iter().enumerate() {
                let record = TRANSMISSION_GEARS + (i + 1) * GEAR_DATA_SIZE;
                let slope = (max_rpm - min_rpm) / (max_speed - min_speed);
                for (offset, value) in [
                    (GEAR_MIN_SPEED, min_speed),
                    (GEAR_MAX_SPEED, max_speed),
                    (GEAR_MIN_RPM, min_rpm),
                    (GEAR_MAX_RPM, max_rpm),
                    (GEAR_TORQUE_MUL, 1.0),
                    (GEAR_MAX_WHEEL_RPM, max_speed * WHEEL_RPM_PER_M_S),
                    (GEAR_LINE_RPM, min_rpm - min_speed * slope),
                    (GEAR_LINE_SLOPE, slope / WHEEL_RPM_PER_M_S),
                ] {
                    car.set(record + offset, value);
                }
            }
            let rpm = car.line(2).rpm_at(10.0 * WHEEL_RPM_PER_M_S);
            for (offset, rpm) in [
                (ENGINE_RPM, rpm),
                (ENGINE_DISPLAY_RPM, rpm),
                (ENGINE_MIN_RPM, 800.0),
                (ENGINE_MAX_RPM, 5100.0),
            ] {
                write(car.engine_address() + offset, &rpm.to_le_bytes());
            }
            write(car.engine_address() + ENGINE_ON, &[1]);
            car
        }

        fn address(&self) -> usize {
            self.vehicle.as_ptr() as usize
        }

        fn transmission_address(&self) -> usize {
            self.vehicle[TRANSMISSION / 8] as usize
        }

        fn engine_address(&self) -> usize {
            self.vehicle[ENGINE / 8] as usize
        }

        fn set(&self, offset: usize, value: f32) {
            assert!(write(
                self.transmission_address() + offset,
                &value.to_le_bytes()
            ));
        }

        fn line(&self, gear: usize) -> GearLine {
            GearLine::read(gear_record(self.transmission_address(), gear))
        }

        fn lines(&self) -> Vec<GearLine> {
            (1..=GEARS.len()).map(|gear| self.line(gear)).collect()
        }

        fn engine_rpm(&self) -> f32 {
            f32_at(self.engine_address() + ENGINE_RPM)
        }
    }

    #[track_caller]
    fn assert_near(value: f32, expected: f32) {
        assert!((value - expected).abs() < 1.0, "{value}, not {expected}");
    }

    #[test]
    fn half_the_speed_is_half_the_engine_speed() {
        let car = FakeCar::new();
        let mut ratios = RealGearRatios::default();
        assert_eq!(ratios.update(Some(car.address())), Ok(Some(true)));
        // The top gear gets the engine speed of the one before.
        let max_rpms = [4600.0, 4600.0, 4600.0];
        let gears = GEARS.into_iter().zip(max_rpms);
        for (line, (((min_speed, max_speed), _), max_rpm)) in car.lines().into_iter().zip(gears) {
            let max_wheel_rpm = max_speed * WHEEL_RPM_PER_M_S;
            assert_near(line.rpm_at(max_wheel_rpm), max_rpm);
            assert_near(line.rpm_at(max_wheel_rpm / 2.0), max_rpm / 2.0);
            assert_near(line.rpm_at(min_speed * WHEEL_RPM_PER_M_S), line.min_rpm);
        }
        assert!(read_state(car.address()).is_some());
        assert_eq!(ratios.update(Some(car.address())), Ok(None));
    }

    #[test]
    fn the_log_has_the_games_lines_with_reverse() {
        let car = FakeCar::new();
        let mut ratios = RealGearRatios::default();
        ratios.update(Some(car.address())).unwrap();
        let text = ratios.game_lines();
        assert!(text.starts_with("R: "), "{text}");
        assert!(text.contains("2: 2037 rpm at 0"), "{text}");
    }

    #[test]
    fn shifting_up_into_the_top_gear_drops_the_revs() {
        let car = FakeCar::new();
        let record = TRANSMISSION_GEARS + 3 * GEAR_DATA_SIZE;
        // Its top speed is little over 2nd's 13 m/s, and the engine speed there far over.
        let (max_speed, max_rpm) = (14.0, 5600.0);
        let slope = (max_rpm - 3348.0) / (max_speed - 12.0);
        for (offset, value) in [
            (GEAR_MAX_SPEED, max_speed),
            (GEAR_MAX_RPM, max_rpm),
            (GEAR_MAX_WHEEL_RPM, max_speed * WHEEL_RPM_PER_M_S),
            (GEAR_LINE_RPM, 3348.0 - 12.0 * slope),
            (GEAR_LINE_SLOPE, slope / WHEEL_RPM_PER_M_S),
        ] {
            car.set(record + offset, value);
        }
        let game = car.lines();
        let mut ratios = RealGearRatios::default();
        ratios.update(Some(car.address())).unwrap();
        let shift_wheel_rpm = 13.0 * WHEEL_RPM_PER_M_S;
        assert!(car.line(3).rpm_at(shift_wheel_rpm) < car.line(2).rpm_at(shift_wheel_rpm));
        ratios.update(None).unwrap();
        assert_eq!(car.lines(), game);
    }

    #[test]
    fn switching_keeps_the_road_speed() {
        let car = FakeCar::new();
        let mut ratios = RealGearRatios::default();
        let before = car.engine_rpm();
        ratios.update(Some(car.address())).unwrap();
        assert_near(car.engine_rpm(), 4600.0 * 10.0 / 13.0);
        ratios.update(None).unwrap();
        assert_near(car.engine_rpm(), before);
    }

    #[test]
    fn the_lines_are_put_back() {
        let car = FakeCar::new();
        let other = FakeCar::new();
        let game = car.lines();
        let mut ratios = RealGearRatios::default();
        ratios.update(Some(car.address())).unwrap();
        assert_ne!(car.lines(), game);
        // Another car.
        assert_eq!(ratios.update(Some(other.address())), Ok(Some(true)));
        assert_eq!(car.lines(), game);
        assert_ne!(other.lines(), game);
        // Switched off.
        assert_eq!(ratios.update(None), Ok(Some(false)));
        assert_eq!(other.lines(), game);
        assert_eq!(ratios.update(None), Ok(None));
    }

    #[test]
    fn a_line_that_does_not_fit_is_left_alone() {
        let car = FakeCar::new();
        let record = TRANSMISSION_GEARS + 3 * GEAR_DATA_SIZE;
        car.set(record + GEAR_LINE_RPM, 2000.0);
        let before = car.lines();
        let mut ratios = RealGearRatios::default();
        assert_eq!(
            ratios.update(Some(car.address())),
            Err(RatioError::UnexpectedLine(3))
        );
        assert_eq!(car.lines(), before);
        // Said once.
        assert_eq!(ratios.update(Some(car.address())), Ok(None));
    }
}
