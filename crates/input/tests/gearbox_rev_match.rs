//! Rev matching as a whole, against the old gearbox.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, SeatWait, ShiftLift};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{ClutchMode, SlipState};
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::{RevMatch, RevMatchConfig, RevMatchInput, RevMatched};
use dryverpunk_input::gearbox::shifter::{Selection, Source};
use dryverpunk_input::gearbox::stall::StallCause;
use dryverpunk_logic::time::Rate;

mod common;
use common::avenger::{BANDS, RANGE, car};
use common::{LeverOrPaddle, Random, TICK, controls_with_instant_lever, lever_at};

/// The old gearbox rounded its wait to a millisecond, so once in a while a gear goes in a tick
/// apart.
const MAX_WAITS_APART: u32 = 20;

/// The old plugin's `write_gear`, `rev_match` and throttle, without the memory writes. Changed as
/// the owner decided: strict clutch (the lever's) turns off everything but the engine speeds, and
/// a revving engine is no exception to the wait. A gear that goes in too slow to match also clears
/// the time of the one before.
#[derive(Default)]
struct OldRevMatch {
    last_engaged: Option<i32>,
    pedal_out: bool,
    seat: SeatWait,
    rpm_rate: Rate,
    out_since: Option<Instant>,
    engaged_at: Option<Instant>,
    free: old::FreeRev,
    lift: ShiftLift,
    cut_at: Option<Instant>,
}

struct OldInput<'a> {
    /// 0 reverse, `None` neutral.
    selected: Option<i32>,
    /// -1 out.
    engaged: i32,
    strict: bool,
    clutch_in: bool,
    auto_clutch: bool,
    stalled: bool,
    slip: Option<SlipState>,
    throttle: f32,
    speed: f32,
    rpm: f32,
    config: &'a RevMatchConfig,
}

impl OldRevMatch {
    fn update(&mut self, input: &OldInput, now: Instant, dt: f32) -> RevMatched {
        let (idle, max) = RANGE;
        let matched = input
            .selected
            .filter(|g| *g >= 1 && input.speed >= old::REV_MATCH_SPEED && !input.stalled)
            .and_then(|g| old::matched_rpm(g, input.speed, &BANDS, RANGE));
        let share = (input.rpm - idle) / (max - idle);
        let rate = self.rpm_rate.update(Some(share), dt, 0.04);
        let error = matched.map(|m| old::rev_error(input.rpm, m, RANGE));

        let mut engaged = input.engaged;
        let mut preseat = false;
        let from_out = self.last_engaged == Some(-1) && !self.pedal_out;
        let down = self.last_engaged.is_some_and(|g| g > engaged);
        match error {
            Some(error) if engaged >= 1 && !input.strict && (down || from_out) => {
                let may_wait = self.seat.update(engaged, error, input.throttle, now);
                if may_wait && old::engine_off_the_gears_speed(error, rate) {
                    preseat = true;
                    engaged = -1;
                }
            }
            _ => self.seat.clear(),
        }
        self.pedal_out = input.clutch_in && engaged == -1;

        let engaging = engaged >= 1 && self.last_engaged != Some(engaged);
        self.last_engaged = Some(engaged);
        if engaged < 1 {
            self.engaged_at = None;
        }
        let free = input.config.free_rev
            && engaged == -1
            && !input.stalled
            && input.speed.abs() >= old::REV_MATCH_SPEED
            && input.clutch_in
            && input.selected.is_some();
        let out = engaged == -1 && input.selected.is_some();
        if !out {
            self.out_since = None;
        }
        let out_for = out.then(|| now - *self.out_since.get_or_insert(now));
        let clutch_cut = out_for.is_some_and(|t| t < Duration::from_millis(600));
        let free_rpm = self.free.update(free, input.rpm, input.throttle, RANGE, dt);
        if engaging {
            self.engaged_at = matched.map(|_| now);
        }
        let engaged_for = self.engaged_at.map(|t| now - t);
        let seating = engaged >= 1 && engaged_for.is_some_and(|t| t < Duration::from_millis(300));
        let settling =
            engaged_for.is_some_and(|t| t < input.config.max_throttle_cut_after_engaging);
        let lift = self.lift.update(
            input.selected,
            input.clutch_in,
            input.throttle,
            input.speed,
            now,
        );
        let auto_open = input.auto_clutch && !input.clutch_in;
        let over = (auto_open || clutch_cut || settling)
            && error.is_some_and(|e| e > old::REV_MATCH_MARGIN);
        // Only set with the gear in.
        let slipping = engaged >= 1
            && input
                .slip
                .is_some_and(|slip| slip.slipping && !slip.engine_near_stall);
        if !free && !slipping && !input.strict && (over || lift) {
            self.cut_at = Some(now);
        }
        let scale = self.cut_at.map_or(1.0, |t| {
            ((now - t).as_secs_f32() / Duration::from_millis(100).as_secs_f32()).clamp(0.0, 1.0)
        });
        let blip = if preseat && free_rpm.is_none() {
            error.map_or(0.0, |e| old::blip_throttle(e, rate))
        } else {
            0.0
        };

        let fresh = engaged >= 1 && engaged_for.is_some_and(|t| t < Duration::from_millis(1000));
        let pulls = input.config.clutch_pull && input.slip.is_none() && fresh;
        RevMatched {
            gear_waits: preseat,
            shift_rpm: free_rpm.or(matched.filter(|_| seating || preseat)),
            engine_rpm: matched.filter(|_| pulls).and_then(|m| {
                old::clutch_pull(input.rpm, m, old::REV_MATCH_MARGIN, 1.0, RANGE, dt)
            }),
            throttle: (input.throttle * scale).max(blip),
        }
    }
}

fn same(new: &RevMatched, old: &RevMatched) -> bool {
    let near = |new: Option<f32>, old: Option<f32>| match (new, old) {
        (Some(new), Some(old)) => (new - old).abs() < 0.05,
        (new, old) => new == old,
    };
    near(new.shift_rpm, old.shift_rpm)
        && near(new.engine_rpm, old.engine_rpm)
        && (new.throttle - old.throttle).abs() < 1e-3
}

#[derive(Debug, Default)]
struct Seen {
    waits: u32,
    revs_up: u32,
    cut: u32,
    free_revs: u32,
    pulls: u32,
    writes_matched_rpm: u32,
}

fn drive(clutch_mode: ClutchMode, free_rev: bool, own_clutch: bool) -> Seen {
    let config = RevMatchConfig {
        free_rev,
        ..RevMatchConfig::default()
    };
    let mut rev_match = RevMatch::default();
    let mut old_rev_match = OldRevMatch::default();
    let mut car = car();
    let mut raw = RawControls::default();
    let mut controls = Controls::default();
    let mut random = Random::new();
    let start = Instant::now();
    let mut gear = Gear::Neutral;
    let mut rpm = RANGE.0;
    let (mut acceleration, mut rev_rate) = (0.0, 0.0);
    let mut seen = Seen::default();
    let mut waits_apart = 0;
    let mut dt = 0.0;

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(50) == 0 {
            gear = random.gear();
        }
        if random.below(60) == 0 {
            raw.clutch = AxisRange::PEDAL.value_at((random.below(3) / 2) as f32);
        }
        if random.below(40) == 0 {
            // Not 0.1 itself, where rounding decides.
            let throttle = [0.0, 0.0, 0.05, 0.12, 0.5, 1.0][random.below(6) as usize];
            raw.throttle = AxisRange::PEDAL.value_at(throttle);
        }
        if random.below(60) == 0 {
            acceleration = random.share() * 0.4 - 0.2;
        }
        car.motion.speed_m_s = (car.motion.speed_m_s + acceleration).clamp(-6.0, 45.0);
        if random.below(20) == 0 {
            rev_rate = random.share() * 400.0 - 200.0;
        }
        if random.below(80) == 0 {
            rpm = RANGE.0 + random.share() * (RANGE.1 - RANGE.0);
        }
        rpm = (rpm + rev_rate).clamp(RANGE.0, RANGE.1);
        car.engine.rpm = Some(rpm);
        controls.update(&raw, now);

        let clutch = &mut car.drivetrain.clutch;
        clutch.disengaged_by_pedal = controls.clutch.pressed();
        if random.below(80) == 0 {
            clutch.disengaged_automatically =
                clutch_mode != ClutchMode::Strict && random.below(3) == 0;
        }
        if own_clutch && random.below(40) == 0 {
            clutch.slip_state = Some(SlipState {
                slipping: random.below(2) == 0,
                engine_near_stall: random.below(4) == 0,
                stalled_engine: false,
            });
        }
        if own_clutch {
            clutch.slip_state.get_or_insert_default();
        }
        if random.below(400) == 0 {
            let stall = Some(StallCause::Speed);
            let engine = &mut car.engine.simulated;
            engine.update(stall, false, &controls, false, clutch_mode, now);
        } else if random.below(60) == 0 {
            car.engine.simulated.restart();
        }
        car.drivetrain.gearbox.current_gear = gear;

        let running = car.engine.simulated.running();
        let game_gear = Some(gear)
            .filter(|gear| running && !car.clutch().disengaged() && *gear != Gear::Neutral);
        let source = if clutch_mode == ClutchMode::DualClutch {
            Source::Paddles
        } else {
            Source::Lever
        };
        let new = rev_match.update(
            &RevMatchInput {
                selection: Selection { gear, source },
                game_gear,
                clutch_mode,
                controls: &controls,
                car: &car,
            },
            &config,
            now,
        );
        let as_number = |gear: Gear| match gear {
            Gear::Neutral => -1,
            Gear::Reverse => 0,
            Gear::Forward(gear) => i32::from(gear),
        };
        let old = old_rev_match.update(
            &OldInput {
                selected: Some(as_number(gear)).filter(|gear| *gear >= 0),
                engaged: game_gear.map_or(-1, as_number),
                strict: clutch_mode == ClutchMode::Strict,
                clutch_in: controls.clutch.pressed(),
                auto_clutch: car.drivetrain.clutch.disengaged_automatically,
                stalled: !running,
                slip: car.drivetrain.clutch.slip_state,
                throttle: controls.throttle.position(),
                speed: car.motion.speed_m_s,
                rpm,
                config: &config,
            },
            now,
            dt,
        );
        dt = TICK.as_secs_f32();
        if new.gear_waits != old.gear_waits {
            waits_apart += 1;
            rev_match = RevMatch::default();
            old_rev_match = OldRevMatch::default();
            dt = 0.0;
            continue;
        }
        assert!(
            same(&new, &old),
            "tick {tick}, {clutch_mode:?}, {gear:?} at {} m/s, {rpm} RPM, {raw:?}:\n{new:?}, was\n{old:?}",
            car.motion.speed_m_s
        );

        let driver_throttle = controls.throttle.position();
        seen.waits += u32::from(new.gear_waits);
        seen.revs_up += u32::from(new.throttle > driver_throttle);
        seen.cut += u32::from(new.throttle < driver_throttle);
        let free_revving = controls.clutch.pressed() && new.shift_rpm.is_some();
        seen.free_revs += u32::from(free_revving);
        seen.writes_matched_rpm += u32::from(!free_revving && new.shift_rpm.is_some());
        seen.pulls += u32::from(new.engine_rpm.is_some());
    }
    assert!(waits_apart < MAX_WAITS_APART, "{waits_apart}");
    println!(
        "{waits_apart} apart, {clutch_mode:?}, free rev {free_rev}, own clutch {own_clutch}: {seen:?}"
    );
    seen
}

#[test]
fn matches_revs_as_before() {
    for clutch_mode in [ClutchMode::Assisted, ClutchMode::DualClutch] {
        for free_rev in [false, true] {
            for own_clutch in [false, true] {
                let seen = drive(clutch_mode, free_rev, own_clutch);
                assert!(
                    [seen.waits, seen.revs_up, seen.cut, seen.writes_matched_rpm]
                        .iter()
                        .all(|n| *n > 500)
                );
                assert_eq!(seen.free_revs > 500, free_rev);
                assert_eq!(seen.pulls > 500, !own_clutch);
            }
        }
    }
}

#[test]
fn strict_clutch_leaves_the_throttle_and_the_gears_to_the_driver() {
    let seen = drive(ClutchMode::Strict, true, false);
    assert_eq!((seen.waits, seen.revs_up, seen.cut), (0, 0, 0));
    assert!(
        [seen.writes_matched_rpm, seen.free_revs, seen.pulls]
            .iter()
            .all(|n| *n > 500)
    );
}

/// The lever goes into 3rd from neutral, with the engine idling at 24 m/s.
fn into_third(config: DrivetrainConfig, car: &mut Car) -> [Option<Gear>; 40] {
    let mut control = DrivetrainControl::new(config, Box::new(LeverOrPaddle));
    let mut controls = controls_with_instant_lever();
    let mut now = Instant::now();
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(RANGE.0);
    controls.update(&lever_at(Gear::Neutral), now);
    control.update(&controls, car, false, now);
    [(); 40].map(|()| {
        now += TICK;
        controls.update(&lever_at(Gear::Forward(3)), now);
        let decision = control.update(&controls, car, false, now);
        let waits = decision.game_gear.is_none();
        assert_eq!(decision.throttle > 0.0, waits, "it revs up meanwhile");
        decision.game_gear
    })
}

#[test]
fn a_gear_waits_for_the_engine_and_then_goes_in() {
    let gears = into_third(DrivetrainConfig::default(), &mut car());
    assert_eq!(gears.first(), Some(&None));
    assert_eq!(gears.last(), Some(&Some(Gear::Forward(3))));
}

#[test]
fn a_gear_goes_in_at_once_with_rev_matching_off() {
    let mut config = DrivetrainConfig::default();
    config.rev_match.enabled = false;
    let gears = into_third(config, &mut car());
    assert_eq!(gears, [Some(Gear::Forward(3)); 40]);
}

#[test]
fn a_stalled_engine_gets_no_throttle() {
    let mut control = DrivetrainControl::new(DrivetrainConfig::default(), Box::new(LeverOrPaddle));
    let mut controls = Controls::default();
    let mut car = car();
    let now = Instant::now();
    let raw = RawControls {
        throttle: AxisRange::PEDAL.value_at(1.0),
        ..RawControls::default()
    };
    controls.update(&raw, now);
    assert_eq!(
        control.update(&controls, &mut car, false, now).throttle,
        1.0
    );

    let stall = Some(StallCause::StoppedInGear);
    let engine = &mut car.engine.simulated;
    engine.update(stall, false, &controls, false, ClutchMode::Assisted, now);
    let still_stalling = now + TICK;
    let long_after = now + Duration::from_secs(5);
    engine.update(
        stall,
        false,
        &controls,
        false,
        ClutchMode::Assisted,
        long_after,
    );
    let decision = control.update(&controls, &mut car, false, still_stalling);
    assert_eq!(decision.throttle, 0.0);
}
