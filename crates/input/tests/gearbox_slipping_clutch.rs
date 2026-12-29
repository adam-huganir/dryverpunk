//! When the mod's own clutch works the gear, against the old gearbox, on random drives.

use std::time::Instant;

use dryverpunk_core::gearbox as old;
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{ClutchConfig, SlipState};
use dryverpunk_input::gearbox::control::{Decision, DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::shifter::Source;

mod common;
use common::avenger::{RANGE, car};
use common::{LeverOrPaddle, Random, TICK, controls_with_instant_lever, gates_in, lever_at};

/// The old plugin's constant.
const SLIP_OPEN: f32 = 0.02;

fn control(slips: bool) -> DrivetrainControl {
    let config = DrivetrainConfig {
        clutch: ClutchConfig {
            slips,
            ..ClutchConfig::default()
        },
        ..DrivetrainConfig::default()
    };
    DrivetrainControl::new(config, Box::new(LeverOrPaddle))
}

/// The clutch part of the old plugin's `write_gear`.
#[derive(Default)]
struct OldClutch {
    last_engaged: Option<Gear>,
    pedal_out: bool,
    from_pedal: bool,
}

impl OldClutch {
    /// The engaged gear, and the engagement given to the hook.
    fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        decision: &Decision,
    ) -> (Option<Gear>, Option<f32>) {
        let gear = car.drivetrain.gearbox.current_gear;
        let clutch_in = controls.clutch.pressed();
        let auto_clutch = car.drivetrain.clutch.disengaged_automatically;
        let running = car.engine.simulated.running();
        let mut engaged = Some(gear)
            .filter(|gear| *gear != Gear::Neutral && running && !car.clutch().disengaged());
        let waits = engaged.is_some() && decision.game_gear.is_none();
        if waits {
            engaged = None;
        }
        let share = old::clutch_share(
            controls.clutch.position(),
            controls.clutch.config.press_point,
        );
        let works = gear.forward().is_some()
            && running
            && !decision.holding
            && !auto_clutch
            && !waits
            && (engaged.is_some() || clutch_in);
        let mut hooked = None;
        if works {
            if share <= SLIP_OPEN {
                engaged = None;
            } else {
                engaged = Some(gear);
                if self.last_engaged != engaged {
                    self.from_pedal = self.pedal_out;
                }
                self.from_pedal |= share < 1.0 || decision.selection.source == Source::Lever;
                hooked = self.from_pedal.then_some(share);
            }
        }
        self.pedal_out = clutch_in && engaged.is_none();
        self.last_engaged = engaged;
        (engaged, hooked)
    }
}

#[test]
fn it_works_the_gears_as_before() {
    let mut control = control(true);
    let mut old_clutch = OldClutch::default();
    let mut car = car();
    let mut raw = lever_at(Gear::Neutral);
    let mut controls = controls_with_instant_lever();
    let mut random = Random::new();
    let start = Instant::now();
    let (mut target, mut acceleration) = (0.0_f32, 0.0_f32);
    let mut pedal = 0.0_f32;
    let (mut lever, mut paddles, mut in_while_pressed, mut game_clutch) = (0, 0, 0, 0);
    let (mut held, mut waited) = (0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            raw.shifter = gates_in(random.gear());
        }
        if random.below(200) == 0 {
            raw.paddle_up = 1 - raw.paddle_up;
        }
        if random.below(30) == 0 {
            target = [0.0, 1.0, random.share()][random.below(3) as usize];
        }
        // Slowly, or in one tick.
        let step = if random.below(20) == 0 { 1.0 } else { 0.03 };
        pedal += (target - pedal).clamp(-step, step);
        raw.clutch = AxisRange::PEDAL.value_at(pedal);
        if random.below(60) == 0 {
            raw.throttle = AxisRange::PEDAL.value_at(random.below(2) as f32);
        }
        if random.below(80) == 0 {
            raw.brake = AxisRange::PEDAL.value_at([0.0, 0.0, 0.3, 1.0][random.below(4) as usize]);
        }
        raw.start = i32::from(random.below(20) == 0);
        if random.below(60) == 0 {
            acceleration = random.share() * 0.4 - 0.2;
        }
        car.motion.speed_m_s = (car.motion.speed_m_s + acceleration).clamp(0.0, 30.0);
        if random.below(30) == 0 {
            car.engine.rpm = Some(RANGE.0 + random.share() * (RANGE.1 - RANGE.0));
        }
        car.drivetrain.clutch.slip_state = Some(SlipState {
            slipping: random.below(2) == 0,
            engine_near_stall: random.below(20) == 0,
            stalled_engine: random.below(400) == 0,
        });
        controls.update(&raw, now);

        let decision = control.update(&controls, &mut car, false, now);
        let (engaged, engagement) = old_clutch.update(&controls, &car, &decision);
        let at = format!(
            "tick {tick} at {} m/s, {:?}, {raw:?}",
            car.motion.speed_m_s, decision.selection
        );
        assert_eq!(decision.game_gear, engaged, "{at}");
        assert_eq!(
            decision.clutch_engagement.is_some(),
            engagement.is_some(),
            "{at}"
        );
        if let (Some(new), Some(old)) = (decision.clutch_engagement, engagement) {
            assert!((new - old).abs() < 1e-5, "{new}, was {old}, {at}");
        }

        let from_lever = decision.selection.source == Source::Lever;
        lever += u32::from(engagement.is_some() && from_lever);
        paddles += u32::from(engagement.is_some() && !from_lever);
        in_while_pressed += u32::from(engaged.is_some() && controls.clutch.pressed());
        game_clutch += u32::from(engaged.is_some() && engagement.is_none());
        held += u32::from(decision.holding);
        waited += u32::from(old_clutch.last_engaged.is_none() && decision.throttle > 0.0);
    }
    println!(
        "lever {lever}, paddles {paddles}, in while pressed {in_while_pressed}, the game's {game_clutch}, held {held}, throttle with the gear out {waited}"
    );
    assert!(
        [lever, paddles, in_while_pressed, game_clutch, held, waited]
            .iter()
            .all(|n| *n > 500)
    );
}

/// Where the pedal is when 1st goes in, let up slowly from a stop.
fn pedal_when_first_goes_in(slips: bool) -> f32 {
    let mut control = control(slips);
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let mut now = Instant::now();
    (0..=100)
        .rev()
        .map(|percent| percent as f32 / 100.0)
        .find(|pedal| {
            now += TICK;
            let raw = RawControls {
                clutch: AxisRange::PEDAL.value_at(*pedal),
                ..lever_at(Gear::Forward(1))
            };
            controls.update(&raw, now);
            control.update(&controls, &mut car, false, now).game_gear == Some(Gear::Forward(1))
        })
        .expect("1st goes in")
}

#[test]
fn a_slipping_clutch_takes_the_gear_earlier() {
    let (slipping, open_or_closed) = (
        pedal_when_first_goes_in(true),
        pedal_when_first_goes_in(false),
    );
    assert!((0.67..0.7).contains(&slipping), "{slipping}");
    assert!((0.4..0.43).contains(&open_or_closed), "{open_or_closed}");
}

#[test]
fn a_dropped_clutch_slips_before_it_can_stall() {
    let mut control = control(true);
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let now = Instant::now();
    // 3rd at a speed that would stall it.
    car.motion.speed_m_s = 2.0;
    car.engine.rpm = Some(RANGE.0);
    let pressed = RawControls {
        clutch: AxisRange::PEDAL.value_at(1.0),
        ..lever_at(Gear::Forward(3))
    };
    controls.update(&pressed, now);
    control.update(&controls, &mut car, false, now);

    let released = lever_at(Gear::Forward(3));
    controls.update(&released, now + TICK);
    let decision = control.update(&controls, &mut car, false, now + TICK);
    assert!(car.engine.simulated.running());
    assert_eq!(decision.clutch_engagement, Some(1.0));
    assert!(car.clutch().slipping());
}
