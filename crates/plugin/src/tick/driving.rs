//! What the new gearbox reads each tick: the driver's controls and the car.

use std::time::Instant;

use dryverpunk_core::input::{Gear, Shifter, State};
use dryverpunk_core::pad;
use dryverpunk_input::gearbox::car::{Car, Motion};
use dryverpunk_input::gearbox::clutch::SlipState;
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::{
    AxisConfig, AxisRange, Controls, MAX_SHIFTER_GATES, RawControls,
};
use dryverpunk_logic::car::EngineSpec;

use super::{Probe, START_THROTTLE, Tick};
use crate::game::{self, clutch_hook, player_vehicle};
use crate::input::bind::{Bind, Trigger};
use crate::natives::status::pedal;

/// The driver and the car.
pub struct Driving {
    pub controls: Controls,
    pub car: Car,
}

impl Default for Driving {
    fn default() -> Self {
        let mut controls = Controls::default();
        // A button reads as pulled all the way.
        controls.handbrake.config = AxisConfig {
            range: AxisRange::PEDAL,
            ..controls.handbrake.config
        };
        Self {
            controls,
            car: Car::default(),
        }
    }
}

impl Probe {
    /// Before the PRND selector and the pad buttons.
    pub fn read_driving(&mut self, t: &Tick) {
        let raw = self.raw_controls(t);
        let controls = &mut self.driving.controls;
        controls.clutch.config.press_point = t.settings.clutch_bite;
        controls.handbrake.config.press_point = t.handbrake_press_point();
        controls.update(&raw, Instant::now());
        self.read_car(t);
    }

    fn raw_controls(&mut self, t: &Tick) -> RawControls {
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
            start: i32::from(
                held(map.engine_start) || self.engine_bind_start || self.throttle_turns_starter(t),
            ),
            shifter: t.shifter_gates(),
            paddle_up: i32::from(held(map.upshift) || held(map.seq_up)),
            paddle_down: i32::from(held(map.downshift) || held(map.seq_down)),
        }
    }

    /// How far the driver pulls the handbrake, with any of its inputs. Not the PRND selector's
    /// own hold.
    fn handbrake_position(&mut self, t: &Tick) -> f32 {
        let none = |_: u16| false;
        let lever_on = self
            .lever
            .update(t.map.lever, &t.inputs(&none), t.handbrake_press_point());
        if !(t.focused && t.settings.enabled && player_vehicle::driving()) {
            return 0.0;
        }
        let button = self.gestures.held(t.map.handbrake)
            || t.handbrake_gate()
            || self.pad_actions(t) & pad::HANDBRAKE != 0;
        if button {
            1.0
        } else if self.lever.value.is_nan() {
            f32::from(lever_on) // a lever that is a button
        } else {
            self.lever.value
        }
    }

    /// With strict clutch and no start input bound. Only while it could start the engine, so
    /// that a throttle held down since before then counts as pressed then.
    fn throttle_turns_starter(&self, t: &Tick) -> bool {
        let car = &self.driving.car;
        let gear_out =
            car.clutch().disengaged() || car.drivetrain.gearbox.current_gear == Gear::Neutral;
        t.map.engine_start.input == Bind::Unset
            && t.settings.strict_clutch
            && pedal(0) > START_THROTTLE
            && matches!(car.engine.simulated.state(), EngineState::Off { .. })
            && gear_out
    }

    fn read_car(&mut self, t: &Tick) {
        let car = &mut self.driving.car;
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
        car.drivetrain.gearbox.gears = t
            .transmission
            .as_ref()
            .map(|transmission| transmission.gears())
            .unwrap_or_default();
        car.drivetrain.clutch.slip_state = clutch_hook::installed().then(|| SlipState {
            slipping: clutch_hook::slipping(),
            // Not from the hook, which tells only once.
            engine_near_stall: self.gearbox.choked(),
            stalled_engine: clutch_hook::dead(),
        });
    }
}

impl Tick {
    fn handbrake_press_point(&self) -> f32 {
        self.map.lever_on_at.unwrap_or(self.settings.lever_on_at)
    }

    /// The H-shifter's gates, all open without one. `None` while its device isn't read.
    fn shifter_gates(&self) -> Option<[i32; MAX_SHIFTER_GATES]> {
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
    fn the_gates_are_the_gears_as_before() {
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
