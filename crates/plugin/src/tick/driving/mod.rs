//! Drives the car's transmission: what the driver does and how the car moves go in
//! (`read.rs`), the gears and the pedals come out.

mod autodrive;
mod cruise;
mod log;
mod read;
mod status;

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::autodrive::Autodrive;
use dryverpunk_input::cruise::{Cruise, CruiseConfig};
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchConfig;
use dryverpunk_input::gearbox::control::{Decision, DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::hold::HillStartConfig;
use dryverpunk_input::gearbox::input::{AxisConfig, AxisRange, Controls};
use dryverpunk_input::gearbox::lever::{HShifter, LeverConfig};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::parking_brake::{ParkingBrake, ParkingBrakeChange};
use dryverpunk_input::gearbox::pedals::GamePedals;
use dryverpunk_input::gearbox::prnd::{Prnd, PrndConfig, PrndSelector};
use dryverpunk_input::gearbox::refusal::RefusalConfig;
use dryverpunk_input::gearbox::rev_match::RevMatchConfig;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallConfig;
use dryverpunk_input::gearbox::starter::StarterConfig;

use super::{Pedals, Probe, Tick};
use crate::game::clutch_hook;
use crate::game::gear_ratios::RealGearRatios;
use crate::game::gear_writer::{GearWriter, WriteError};
use crate::game::{input_hook, player_vehicle, shift_sound};
use crate::settings::Settings;

/// Switched on over this speed, the manual gearbox goes on from the game's gear.
const KEEP_GEAR_MIN_SPEED_M_S: f32 = 1.0;
/// Without a shifter in the wheel's profile.
const DEFAULT_LEVER_FORWARD_GEARS: u8 = 6;

/// Who works the car's transmission.
enum ActiveTransmission {
    /// The game alone.
    Game,
    Manual(Box<DrivetrainControl>),
    /// The game shifts the forward gears.
    Prnd(PrndSelector),
}

/// How the driver gets the car.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Start {
    /// Getting in while it stands.
    Standing,
    /// Where autodrive has stopped it.
    Arrived,
    FromAutodrive,
    /// Going on as it moves.
    AsItRolls,
}

impl Start {
    fn is_parked(self) -> bool {
        matches!(self, Self::Standing | Self::Arrived)
    }
}

/// Setting `gearbox.shift_mode`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ShiftWith {
    Lever,
    Paddles,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Choice {
    #[default]
    Game,
    Manual {
        shift_with: ShiftWith,
        n_lever_gears: u8,
    },
    Prnd(ShiftWith),
}

/// The pedals for the game this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Injected {
    pub pedals: GamePedals,
    /// The throttle for the engine alone, when the game would brake with it.
    pub rev_throttle: Option<f32>,
}

/// The driver, the car and what shifts it.
pub struct Driving {
    /// As the driver works them.
    driver: Controls,
    /// The same with cruise control's throttle, for the car.
    pub controls: Controls,
    cruise: Cruise,
    /// The car `cruise` was started for, 0 for none.
    cruise_for: usize,
    pub car: Car,
    transmission: ActiveTransmission,
    /// The car and the choice `transmission` was started for.
    started_for: (usize, Choice),
    gear_writer: GearWriter,
    real_gear_ratios: RealGearRatios,
    parking_brake: ParkingBrake,
    pub autodrive: Autodrive,
    /// It drove the car in the last tick.
    autodrive_drove: bool,
    /// It has stopped the car, which is parked once it is the driver's.
    parks_next: bool,
    /// `None` when the gears weren't written this tick.
    decision: Option<Decision>,
    write_error: Option<WriteError>,
    log: log::GearboxLog,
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
            driver: controls,
            controls,
            cruise: Cruise::new(CruiseConfig::default()),
            cruise_for: 0,
            car: Car::default(),
            transmission: ActiveTransmission::Game,
            started_for: (0, Choice::Game),
            gear_writer: GearWriter::default(),
            real_gear_ratios: RealGearRatios::default(),
            parking_brake: ParkingBrake::default(),
            autodrive: Autodrive::default(),
            autodrive_drove: false,
            parks_next: false,
            decision: None,
            write_error: None,
            log: log::GearboxLog::default(),
        }
    }
}

impl Probe {
    /// Before the pad buttons, which hold the handbrake for the parking brake and the PRND
    /// selector's park.
    pub fn drive(&mut self, t: &Tick) {
        let now = Instant::now();
        let start = self.driving.start(t);
        self.driving.set_parking_brake(t, start);
        self.driving.start_transmission(t, start);
        self.driving.change_gear_ratios(t);
        let raw = self.raw_controls(t);
        self.driving.read_car(t);
        self.driving.read_controls(raw, t, now);
        self.driving.update_autodrive(t);
        self.driving.shift(t, now);
        self.driving.park(t, now);
        self.driving.log.update(&self.driving.car, t);
    }
}

impl Driving {
    /// Parked only with a wheel, which can take the car out of park.
    fn start(&mut self, t: &Tick) -> Start {
        let from_autodrive = std::mem::replace(&mut self.autodrive_drove, t.autodrive);
        if t.autodrive || t.vehicle == 0 {
            return Start::AsItRolls;
        }
        let another_car = self.started_for.0 != t.vehicle;
        let arrived = std::mem::take(&mut self.parks_next);
        let wheel = t.pedals.is_some();
        if wheel && another_car && ParkingBrake::can_hold(t.speed) {
            Start::Standing
        } else if wheel && arrived {
            Start::Arrived
        } else if from_autodrive && !another_car {
            Start::FromAutodrive
        } else {
            Start::AsItRolls
        }
    }

    /// For a car that is parked, unless the PRND selector's park holds it.
    fn set_parking_brake(&mut self, t: &Tick, start: Start) {
        let holds = match start {
            Start::Standing => true,
            Start::Arrived => !t.prnd,
            Start::FromAutodrive | Start::AsItRolls => false,
        };
        if holds && t.settings.enabled && t.settings.park_brake {
            self.parking_brake.latch();
            log::parking_brake(ParkingBrakeChange::Latched);
        }
    }

    /// For another car, or another choice in the settings: with a running engine.
    fn start_transmission(&mut self, t: &Tick, start: Start) {
        let choice = t.transmission_choice();
        if self.started_for == (t.vehicle, choice) {
            return;
        }
        self.started_for = (t.vehicle, choice);
        self.gear_writer.release();
        self.car = Car::default();
        self.transmission = match choice {
            Choice::Game => ActiveTransmission::Game,
            Choice::Manual {
                shift_with,
                n_lever_gears,
            } => {
                let shifter = manual_shifter(shift_with, n_lever_gears);
                let config = drivetrain_config(t);
                let mut control = DrivetrainControl::new(config, shifter);
                let gear = t
                    .adopt_gear()
                    .filter(|_| t.speed > KEEP_GEAR_MIN_SPEED_M_S && !start.is_parked())
                    .map_or(Gear::Neutral, Gear::Forward);
                // Not the lever's, wherever it rests.
                let selection = Selection {
                    gear,
                    source: Source::Paddles,
                };
                control.restart(selection, &mut self.car);
                ActiveTransmission::Manual(Box::new(control))
            }
            Choice::Prnd(_) => {
                let mut selector = PrndSelector::new(prnd_config(&t.settings));
                selector.restart(match start {
                    // A step away from drive.
                    Start::Standing => Prnd::Neutral,
                    Start::Arrived => Prnd::Park,
                    Start::FromAutodrive => Prnd::after_autodrive(t.speed),
                    Start::AsItRolls => Prnd::starting_at(t.speed),
                });
                ActiveTransmission::Prnd(selector)
            }
        };
    }

    /// Real ones while the manual gearbox is on.
    fn change_gear_ratios(&mut self, t: &Tick) {
        let vehicle = Some(t.vehicle).filter(|vehicle| t.manual && *vehicle != 0);
        let changed = self.real_gear_ratios.update(vehicle);
        log::gear_ratios(changed, &self.real_gear_ratios);
    }

    fn shift(&mut self, t: &Tick, now: Instant) {
        self.decision = None;
        self.write_error = None;
        match &mut self.transmission {
            ActiveTransmission::Manual(control) if t.focused && t.input.is_some() => {
                if t.transmission.is_none() {
                    self.gear_writer.release();
                    self.write_error = Some(WriteError::Unreadable);
                    return;
                }
                control.config = drivetrain_config(t);
                let decision = control.update(&self.controls, &mut self.car, t.menu, now);
                match self.gear_writer.write(t.vehicle, &decision) {
                    Ok(()) => self.decision = Some(decision),
                    Err(error) => self.write_error = Some(error),
                }
                if let Some(cue) = decision.shift_cue
                    && self.decision.is_some()
                    && t.settings.shift_sound
                {
                    log::shift_sound(cue, shift_sound::play(t.vehicle, cue));
                }
            }
            ActiveTransmission::Prnd(selector) => {
                selector.config = prnd_config(&t.settings);
                let input = ShifterInput {
                    controls: &self.controls,
                    car: &self.car,
                    config: &DrivetrainConfig::default(),
                    menu_open: t.menu,
                };
                selector.update(&input, now);
            }
            ActiveTransmission::Manual(_) | ActiveTransmission::Game => self.gear_writer.release(),
        }
    }

    /// Setting `handbrake.park`.
    fn park(&mut self, t: &Tick, now: Instant) {
        let usable = t.settings.park_brake
            && t.settings.enabled
            && player_vehicle::driving()
            && !t.autodrive; // which couldn't pull away
        if !usable {
            self.parking_brake = ParkingBrake::default();
            return;
        }
        if t.menu || !t.focused {
            return;
        }
        let in_gear = self.in_gear();
        let change = self.parking_brake.update(
            &self.controls,
            input_hook::game_throttle(),
            &self.car,
            in_gear,
            now,
        );
        if let Some(change) = change {
            log::parking_brake(change);
        }
    }

    /// The engine can drive the car.
    fn in_gear(&self) -> bool {
        match &self.transmission {
            ActiveTransmission::Game => true,
            ActiveTransmission::Manual(_) => {
                self.car.drivetrain.gearbox.current_gear != Gear::Neutral
            }
            ActiveTransmission::Prnd(selector) => {
                matches!(selector.position(), Prnd::Drive | Prnd::Reverse)
            }
        }
    }

    /// The gears written this tick, and why.
    pub fn decision(&self) -> Option<&Decision> {
        self.decision.as_ref()
    }

    /// The gear to show the driver: neutral for a refused one.
    pub fn shown_gear(&self) -> Option<Gear> {
        self.decision.map(|decision| match decision.refused {
            Some(_) => Gear::Neutral,
            None => decision.selection.gear,
        })
    }

    /// Neutral while it is out.
    pub fn written_gear(&self) -> Option<Gear> {
        self.decision
            .map(|decision| decision.game_gear.unwrap_or(Gear::Neutral))
    }

    pub fn prnd(&self) -> Option<Prnd> {
        match &self.transmission {
            ActiveTransmission::Prnd(selector) => Some(selector.position()),
            ActiveTransmission::Game | ActiveTransmission::Manual(_) => None,
        }
    }

    /// The parking brake is latched, or the PRND selector is in park: that only with a wheel, which
    /// can take it out again.
    pub fn holds_handbrake(&self, t: &Tick) -> bool {
        let in_park = match &self.transmission {
            ActiveTransmission::Prnd(selector) => t.pedals.is_some() && selector.holds_handbrake(),
            ActiveTransmission::Game | ActiveTransmission::Manual(_) => false,
        };
        in_park || self.parking_brake.latched()
    }

    /// Stalled, or being started.
    pub fn stalled(&self) -> bool {
        self.decision.is_some() && !self.car.engine.simulated.running()
    }

    pub fn stall_shudders(&self) -> bool {
        self.decision.is_some()
            && matches!(
                self.car.engine.simulated.state(),
                EngineState::Stalling { .. }
            )
    }

    pub fn refusal_buzzes(&self) -> bool {
        self.decision.is_some_and(|decision| decision.refusal_buzz)
    }

    pub fn cranking(&self) -> bool {
        self.decision.is_some()
            && matches!(
                self.car.engine.simulated.state(),
                EngineState::Cranking { .. }
            )
    }

    /// Off after a stall, whether or not the gears were written this tick.
    pub fn engine_off(&self) -> bool {
        match self.car.engine.simulated.state() {
            EngineState::Off { .. } | EngineState::Cranking { .. } => true,
            EngineState::Stalling { .. } | EngineState::Running => false,
        }
    }

    /// The selected gear's.
    pub fn stall_speed(&self, t: &Tick) -> Option<f32> {
        let decision = self.decision.as_ref()?;
        self.car
            .gearbox()
            .gear(decision.selection.gear.forward()?)?
            .stall_speed_for(&self.controls, &drivetrain_config(t).stall)
    }

    /// Hill start assist holds the car, not the brakes or a dead engine.
    pub fn hill_start_holds(&self) -> bool {
        self.decision.is_some_and(|decision| decision.holding)
            && self.car.engine.simulated.running()
            && !self.controls.braking()
    }

    /// For recordings.
    pub fn engine_state_code(&self) -> u8 {
        self.car.engine.simulated.state().code()
    }

    pub fn rolls_free(&self) -> bool {
        self.decision
            .is_some_and(|decision| decision.rolls_free(&self.car))
    }

    /// Cruise control's. `None` while it is off.
    pub fn cruise_throttle(&self) -> Option<f32> {
        self.cruise.throttle()
    }

    /// `pedals`: the driver's, which the game gets with cruise control's throttle when it shifts
    /// alone.
    pub fn game_pedals(&self, pedals: Pedals) -> Injected {
        if let ActiveTransmission::Prnd(selector) = &self.transmission {
            return Injected {
                pedals: selector.game_pedals(&self.controls, &self.car),
                rev_throttle: None,
            };
        }
        match &self.decision {
            Some(decision) => Injected {
                pedals: decision.game_pedals(&self.controls, &self.car),
                rev_throttle: decision.rev_throttle(&self.car),
            },
            None => Injected {
                pedals: GamePedals {
                    accelerate: self.cruise.throttle().unwrap_or(pedals.throttle),
                    decelerate: pedals.brake,
                },
                rev_throttle: None,
            },
        }
    }
}

impl Tick {
    fn transmission_choice(&self) -> Choice {
        let shift_with = match self.shift_mode {
            0 => ShiftWith::Lever,
            1 => ShiftWith::Paddles,
            _ => ShiftWith::Both,
        };
        if self.vehicle == 0 {
            Choice::Game
        } else if self.manual {
            let n_lever_gears = self
                .map
                .shifter
                .map_or(DEFAULT_LEVER_FORWARD_GEARS, |(_, shifter)| {
                    shifter.n_forward_gears
                });
            Choice::Manual {
                shift_with,
                n_lever_gears,
            }
        } else if self.prnd {
            Choice::Prnd(shift_with)
        } else {
            Choice::Game
        }
    }
}

fn manual_shifter(
    shift_with: ShiftWith,
    n_lever_gears: u8,
) -> Box<dyn Shifter<Position = Selection>> {
    let lever = HShifter::new(LeverConfig::default(), n_lever_gears);
    match shift_with {
        ShiftWith::Lever => Box::new(lever),
        ShiftWith::Paddles => Box::new(Paddles::new(PaddlesConfig::default(), None)),
        ShiftWith::Both => Box::new(Paddles::new(PaddlesConfig::default(), Some(lever))),
    }
}

fn prnd_config(settings: &Settings) -> PrndConfig {
    PrndConfig {
        creep_throttle: settings.prnd_creep,
        ..PrndConfig::default()
    }
}

fn drivetrain_config(t: &Tick) -> DrivetrainConfig {
    let settings = &t.settings;
    let max_throttle_cut_ms = u64::try_from(settings.rev_match_ms).unwrap_or(0);
    DrivetrainConfig {
        strict_clutch: settings.strict_clutch,
        clutch: ClutchConfig {
            slips: settings.clutch_slip && clutch_hook::installed(),
            ..ClutchConfig::default()
        },
        refusal: RefusalConfig {
            over_rev_guard: settings.over_rev_guard,
            lever_needs_clutch: settings.clutch_to_shift,
            ..RefusalConfig::default()
        },
        stall: StallConfig::default(),
        starter: StarterConfig {
            throttle_start: t.throttle_may_start(),
            ..StarterConfig::default()
        },
        hill_start: HillStartConfig {
            enabled: settings.hill_start,
            ..HillStartConfig::default()
        },
        rev_match: RevMatchConfig {
            enabled: settings.rev_match,
            free_rev: settings.free_rev,
            clutch_pull: settings.clutch_pull,
            max_throttle_cut_after_engaging: Duration::from_millis(max_throttle_cut_ms),
        },
    }
}
