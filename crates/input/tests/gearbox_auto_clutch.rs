//! The automatic clutch against the old gearbox's. The handbrake with the throttle released is
//! new: it opens the clutch at any speed.

use dryverpunk_core::gearbox::{self as old, Inputs};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{AutoClutch, ClutchConfig};
use dryverpunk_input::gearbox::input::Controls;

/// xorshift64
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn pedal(&mut self) -> f32 {
        self.below(101) as f32 / 100.0
    }
}

#[test]
fn opens_as_before_and_for_handbrake_turns() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let config = ClutchConfig::default();
    let mut auto_clutch = AutoClutch::default();
    let mut old_latch = false;
    let mut car = Car::default();
    let (mut opened, mut closed, mut handbrake_turns) = (0, 0, 0);

    for tick in 0..500_000 {
        let controls = Controls {
            brake: random.pedal(),
            throttle: if random.below(2) == 0 {
                0.0
            } else {
                random.pedal()
            },
            handbrake: random.below(5) == 0,
            ..Controls::default()
        };
        car.motion.speed_m_s = random.below(601) as f32 / 10.0 - 20.0;
        let stall_speed_m_s = (random.below(3) > 0).then(|| random.below(151) as f32 / 10.0);

        let old = old::decide(
            Gear::Forward(1),
            1,
            &mut 1,
            &mut old_latch,
            false,
            false,
            &Inputs {
                shifter: Some(Gear::Forward(1)),
                clutch_in: false,
                slipping: false,
                choked: false,
                dead: false,
                own_clutch: false,
                was_stalled: false,
                revving: false,
                brake: controls.brake,
                throttle: controls.throttle,
                handbrake: controls.handbrake,
                speed: car.motion.speed_m_s,
                forward_gears: Some(1),
                min_speeds: &[0.0],
                strict_clutch: false,
                stall_speeds: &[stall_speed_m_s.unwrap_or(f32::NAN)],
                refused: None,
                hill_hold: false,
                paddles: true,
                blocked: false,
            },
        )
        .auto_clutch;
        let handbrake_turn = controls.handbrake && controls.throttle <= 0.1;

        let open = auto_clutch.update(&controls, &car, stall_speed_m_s, &config);
        assert_eq!(
            open,
            old || handbrake_turn,
            "tick {tick} at {} m/s, stall speed {stall_speed_m_s:?}, {controls:?}",
            car.motion.speed_m_s
        );
        opened += u32::from(open);
        closed += u32::from(!open);
        handbrake_turns += u32::from(handbrake_turn && !old);
    }
    assert!([opened, closed, handbrake_turns].iter().all(|n| *n > 50));
}

#[test]
fn the_throttle_drives_through_the_handbrake_at_speed_only() {
    let open = |throttle, speed_m_s| {
        let mut car = Car::default();
        car.motion.speed_m_s = speed_m_s;
        let controls = Controls {
            throttle,
            handbrake: true,
            ..Controls::default()
        };
        AutoClutch::default().update(&controls, &car, None, &ClutchConfig::default())
    };
    assert!(open(0.0, 20.0));
    assert!(!open(1.0, 20.0));
    assert!(open(0.0, 0.0));
    assert!(open(1.0, 0.0));
}
