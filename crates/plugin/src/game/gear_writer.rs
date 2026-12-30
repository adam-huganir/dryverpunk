//! Writes the new gearbox's decisions into the player's car
//! (docs/internals/memory-layout.md#transmission).

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::Decision;

use super::mem::{f32_at, i32_at, ptr_at, write};
use super::offsets::{
    ENGAGED_GEAR, ENGINE, ENGINE_RPM, SHIFT_RPM, SHIFT_TIMER, TARGET_GEAR, TRANSMISSION,
    TRANSMISSION_VEHICLE,
};
use super::transmission::read_state;
use super::{clutch_hook, engine};

/// What reads as an engine speed. Anything else means the memory isn't what we think it is.
const PLAUSIBLE_RPM: std::ops::RangeInclusive<f32> = 0.0..=30_000.0;
/// The engine's own speed may be this far outside its range, as a share of it.
const ENGINE_RPM_MARGIN: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum WriteError {
    #[error("transmission unreadable")]
    Unreadable,
    #[error("the car has no gear {0}")]
    NoSuchGear(Gear),
    #[error("write failed")]
    Failed,
}

/// Where the last gears went, to hand them back to the game.
#[derive(Clone, Copy, Debug)]
struct Written {
    vehicle: usize,
    transmission: usize,
    last_non_neutral_gear: Gear,
}

#[derive(Default)]
pub struct GearWriter {
    written: Option<Written>,
}

impl GearWriter {
    /// Once per tick, on the game thread.
    ///
    /// # Errors
    ///
    /// When the car's memory doesn't read as expected. The gears are the game's again then.
    pub fn write(&mut self, vehicle: usize, decision: &Decision) -> Result<(), WriteError> {
        let result = self.write_gears(vehicle, decision);
        if result.is_err() {
            self.release();
            return result;
        }
        if let Some(rpm) = decision.engine_rpm {
            write_engine_rpm(vehicle, rpm);
        }
        result
    }

    /// The gears are the game's again: switched off, out of the car or out of focus.
    pub fn release(&mut self) {
        clutch_hook::release();
        let Some(written) = self.written.take() else {
            return;
        };
        let transmission = written.transmission;
        if ptr_at(transmission + TRANSMISSION_VEHICLE) != Some(written.vehicle) {
            return;
        }
        let gears = i32_at(transmission + TARGET_GEAR).zip(i32_at(transmission + ENGAGED_GEAR));
        let Some((target, engaged)) = gears else {
            return;
        };
        let new_target = release_target_gear(
            target,
            engaged,
            f32_at(transmission + SHIFT_TIMER),
            written.last_non_neutral_gear.into_game_int(),
        );
        if let Some(new_target) = new_target {
            write(transmission + TARGET_GEAR, &new_target.to_le_bytes());
        }
    }

    fn write_gears(&mut self, vehicle: usize, decision: &Decision) -> Result<(), WriteError> {
        // Checks the pointers, and that the gears in there read as gears.
        let state = read_state(vehicle).ok_or(WriteError::Unreadable)?;
        let transmission = ptr_at(vehicle + TRANSMISSION).ok_or(WriteError::Unreadable)?;
        let gears = [Some(decision.last_non_neutral_gear), decision.game_gear];
        for gear in gears.into_iter().flatten() {
            if gear.into_game_int() > state.forward_count() {
                return Err(WriteError::NoSuchGear(gear));
            }
        }

        // The clutch slips from the gear's first physics step on.
        if let Some(engagement) = decision.clutch_engagement {
            clutch_hook::engage(engagement);
        }
        for (offset, gear) in gear_writes(decision) {
            if !write(transmission + offset, &gear.to_le_bytes()) {
                return Err(WriteError::Failed);
            }
        }
        if decision.clutch_engagement.is_none() {
            clutch_hook::release();
        }
        if let Some(rpm) = decision.shift_rpm
            && PLAUSIBLE_RPM.contains(&f32_at(transmission + SHIFT_RPM))
        {
            write(transmission + SHIFT_RPM, &rpm.to_le_bytes());
        }

        self.written = Some(Written {
            vehicle,
            transmission,
            last_non_neutral_gear: decision.last_non_neutral_gear,
        });
        Ok(())
    }
}

/// The target and the engaged gear, in the order to write them. The game reads its gear table at
/// the target gear, so that is never neutral with a gear engaged, not even between the two.
fn gear_writes(decision: &Decision) -> [(usize, i32); 2] {
    let target = decision.target_gear();
    if target == Gear::Neutral {
        let neutral = target.into_game_int();
        return [(ENGAGED_GEAR, neutral), (TARGET_GEAR, neutral)];
    }
    let engaged = decision.game_gear.unwrap_or(Gear::Neutral);
    [
        (TARGET_GEAR, target.into_game_int()),
        (ENGAGED_GEAR, engaged.into_game_int()),
    ]
}

/// Only over a speed the engine can have.
fn write_engine_rpm(vehicle: usize, rpm: f32) {
    let (Some(state), Some(engine)) = (engine::read(vehicle), ptr_at(vehicle + ENGINE)) else {
        return;
    };
    let (idle_rpm, max_rpm) = state.range();
    let possible = idle_rpm * (1.0 - ENGINE_RPM_MARGIN)..=max_rpm * (1.0 + ENGINE_RPM_MARGIN);
    if possible.contains(&f32_at(engine + ENGINE_RPM)) {
        write(engine + ENGINE_RPM, &rpm.to_le_bytes());
    }
}

/// Target gear to write when the manual gearbox stops writing after an active tick.
///
/// In vanilla idle neutral (`engaged == -1 && shift_timer <= 0`, matching
/// `Transmission::IsNeutralIdle`), `Engine::Update` skips `gears[targetGear]`, while
/// `Transmission::ChangeGear` rejects any shift whose `requestedGear == targetGear`. Resetting
/// `targetGear` to `-1` lets the automatic shift into 1st (or the speed-matched gear) at once.
/// Outside idle neutral, never leave `targetGear == -1` where `Engine::Update` could index
/// `gears[-1]`.
fn release_target_gear(target: i32, engaged: i32, shift_timer: f32, last_gear: i32) -> Option<i32> {
    let neutral_idle = engaged == -1 && shift_timer.is_finite() && shift_timer <= 0.0;
    if neutral_idle {
        (target != -1).then_some(-1)
    } else if target == -1 {
        Some(last_gear)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use dryverpunk_input::gearbox::shifter::{Selection, Source};

    use super::super::offsets::{
        ENGINE_DISPLAY_RPM, ENGINE_MAX_RPM, ENGINE_MIN_RPM, ENGINE_ON, ENGINE_VEHICLE,
        GEAR_DATA_SIZE, GEAR_IS_REVERSE, GEAR_MAX_RPM, GEAR_MAX_SPEED, GEAR_MIN_RPM,
        GEAR_TORQUE_MUL, PREV_GEAR, TRANSMISSION_GEAR_COUNT, TRANSMISSION_GEARS,
        TRANSMISSION_TIRE_RADIUS,
    };
    use super::*;

    const N_FORWARD_GEARS: i32 = 5;

    /// A car's memory, with only what is read and written.
    struct FakeCar {
        vehicle: Box<[u64; 0x200]>,
        transmission: Box<[u64; 0x40]>,
        engine: Box<[u64; 0x20]>,
    }

    impl FakeCar {
        /// In 2nd, at idle.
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

            car.set_gear(TRANSMISSION_GEAR_COUNT, N_FORWARD_GEARS + 1);
            car.set_gears(2, 2);
            car.set_gear(PREV_GEAR, 1);
            car.set(TRANSMISSION_TIRE_RADIUS, 0.34);
            car.set(SHIFT_TIMER, f32::MIN);
            car.set(SHIFT_RPM, 1000.0);
            car.set_gear(TRANSMISSION_GEARS + GEAR_IS_REVERSE, 1);
            for gear in 1..=N_FORWARD_GEARS as usize {
                let record = TRANSMISSION_GEARS + gear * GEAR_DATA_SIZE;
                car.set(record + GEAR_MAX_SPEED, 12.0 * gear as f32);
                car.set(record + GEAR_MIN_RPM, 800.0);
                car.set(record + GEAR_MAX_RPM, 7000.0);
                car.set(record + GEAR_TORQUE_MUL, 1.0);
            }
            for (offset, rpm) in [
                (ENGINE_RPM, 800.0_f32),
                (ENGINE_DISPLAY_RPM, 800.0),
                (ENGINE_MIN_RPM, 800.0),
                (ENGINE_MAX_RPM, 7000.0),
            ] {
                write(car.engine_address() + offset, &rpm.to_le_bytes());
            }
            write(car.engine_address() + ENGINE_ON, &[1]);
            assert!(read_state(car.address()).is_some());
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
            write(self.transmission_address() + offset, &value.to_le_bytes());
        }

        fn set_gear(&self, offset: usize, gear: i32) {
            write(self.transmission_address() + offset, &gear.to_le_bytes());
        }

        fn set_gears(&self, target: i32, engaged: i32) {
            self.set_gear(TARGET_GEAR, target);
            self.set_gear(ENGAGED_GEAR, engaged);
        }

        /// Target and engaged.
        fn gears(&self) -> (i32, i32) {
            let state = read_state(self.address()).expect("a readable transmission");
            (state.target_gear, state.engaged_gear)
        }

        fn shift_rpm(&self) -> f32 {
            f32_at(self.transmission_address() + SHIFT_RPM)
        }

        fn engine_rpm(&self) -> f32 {
            f32_at(self.engine_address() + ENGINE_RPM)
        }
    }

    fn decision(last_gear: Gear, game_gear: Option<Gear>, holding: bool) -> Decision {
        Decision {
            selection: Selection {
                gear: last_gear,
                source: Source::Lever,
            },
            game_gear,
            clutch_engagement: None,
            shift_rpm: None,
            engine_rpm: None,
            throttle: 0.0,
            last_non_neutral_gear: last_gear,
            refused: None,
            refusal_buzz: false,
            holding,
            started_by: None,
            shift_cue: None,
        }
    }

    fn in_gear(gear: Gear) -> Decision {
        decision(gear, Some(gear), false)
    }

    fn out_of_gear(last_gear: Gear) -> Decision {
        decision(last_gear, None, false)
    }

    #[test]
    fn it_writes_the_gears() {
        let car = FakeCar::new();
        let mut writer = GearWriter::default();
        for (decision, gears) in [
            (in_gear(Gear::Forward(3)), (3, 3)),
            (out_of_gear(Gear::Forward(3)), (3, -1)),
            (in_gear(Gear::Reverse), (0, 0)),
            (decision(Gear::Forward(1), None, true), (-1, -1)),
            (in_gear(Gear::Forward(1)), (1, 1)),
        ] {
            assert_eq!(writer.write(car.address(), &decision), Ok(()));
            assert_eq!(car.gears(), gears, "{decision:?}");
        }
    }

    #[test]
    fn the_target_is_never_neutral_with_a_gear_engaged() {
        let decisions = [
            in_gear(Gear::Forward(2)),
            in_gear(Gear::Reverse),
            out_of_gear(Gear::Forward(2)),
            decision(Gear::Forward(2), None, true),
            // Doesn't happen, but it would crash the game.
            decision(Gear::Forward(2), Some(Gear::Forward(2)), true),
        ];
        for before in &decisions {
            for after in &decisions {
                let mut gears = std::collections::HashMap::from(gear_writes(before));
                for (offset, gear) in gear_writes(after) {
                    gears.insert(offset, gear);
                    assert!(
                        gears[&TARGET_GEAR] != -1 || gears[&ENGAGED_GEAR] == -1,
                        "{gears:?} from {before:?} to {after:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn it_writes_the_engine_speeds_only_over_engine_speeds() {
        let car = FakeCar::new();
        let mut writer = GearWriter::default();
        let matched = Decision {
            shift_rpm: Some(3000.0),
            engine_rpm: Some(3100.0),
            ..in_gear(Gear::Forward(2))
        };
        writer.write(car.address(), &matched).unwrap();
        assert_eq!((car.shift_rpm(), car.engine_rpm()), (3000.0, 3100.0));

        car.set(SHIFT_RPM, -5.0);
        write(car.engine_address() + ENGINE_RPM, &20_000_f32.to_le_bytes());
        writer.write(car.address(), &matched).unwrap();
        assert_eq!((car.shift_rpm(), car.engine_rpm()), (-5.0, 20_000.0));
    }

    #[test]
    fn it_leaves_memory_it_does_not_know_alone() {
        let mut writer = GearWriter::default();
        let third = in_gear(Gear::Forward(3));
        assert_eq!(writer.write(0, &third), Err(WriteError::Unreadable));

        let car = FakeCar::new();
        let sixth = in_gear(Gear::Forward(6));
        assert_eq!(
            writer.write(car.address(), &sixth),
            Err(WriteError::NoSuchGear(Gear::Forward(6)))
        );
        assert_eq!(car.gears(), (2, 2));

        car.set_gear(ENGAGED_GEAR, 77);
        assert_eq!(
            writer.write(car.address(), &third),
            Err(WriteError::Unreadable)
        );
        assert_eq!(i32_at(car.transmission_address() + ENGAGED_GEAR), Some(77));
    }

    #[test]
    fn released_the_game_can_shift_again() {
        let car = FakeCar::new();
        let mut writer = GearWriter::default();
        // Neutral: the game wouldn't shift into the target gear it is in already.
        writer
            .write(car.address(), &out_of_gear(Gear::Forward(1)))
            .unwrap();
        writer.release();
        assert_eq!(car.gears(), (-1, -1));

        // In gear, it stays in.
        writer
            .write(car.address(), &in_gear(Gear::Forward(3)))
            .unwrap();
        writer.release();
        assert_eq!(car.gears(), (3, 3));

        // Only what it wrote.
        car.set_gears(3, -1);
        writer.release();
        assert_eq!(car.gears(), (3, -1));
    }

    #[test]
    fn release_target_gear_clears_idle_neutral_and_guards_non_idle() {
        // Manual neutral (target=1, engaged=-1, idle shift timer) -> reset target to -1 so
        // Transmission::ChangeGear(1) isn't rejected.
        assert_eq!(release_target_gear(1, -1, -f32::MAX, 1), Some(-1));
        assert_eq!(release_target_gear(3, -1, 0.0, 3), Some(-1));
        // Standstill hold (already target=-1, engaged=-1, idle timer) -> keep -1.
        assert_eq!(release_target_gear(-1, -1, -f32::MAX, 1), None);
        // Active gear engaged -> leave untouched.
        assert_eq!(release_target_gear(3, 3, -f32::MAX, 3), None);
        // Never leave target=-1 if engaged != -1 or a shift timer is active / unreadable.
        assert_eq!(release_target_gear(-1, 1, -f32::MAX, 1), Some(1));
        assert_eq!(release_target_gear(-1, -1, 0.15, 2), Some(2));
        assert_eq!(release_target_gear(-1, -1, f32::NAN, 1), Some(1));
        // Active or unreadable timer with non-neutral target -> leave untouched.
        assert_eq!(release_target_gear(1, -1, 0.15, 1), None);
        assert_eq!(release_target_gear(1, -1, f32::NAN, 1), None);
    }
}
