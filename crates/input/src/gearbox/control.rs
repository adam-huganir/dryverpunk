//! The shifter and the rules, which decide what happens to the car.

use std::time::Instant;

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::{AutoClutch, ClutchConfig, ClutchMode, ClutchPedal};
use super::engine::StartedBy;
use super::hold::{HillStartConfig, StandstillHold};
use super::input::Controls;
use super::refusal::{RefusalConfig, RefusalInput, Refusals, Refused};
use super::shifter::{Selection, Shifter, ShifterInput};
use super::stall::{StallCheck, StallConfig, stall_speed_for};
use super::starter::{PushStart, StarterConfig};

#[derive(Clone, Copy, Debug, Default)]
pub struct DrivetrainConfig {
    pub strict_clutch: bool,
    pub clutch: ClutchConfig,
    pub refusal: RefusalConfig,
    pub stall: StallConfig,
    pub starter: StarterConfig,
    pub hill_start: HillStartConfig,
}

pub struct DrivetrainControl {
    pub config: DrivetrainConfig,
    shifter: Box<dyn Shifter<Position = Selection>>,
    clutch_pedal: ClutchPedal,
    auto_clutch: AutoClutch,
    refusals: Refusals,
    stall_check: StallCheck,
    push_start: PushStart,
    standstill_hold: StandstillHold,
    /// Kept through neutral.
    last_non_neutral_gear: Gear,
}

/// What to do with the car this tick.
#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub selection: Selection,
    /// The gear to write: `None` in neutral, with the clutch disengaged or stalled.
    pub game_gear: Option<Gear>,
    pub last_non_neutral_gear: Gear,
    pub refused: Option<Refused>,
    pub holding: bool,
    pub started_by: Option<StartedBy>,
}

impl DrivetrainControl {
    pub fn new(config: DrivetrainConfig, shifter: Box<dyn Shifter<Position = Selection>>) -> Self {
        DrivetrainControl {
            config,
            shifter,
            clutch_pedal: Default::default(),
            auto_clutch: Default::default(),
            refusals: Default::default(),
            stall_check: Default::default(),
            push_start: Default::default(),
            standstill_hold: Default::default(),
            last_non_neutral_gear: Gear::Forward(1),
        }
    }

    /// Reads the car's motion, RPM and slip state, and updates the rest of it.
    pub fn update(&mut self, controls: &Controls, car: &mut Car, now: Instant) -> Decision {
        car.drivetrain.clutch.disengaged_by_pedal = self
            .clutch_pedal
            .update(controls.clutch, &self.config.clutch);
        let selection = self.shifter.update(
            &ShifterInput {
                controls,
                car,
                config: &self.config,
            },
            now,
        );

        let clutch_mode = ClutchMode::new(self.config.strict_clutch, selection.source);
        // Before `current_gear` changes: it needs last tick's gear.
        let refused = self.refusals.update(
            &RefusalInput {
                selection,
                clutch_mode,
            },
            &self.config.refusal,
            car,
            now,
        );
        car.drivetrain.gearbox.current_gear = if refused.is_some() {
            Gear::Neutral
        } else {
            selection.gear
        };

        if car.drivetrain.gearbox.current_gear != Gear::Neutral {
            self.last_non_neutral_gear = car.drivetrain.gearbox.current_gear;
        }

        let mut stall_speed_m_s = None;
        if let Gear::Forward(n) = car.drivetrain.gearbox.current_gear {
            car.drivetrain.gearbox.last_forward_gear = Some(n);
            stall_speed_m_s =
                stall_speed_for(n, controls.throttle, clutch_mode, car, &self.config.stall);
        }
        let should_open =
            self.auto_clutch
                .update(controls, car, stall_speed_m_s, &self.config.clutch)
                && clutch_mode != ClutchMode::Strict;
        car.drivetrain.clutch.disengaged_automatically = should_open;

        let game_gear =
            if car.clutch().disengaged() || car.drivetrain.gearbox.current_gear == Gear::Neutral {
                None
            } else {
                Some(car.drivetrain.gearbox.current_gear)
            };

        Decision {
            selection,
            game_gear,
            last_non_neutral_gear: self.last_non_neutral_gear,
            refused,
            holding: false,
            started_by: None,
        }
    }

    /// Another car, or just switched on.
    pub fn restart(&mut self, selection: Selection, car: &mut Car) {
        self.shifter.restart(selection);
        let gearbox = &mut car.drivetrain.gearbox;
        gearbox.current_gear = selection.gear;
        gearbox.last_forward_gear = match selection.gear {
            Gear::Forward(n) => Some(n),
            Gear::Reverse | Gear::Neutral => None,
        };
        self.last_non_neutral_gear = match selection.gear {
            Gear::Neutral => Gear::Forward(1),
            gear => gear,
        };
        self.auto_clutch = AutoClutch::default();
        self.clutch_pedal = ClutchPedal::default();
        self.refusals = Refusals::default();
        self.stall_check = StallCheck::default();
        self.push_start = PushStart::default();
        self.standstill_hold = StandstillHold::default();
    }
}
