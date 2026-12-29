//! The shifter and the rules, which decide what happens to the car.

use std::time::Instant;

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::{AutoClutch, ClutchConfig, ClutchMode, SlippingClutch, engagement};
use super::engine::StartedBy;
use super::hold::{HillStartConfig, StandstillHold};
use super::input::Controls;
use super::pedals::GamePedals;
use super::refusal::{RefusalConfig, RefusalInput, Refusals, Refused};
use super::rev_match::{RevMatch, RevMatchConfig, RevMatchInput};
use super::shift_sound::{ShiftCue, ShiftCues};
use super::shifter::{Selection, Shifter, ShifterInput, Source};
use super::stall::{StallCheck, StallConfig, StallInput};
use super::starter::{StarterConfig, SwitchOffHold, push_starts, throttle_starts};

#[derive(Clone, Copy, Debug, Default)]
pub struct DrivetrainConfig {
    pub strict_clutch: bool,
    pub clutch: ClutchConfig,
    pub refusal: RefusalConfig,
    pub stall: StallConfig,
    pub starter: StarterConfig,
    pub hill_start: HillStartConfig,
    pub rev_match: RevMatchConfig,
}

pub struct DrivetrainControl {
    pub config: DrivetrainConfig,
    shifter: Box<dyn Shifter<Position = Selection>>,
    auto_clutch: AutoClutch,
    slipping_clutch: SlippingClutch,
    refusals: Refusals,
    stall_check: StallCheck,
    switch_off_hold: SwitchOffHold,
    standstill_hold: StandstillHold,
    rev_match: RevMatch,
    shift_cues: ShiftCues,
    /// Kept through neutral.
    last_non_neutral_gear: Gear,
}

/// What to do with the car this tick.
#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub selection: Selection,
    /// The gear to write: `None` in neutral, with the clutch disengaged, stalled or waiting for
    /// the engine.
    pub game_gear: Option<Gear>,
    /// How far the mod's own clutch engages it. `None` when the game's clutch does the work.
    pub clutch_engagement: Option<f32>,
    /// The engine speed to write into the game's gear change.
    pub shift_rpm: Option<f32>,
    /// The speed to write to the engine itself.
    pub engine_rpm: Option<f32>,
    /// The driver's, changed to match the revs. 0 when stalled.
    pub throttle: f32,
    pub last_non_neutral_gear: Gear,
    pub refused: Option<Refused>,
    /// The wheel buzzes for a gear that won't go in.
    pub refusal_buzz: bool,
    /// Keep the stopped car still: the target gear to write is neutral.
    pub holding: bool,
    pub started_by: Option<StartedBy>,
    /// Play the car's gear-change sound.
    pub shift_cue: Option<ShiftCue>,
}

impl Decision {
    /// Without the throttle where the game would brake with it.
    pub fn game_pedals(&self, controls: &Controls, car: &Car) -> GamePedals {
        let throttle = if self.rev_throttle(car).is_some() {
            0.0
        } else {
            self.throttle
        };
        GamePedals::from_pedals(
            throttle,
            controls.brake.position(),
            self.in_reverse(),
            car.motion.speed_m_s,
        )
    }

    /// The throttle for the engine alone, where the game would brake with it.
    pub fn rev_throttle(&self, car: &Car) -> Option<f32> {
        let game_brakes = GamePedals::game_brakes_on_throttle(
            self.game_gear.is_none(),
            self.in_reverse(),
            car.motion.speed_m_s,
        );
        (game_brakes && car.engine.simulated.running()).then_some(self.throttle)
    }

    /// Neutral while holding.
    pub fn target_gear(&self) -> Gear {
        if self.holding {
            Gear::Neutral
        } else {
            self.last_non_neutral_gear
        }
    }

    /// Nothing drives or holds the car: not the brakes at a stop, nor a dead engine in gear.
    pub fn rolls_free(&self, car: &Car) -> bool {
        let off_the_wheels =
            car.clutch().disengaged() || car.gearbox().current_gear == Gear::Neutral;
        self.game_gear.is_none()
            && !self.holding
            && (car.engine.simulated.running() || off_the_wheels)
    }

    fn in_reverse(&self) -> bool {
        self.selection.gear == Gear::Reverse
    }
}

impl DrivetrainControl {
    pub fn new(config: DrivetrainConfig, shifter: Box<dyn Shifter<Position = Selection>>) -> Self {
        DrivetrainControl {
            config,
            shifter,
            auto_clutch: Default::default(),
            slipping_clutch: Default::default(),
            refusals: Default::default(),
            stall_check: Default::default(),
            switch_off_hold: Default::default(),
            standstill_hold: Default::default(),
            rev_match: Default::default(),
            shift_cues: ShiftCues::new(Gear::Neutral),
            last_non_neutral_gear: Gear::Forward(1),
        }
    }

    /// Reads the car's motion, RPM and slip state, and updates the rest of it.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &mut Car,
        menu_open: bool,
        now: Instant,
    ) -> Decision {
        car.drivetrain.clutch.disengaged_by_pedal = controls.clutch.pressed();
        car.drivetrain.clutch.engagement = self
            .config
            .clutch
            .slips
            .then(|| engagement(&controls.clutch, &self.config.clutch));
        let selection = self.shifter.update(
            &ShifterInput {
                controls,
                car,
                config: &self.config,
                menu_open,
            },
            now,
        );
        let selection = Selection {
            gear: car.gearbox().limit_to_top_gear(selection.gear),
            ..selection
        };

        car.drivetrain.clutch.slip_state =
            self.slipping_clutch
                .slip_state(selection.source, controls, car, &self.config.clutch);

        let clutch_mode = ClutchMode::new(self.config.strict_clutch, selection.source);
        // Before `current_gear` changes: it needs last tick's gear.
        let refused = self.refusals.update(
            &RefusalInput {
                selection,
                clutch_mode,
                controls,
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
            stall_speed_m_s = car
                .gearbox()
                .gear(n)
                .and_then(|gear| gear.stall_speed_for(controls, clutch_mode, &self.config.stall));
        }
        let should_open =
            self.auto_clutch
                .update(controls, car, stall_speed_m_s, &self.config.clutch)
                && clutch_mode != ClutchMode::Strict;
        car.drivetrain.clutch.disengaged_automatically = should_open;

        let stall_cause = self.stall_check.update(
            &StallInput {
                refused,
                clutch_mode,
                controls,
                car,
            },
            &self.config.stall,
            now,
        );
        // Not `current_gear`: neutral after a refused gear, which would save the stall.
        let gear_not_engaged = car.clutch().disengaged() || selection.gear == Gear::Neutral;
        // Neutral after a refused gear, which can't push start.
        let lever_gear = match selection.source {
            Source::Lever => Some(car.drivetrain.gearbox.current_gear),
            Source::Paddles => None,
        };
        if push_starts(
            controls,
            lever_gear,
            stall_speed_m_s,
            car,
            &self.config.starter,
        ) {
            car.engine.simulated.push_start();
        }
        if self
            .switch_off_hold
            .update(controls, car, menu_open, &self.config.starter, now)
        {
            car.engine.simulated.switch_off(now);
        }
        let throttle_start = throttle_starts(
            controls,
            lever_gear,
            stall_speed_m_s,
            clutch_mode,
            car,
            &self.config.starter,
        );
        let started_by = car.engine.simulated.update(
            stall_cause,
            gear_not_engaged,
            controls,
            throttle_start,
            clutch_mode,
            now,
        );

        let game_gear = if !car.engine.simulated.running()
            || car.clutch().disengaged()
            || car.drivetrain.gearbox.current_gear == Gear::Neutral
        {
            None
        } else {
            Some(car.drivetrain.gearbox.current_gear)
        };

        // Before the clutch slips the gear in: the pedal still holds the stopped car.
        let holding =
            self.standstill_hold
                .update(game_gear, controls, car, &self.config.hill_start, now);
        let clutch_engagement =
            self.slipping_clutch
                .update(selection.source, holding, controls, car);
        let game_gear = clutch_engagement
            .map(|_| car.drivetrain.gearbox.current_gear)
            .or(game_gear);

        let rev_matched = self.rev_match.update(
            &RevMatchInput {
                selection,
                game_gear,
                clutch_mode,
                controls,
                car,
            },
            &self.config.rev_match,
            now,
        );
        if rev_matched.gear_waits {
            self.slipping_clutch.release();
        }
        let game_gear = game_gear.filter(|_| !rev_matched.gear_waits);
        let clutch_engagement = clutch_engagement.filter(|_| !rev_matched.gear_waits);
        let throttle = if car.engine.simulated.running() {
            rev_matched.throttle
        } else {
            0.0
        };

        // After the engine, which decides on the exhaust.
        let shift_cue = self.shift_cues.update(car);

        Decision {
            selection,
            game_gear,
            clutch_engagement,
            shift_rpm: rev_matched.shift_rpm,
            engine_rpm: rev_matched.engine_rpm,
            throttle,
            last_non_neutral_gear: self.last_non_neutral_gear,
            refused,
            refusal_buzz: self.refusals.buzzing(now),
            holding,
            started_by,
            shift_cue,
        }
    }

    /// Another car, or just switched on.
    pub fn restart(&mut self, selection: Selection, car: &mut Car) {
        self.shifter.restart(selection);
        let gearbox = &mut car.drivetrain.gearbox;
        gearbox.current_gear = selection.gear;
        gearbox.last_forward_gear = selection.gear.forward();
        self.last_non_neutral_gear = match selection.gear {
            Gear::Neutral => Gear::Forward(1),
            gear => gear,
        };
        car.engine.simulated.restart();
        self.auto_clutch = AutoClutch::default();
        self.slipping_clutch = SlippingClutch::default();
        self.refusals = Refusals::default();
        self.stall_check = StallCheck::default();
        self.switch_off_hold = SwitchOffHold::default();
        self.standstill_hold = StandstillHold::default();
        self.rev_match = RevMatch::default();
        self.shift_cues = ShiftCues::new(selection.gear);
    }
}
