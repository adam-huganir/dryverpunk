//! What the driver does and how the car moves, read each tick.

use std::time::Instant;

use dryverpunk_core::input::{Gear, Shifter, State};
use dryverpunk_core::pad;
use dryverpunk_input::gearbox::car::Motion;
use dryverpunk_input::gearbox::clutch::SlipState;
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::{AxisRange, MAX_SHIFTER_GATES, RawControls};
use dryverpunk_input::gearbox::stall::StallCause;
use dryverpunk_logic::car::EngineSpec;

use super::{Driving, Probe, Tick};
use crate::game::{self, clutch_hook, player_vehicle};
use crate::input::bind::Trigger;
use crate::natives::status::pedal;

/// With strict clutch, the throttle past this starts the engine, when the throttle may.
const START_THROTTLE: f32 = 0.5;

impl Probe {
    pub(super) fn raw_controls(&mut self, t: &Tick) -> RawControls {
        let handbrake = self.handbrake_position(t);
        let map = &t.map;
        let held = |trigger: Trigger| self.gestures.held(trigger);
        // NaN without a wheel, which reads 0.
        let pedal = |index| AxisRange::PEDAL.value_at(pedal(index));
        RawControls {
            throttle: pedal(0),
            brake: pedal(1),
            clutch: pedal(2),
            handbrake: AxisRange::PEDAL.value_at(handbrake),
            handbrake_button: i32::from(self.handbrake_button_held(t)),
            start: i32::from(
                held(map.engine_start) || self.engine_bind_held || self.throttle_turns_starter(t),
            ),
            // A move made in another window counts once the game is back in front.
            shifter: t.shifter_gates().filter(|_| t.focused && t.shift_mode != 1),
            paddle_up: i32::from(t.paddle_shift && (held(map.upshift) || held(map.seq_up))),
            paddle_down: i32::from(t.paddle_shift && (held(map.downshift) || held(map.seq_down))),
            cruise: i32::from(held(map.cruise)),
            cruise_faster: i32::from(held(map.cruise_faster)),
            cruise_slower: i32::from(held(map.cruise_slower)),
        }
    }

    /// How far the handbrake is pulled, with any of its inputs or latched as the parking brake. Not
    /// the PRND selector's own hold.
    fn handbrake_position(&mut self, t: &Tick) -> f32 {
        let none = |_: u16| false;
        let lever_on = self
            .lever
            .update(t.map.lever, &t.inputs(&none), t.handbrake_press_point());
        if !t.reads_handbrake() {
            return 0.0;
        }
        let pulled = self.handbrake_button_held(t)
            || t.handbrake_gate()
            || self.driving.parking_brake.latched();
        if pulled {
            1.0
        } else if self.lever.value.is_nan() {
            f32::from(lever_on) // a lever that is a button
        } else {
            self.lever.value
        }
    }

    /// Its bind, or the pad's.
    fn handbrake_button_held(&self, t: &Tick) -> bool {
        t.reads_handbrake()
            && (self.gestures.held(t.map.handbrake) || self.pad_actions(t) & pad::HANDBRAKE != 0)
    }

    /// With strict clutch. Only while it could start the engine, so that a throttle held down
    /// since before then counts as pressed then.
    fn throttle_turns_starter(&self, t: &Tick) -> bool {
        let car = &self.driving.car;
        let gear_out =
            car.clutch().disengaged() || car.drivetrain.gearbox.current_gear == Gear::Neutral;
        let stalled = matches!(
            car.engine.simulated.state(),
            EngineState::Off { stall_cause, .. } if stall_cause != StallCause::SwitchedOff
        );
        t.throttle_may_start()
            && t.settings.strict_clutch
            && pedal(0) > START_THROTTLE
            && stalled
            && gear_out
    }
}

impl Driving {
    pub(super) fn read_controls(&mut self, mut raw: RawControls, t: &Tick, now: Instant) {
        for controls in [&mut self.driver, &mut self.controls] {
            controls.clutch.config.press_point = t.settings.clutch_bite;
            controls.handbrake.config.press_point = t.handbrake_press_point();
        }
        self.driver.update(&raw, now);
        self.update_cruise(t, now);
        if let Some(throttle) = self.cruise.throttle() {
            raw.throttle = AxisRange::PEDAL.value_at(throttle);
        }
        self.controls.update(&raw, now);
    }

    pub(super) fn read_car(&mut self, t: &Tick) {
        let car = &mut self.car;
        car.motion = Motion {
            speed_m_s: t.speed,
            pitch_rad: player_vehicle::motion().map(|motion| motion.pitch_rad),
        };
        let (idle_rpm, max_rpm) = t.rpm_range();
        car.engine.spec = EngineSpec {
            idle_rpm,
            max_rpm,
            ..game::spec::spec()
                .map(|spec| spec.engine)
                .unwrap_or_default()
        };
        car.engine.rpm = t.rpm().filter(|rpm| rpm.is_finite());
        car.engine.on = t.engine.is_none_or(|engine| engine.engine_on);
        car.force_braking = t.force_braking;
        car.drivetrain.gearbox.gears = t
            .transmission
            .as_ref()
            .map(|transmission| transmission.gears())
            .unwrap_or_default();
        car.drivetrain.clutch.slip_state = clutch_hook::installed().then(|| SlipState {
            slipping: clutch_hook::slipping(),
            engine_near_stall: clutch_hook::take_choked(),
            stalled_engine: clutch_hook::dead(),
        });
    }
}

impl Tick {
    /// By the setting, or without a start input to do it with.
    pub fn throttle_may_start(&self) -> bool {
        self.settings.throttle_start || !self.map.has_start_input()
    }

    fn reads_handbrake(&self) -> bool {
        self.focused && self.settings.enabled && player_vehicle::driving()
    }

    pub fn handbrake_press_point(&self) -> f32 {
        self.map.lever_on_at.unwrap_or(self.settings.lever_on_at)
    }

    /// The H-shifter's gates, all open without one. `None` while its device isn't read.
    pub fn shifter_gates(&self) -> Option<[i32; MAX_SHIFTER_GATES]> {
        let none = |_: u16| false;
        let inputs = self.inputs(&none);
        match self.map.shifter {
            Some((source, shifter)) => inputs.state(source).map(|state| gates(state, shifter)),
            None => inputs.primary.map(|_| [0; MAX_SHIFTER_GATES]),
        }
    }
}

/// Reverse, then 1st and up.
fn gates(state: &State, shifter: Shifter) -> [i32; MAX_SHIFTER_GATES] {
    let forward_gates = (0..usize::from(shifter.n_forward_gears)).map(|n| shifter.first_gear + n);
    let mut buttons = std::iter::once(shifter.reverse).chain(forward_gates);
    std::array::from_fn(|_| {
        let pressed = buttons
            .next()
            .and_then(|button| state.buttons.get(button))
            .is_some_and(|pressed| *pressed);
        i32::from(pressed)
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const SHIFTER: Shifter = Shifter {
        reverse: 11,
        first_gear: 12,
        n_forward_gears: 6,
    };

    fn state(pressed: &[usize]) -> State {
        let mut buttons = [false; 128];
        for button in pressed {
            buttons[*button] = true;
        }
        State {
            axes: [0; 8],
            pov: u32::MAX,
            buttons,
        }
    }

    #[test]
    fn the_gates_are_the_gears() {
        for pressed in [
            &[][..],
            &[11],
            &[12],
            &[17],
            &[18], // past 6th
            &[11, 14],
            &[13, 15],
        ] {
            let state = state(pressed);
            let first = gates(&state, SHIFTER).iter().position(|gate| *gate != 0);
            let gear = match first {
                None => Gear::Neutral,
                Some(0) => Gear::Reverse,
                Some(n) => Gear::Forward(n as u8),
            };
            assert_eq!(gear, state.gear(SHIFTER), "{pressed:?}");
        }
    }

    #[test]
    fn a_7th_gear_has_a_gate() {
        let shifter = Shifter {
            n_forward_gears: 7,
            ..SHIFTER
        };
        assert_eq!(gates(&state(&[18]), shifter), [0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(state(&[18]).gear(shifter), Gear::Forward(7));
    }

    #[test]
    fn a_handbrake_lever_comes_on_at_its_press_point() {
        let mut controls = Driving::default().controls;
        controls.handbrake.config.press_point = 0.3;
        let mut now = Instant::now();
        // The old lever's test, and a button.
        for (position, on) in [
            (0.29, false),
            (0.31, true),
            (0.25, true),
            (0.19, false),
            (1.0, true),
            (0.0, false),
        ] {
            now += Duration::from_millis(16);
            let raw = RawControls {
                handbrake: AxisRange::PEDAL.value_at(position),
                ..RawControls::default()
            };
            controls.update(&raw, now);
            assert_eq!(controls.handbrake.pressed(), on, "at {position}");
        }
    }

    #[test]
    fn a_missing_wheel_reads_as_let_go() {
        assert_eq!(AxisRange::PEDAL.value_at(f32::NAN), 0);
    }
}
