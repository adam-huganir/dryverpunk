//! The clutch pulling the engine up to a gear, against the old gearbox.

use dryverpunk_core::gearbox as old;
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::rev_match::ClutchPull;

mod common;
use common::Random;
use common::avenger::{BANDS, RANGE, car};

const CLUTCH_CLOSED: f32 = 1.0;

#[test]
fn pulls_as_before() {
    let clutch_pull = ClutchPull::default();
    let mut car = car();
    let mut random = Random::new();
    let (mut pulled, mut all_the_way, mut left_alone) = (0, 0, 0);

    for _ in 0..500_000 {
        let gear = random.below(7) as u8 + 1;
        let speed_m_s = random.share() * 45.0;
        let rpm = random.share() * 9000.0;
        let dt = [0.0, 0.005, 0.016, 0.033, 0.3][random.below(5) as usize];
        car.drivetrain.gearbox.current_gear = Gear::Forward(gear);
        car.motion.speed_m_s = speed_m_s;
        car.engine.rpm = Some(rpm);

        let matched = old::matched_rpm(i32::from(gear), speed_m_s, &BANDS, RANGE)
            .expect("the Avenger's gears are known");
        let old = old::clutch_pull(
            rpm,
            matched,
            old::REV_MATCH_MARGIN,
            CLUTCH_CLOSED,
            RANGE,
            dt,
        );
        let new = clutch_pull.rpm(&car, dt);
        let same = match (new, old) {
            (Some(new), Some(old)) => (new - old).abs() < 0.01,
            (new, old) => new == old,
        };
        assert!(
            same,
            "gear {gear} at {speed_m_s} m/s, {rpm} RPM: {new:?}, was {old:?}"
        );
        match new {
            Some(new) if (new - matched).abs() < 0.01 => all_the_way += 1,
            Some(_) => pulled += 1,
            None => left_alone += 1,
        }
    }
    println!("pulled {pulled}, all the way {all_the_way}, left alone {left_alone}");
    assert!([pulled, all_the_way, left_alone].iter().all(|n| *n > 1000));
}

#[test]
fn an_idling_engine_is_up_to_the_gear_in_a_fraction_of_a_second() {
    const DT: f32 = 0.016;
    let clutch_pull = ClutchPull::default();
    let mut car = car();
    car.drivetrain.gearbox.current_gear = Gear::Forward(3);
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(RANGE.0);

    let mut ticks = 0;
    while let Some(rpm) = clutch_pull.rpm(&car, DT) {
        assert!(Some(rpm) > car.engine.rpm);
        car.engine.rpm = Some(rpm);
        ticks += 1;
        assert!(ticks < 100, "it never gets there");
    }
    let seconds = ticks as f32 * DT;
    assert!((0.1..0.3).contains(&seconds), "{seconds} s");
}

#[test]
fn nothing_is_pulled_without_a_forward_gear_or_an_engine_speed() {
    let clutch_pull = ClutchPull::default();
    let mut car = car();
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(RANGE.0);
    for gear in [Gear::Neutral, Gear::Reverse] {
        car.drivetrain.gearbox.current_gear = gear;
        assert_eq!(clutch_pull.rpm(&car, 0.016), None, "{gear:?}");
    }
    car.drivetrain.gearbox.current_gear = Gear::Forward(3);
    car.engine.rpm = None;
    assert_eq!(clutch_pull.rpm(&car, 0.016), None);
}
