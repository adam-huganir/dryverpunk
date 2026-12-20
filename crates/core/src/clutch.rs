//! A clutch that slips (setting `gearbox.clutch_slip`): it passes at most the torque the pedal
//! lets it hold, and the engine is free above that.
//!
//! The game has no such limit. Its engine tick adds up the engine's torque and the driven
//! wheels' reaction into one speed, then sets the wheels to the speed the gear gives for it, so
//! engine and wheels turn as one within a tick or two, whatever its clutch value says. Here the
//! two are kept apart while the clutch slips ([`Clutch::tick`]):
//!
//! - the engine, with its own flywheel, gains the engine's torque and loses the clutch's;
//! - the gearbox's shaft, on the wheels' side, runs on the game's own formula with the clutch's
//!   torque in the place of the engine's, so the tires and the car's response are the game's.
//!
//! Once the clutch can hold them together, they lock and the game's own result stands. Every
//! number is the car's own (torque, flywheel, gear line and ratio), read by
//! `game/clutch_hook.rs`.

/// Radians per second to revolutions per minute.
pub const RPM_PER_RAD_S: f32 = 60.0 / std::f32::consts::TAU;

/// A closed clutch holds this many times the engine's greatest torque, about what road cars have.
const HOLDS: f32 = 2.0;
/// Under its idle the engine gets up to this share of its greatest torque by itself, all of it
/// at [`IDLE_HELP_AT`] of the idle speed: the idle control, which lets a car creep. At 0.3 it
/// pushed a car in 3rd from standstill to 16 km/h at 1.7 m/s² without the throttle (G29,
/// 2026-12-17). Under the gear's line ([`LOW`]) it shrinks with how little the engine turns
/// for the wheels' speed, so a tall gear lugging under its band isn't pushed along at idle.
const IDLE_HELP: f32 = 0.15;
const IDLE_HELP_AT: f32 = 0.75;
/// At this share of its idle the engine is about to die ([`Clutch::choked`]). It isn't pulled
/// lower: whether the gear stalls is `gearbox::stalls`'s matter.
const CHOKED: f32 = 0.5;
/// An engine held down there this long (s) dies ([`Clutch::dead`]): a gear let in at idle only
/// passes through. Wheels locked by the handbrake held one there at 67 km/h, still pulling (G29,
/// 2026-12-17).
const DIES_AFTER: f32 = 0.15;
/// Below this share of the gear's top wheel speed, or below where its line reaches idle, the
/// engine follows a straight line down to zero, as a real gear does ([`Drive::met_at`]). The
/// game's line is the gear's speed band laid over idle to the engine's top speed, not a ratio:
/// it can cross standstill far over idle (2,244 RPM in the Avenger's 2nd), where engaging it
/// would drive the car backward, or far under zero (−30,038 RPM in the Caliburn's 6th, idle at
/// 34 m/s), where it would hold a car at 90 km/h under zero RPM and kill the engine.
const LOW: f32 = 0.15;

/// What the game's engine tick has to work with, as it starts. Torques are at the engine unless
/// noted, wheel speeds in RPM, positive forward.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub rpm: f32,
    /// The engine's torque times the gear's torque ratio, as the game keeps it.
    pub geared_torque: f32,
    pub gear_ratio: f32,
    /// The engine's greatest torque (at the top of its curve, full throttle).
    pub max_torque: f32,
    /// The flywheel's moment of inertia.
    pub flywheel: f32,
    /// The game's ratio between the wheels' side and the engine's.
    pub wheel_ratio: f32,
    /// The driven wheels' moments of inertia added up; 0 while none is coupled.
    pub wheel_inertia: f32,
    /// The driven wheels' reaction on the geared side, as the game adds it up (negative holds
    /// the car back).
    pub reaction: f32,
    /// The gear's line: engine RPM at standstill, and per RPM of the wheels.
    pub line: (f32, f32),
    /// The driven wheels' mean speed.
    pub wheel_rpm: f32,
    pub idle: f32,
    pub max: f32,
}

impl Drive {
    fn usable(&self) -> bool {
        let finite = [
            self.rpm,
            self.geared_torque,
            self.wheel_inertia,
            self.reaction,
            self.line.0,
            self.wheel_rpm,
        ]
        .iter()
        .all(|v| v.is_finite());
        let positive = [
            self.gear_ratio,
            self.max_torque,
            self.flywheel,
            self.wheel_ratio,
            self.line.1,
            self.idle,
            self.max - self.idle,
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0);
        finite && positive && self.wheel_inertia >= 0.0 && self.max > self.line.0
    }

    /// The engine speed on the gear's line at a wheel speed, and back.
    fn on_line(&self, wheel_rpm: f32) -> f32 {
        self.line.0 + self.line.1 * wheel_rpm
    }

    fn wheels_for(&self, shaft: f32) -> f32 {
        (shaft - self.line.0) / self.line.1
    }

    /// The wheel speed (RPM) that stands for an engine speed on the gear's line, for the game's
    /// torque curve, which is looked up by wheel speed. At least standstill.
    pub fn seen_as(&self, rpm: f32) -> Option<f32> {
        (self.usable() && rpm.is_finite()).then(|| self.wheels_for(rpm).max(0.0))
    }

    /// The engine speed that neither drives nor brakes with the gear's shaft at `shaft` (a point
    /// on the line), and how much it moves with the shaft ([`LOW`]).
    fn met_at(&self, shaft: f32) -> (f32, f32) {
        let low = (LOW * self.wheels_for(self.max)).max(self.wheels_for(self.idle));
        let wheels = self.wheels_for(shaft);
        if wheels >= low {
            (shaft, 1.0)
        } else if wheels > 0.0 {
            let per_wheel = self.on_line(low) / low;
            (per_wheel * wheels, per_wheel / self.line.1)
        } else {
            (0.0, 0.0)
        }
    }
}

/// The engine and wheel speeds to use instead of the game's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slip {
    pub rpm: f32,
    /// The speed the driven wheels are set to (RPM).
    pub wheel_rpm: f32,
}

/// What the clutch is doing, for recordings ([`Clutch::mode`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The gear is out or the model doesn't apply.
    Off,
    Slipping,
    Locked,
    /// Holding the engine down near dying.
    Choked,
    /// Held down too long: the engine dies.
    Dead,
}

impl Mode {
    pub const NAMES: [&str; 5] = ["off", "slipping", "locked", "choked", "dead"];

    pub fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Clutch {
    /// The shaft's speed on the gear's line (engine RPM); `None` while the gear is out.
    shaft: Option<f32>,
    /// Engine and shaft turn as one since an earlier tick.
    locked: bool,
    /// The engine is near dying at the clutch's hands.
    pub choked: bool,
    /// How long it has been, s.
    choked_for: f32,
    /// The torque through the clutch, as a share of the engine's greatest.
    pub torque: f32,
    /// Last tick, for recordings: the engine speed on the game's line at the wheels' speed,
    /// the speed the clutch pulls the engine toward ([`Drive::met_at`]), and the idle
    /// control's push as a share of the greatest torque (0 when it gave none). NaN while the
    /// gear is out.
    pub line_rpm: f32,
    pub met_rpm: f32,
    pub idle_help: f32,
}

impl Default for Clutch {
    fn default() -> Self {
        Clutch::OUT
    }
}

impl Clutch {
    /// With the gear out.
    pub const OUT: Clutch = Clutch {
        shaft: None,
        locked: false,
        choked: false,
        choked_for: 0.0,
        torque: 0.0,
        line_rpm: f32::NAN,
        met_rpm: f32::NAN,
        idle_help: f32::NAN,
    };

    /// The gear is out, or the game is changing gear itself.
    pub fn clear(&mut self) {
        *self = Clutch::OUT;
    }

    /// The engine and the wheels turn at different speeds, so the gear isn't fully in yet.
    pub fn slipping(&self) -> bool {
        self.shaft.is_some() && !self.locked
    }

    /// The clutch has held the engine down for too long: it dies, whatever the gear and speed.
    pub fn dead(&self) -> bool {
        self.choked_for >= DIES_AFTER
    }

    pub fn mode(&self) -> Mode {
        if self.shaft.is_none() {
            Mode::Off
        } else if self.dead() {
            Mode::Dead
        } else if self.choked {
            Mode::Choked
        } else if self.locked {
            Mode::Locked
        } else {
            Mode::Slipping
        }
    }

    /// One engine tick with the gear in and the clutch engaged `share` (0 open, 1 closed).
    /// `None`: locked, and the game's own result stands; tell [`Clutch::follow`] what it was.
    pub fn tick(&mut self, d: &Drive, share: f32, dt: f32) -> Option<Slip> {
        self.choked = false;
        if !(d.usable() && dt > 0.0 && dt < 0.2) {
            self.clear();
            return None;
        }
        let share = if share.is_nan() {
            1.0
        } else {
            share.clamp(0.0, 1.0)
        };
        // Squared, as a real pedal bites: gentle at first touch. With no driven wheel coupled
        // (the handbrake, or the first tick) the engine runs free, as in the game.
        let coupled = d.wheel_inertia > 0.0;
        let made = d.geared_torque / d.gear_ratio;
        // Never less than what the engine makes now: a closed clutch that can't hold its engine
        // would leave the car standing at the limiter, whatever the car's numbers say.
        let holds = if coupled {
            HOLDS * d.max_torque.max(made.abs()) * share * share
        } else {
            0.0
        };

        // Uncoupled, the shaft turns with the wheels.
        let shaft = match self.shaft {
            Some(shaft) if coupled => shaft,
            _ => d.on_line(d.wheel_rpm),
        };
        let (met, moves) = d.met_at(shaft);
        self.line_rpm = d.on_line(d.wheel_rpm);
        self.met_rpm = met;

        let mut engine = made;
        self.idle_help = 0.0;
        if d.rpm < d.idle {
            let short = (d.idle - d.rpm) / (d.idle * (1.0 - IDLE_HELP_AT));
            let help = IDLE_HELP * moves.min(1.0) * d.max_torque * short.min(1.0);
            if help > engine {
                self.idle_help = help / d.max_torque;
                engine = help;
            }
        }

        // RPM gained this tick per unit of torque: the flywheel, and the shaft as the game has it
        // (the flywheel's inertia too, which is also what keeps the tires' reaction stable).
        let per_engine = RPM_PER_RAD_S * dt / d.flywheel;
        let per_shaft = RPM_PER_RAD_S * dt / (d.flywheel + d.wheel_inertia / d.wheel_ratio);
        // The torque that ends this tick with both at one speed.
        let to_lock = (d.rpm - met + per_engine * engine - moves * per_shaft * d.reaction)
            / (per_engine + moves * per_shaft * d.gear_ratio);
        let locks = coupled && to_lock.abs() <= holds;
        let mut torque = to_lock.clamp(-holds, holds);

        let mut rpm = d.rpm + per_engine * (engine - torque);
        let floor = CHOKED * d.idle;
        if rpm < floor && torque > 0.0 {
            self.choked = true;
            torque = (torque - (floor - rpm) / per_engine).max(0.0);
            rpm = floor.min(d.rpm + per_engine * (engine - torque));
        }
        let next = shaft + per_shaft * (torque * d.gear_ratio + d.reaction);
        self.torque = torque / d.max_torque;
        self.shaft = Some(next);

        self.choked_for = if self.choked {
            self.choked_for + dt
        } else {
            0.0
        };

        // Locked on the game's own line and over idle, its tick does the same sum.
        let was = std::mem::replace(&mut self.locked, locks && !self.choked);
        if was && self.locked && moves == 1.0 && next >= d.idle {
            return None;
        }
        Some(Slip {
            rpm: rpm.clamp(0.0, d.max + 100.0),
            wheel_rpm: d.wheels_for(next),
        })
    }

    /// The engine speed the game came to on a locked tick.
    pub fn follow(&mut self, rpm: f32) {
        if self.locked {
            self.shaft = Some(rpm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const RADIUS: f32 = 0.35;
    const MASS: f32 = 1800.0;
    const WHEELS_INERTIA: f32 = 6.0;

    /// A made-up tire: full grip at a tenth of the speed, or of [`CRAWL`] under it. Much stiffer
    /// and the game's own closed-clutch tick swings too, at this tick length.
    fn grip(wheel_rpm: f32, speed: f32) -> f32 {
        const CRAWL: f32 = 6.0;
        let slip = wheel_rpm / RPM_PER_RAD_S * RADIUS - speed;
        (slip / speed.abs().max(CRAWL) / 0.1).clamp(-1.0, 1.0)
    }

    /// A car on the game's engine and wheel ticks.
    struct Car {
        speed: f32,
        rpm: f32,
        wheel: f32,
        ground: f32,
        clutch: Clutch,
        line: (f32, f32),
        gear_ratio: f32,
        flywheel: f32,
        wheel_ratio: f32,
        torque: f32,
    }

    impl Car {
        /// `line` from the engine speeds at two road speeds.
        fn new(gear_ratio: f32, (v1, rpm1): (f32, f32), (v2, rpm2): (f32, f32)) -> Car {
            let wheel = |v: f32| v / RADIUS * RPM_PER_RAD_S;
            let slope = (rpm2 - rpm1) / (wheel(v2) - wheel(v1));
            Car {
                speed: 0.0,
                rpm: 800.0,
                wheel: 0.0,
                ground: 0.0,
                clutch: Clutch::default(),
                line: (rpm1 - slope * wheel(v1), slope),
                gear_ratio,
                flywheel: 0.5,
                wheel_ratio: 3.5,
                torque: 600.0,
            }
        }

        /// The Avenger's 3rd: idle at 6 m/s, 8100 RPM at 33.2.
        fn third() -> Car {
            Car::new(1.4, (6.0, 800.0), (33.2, 8100.0))
        }

        fn rolling(mut self, speed: f32, rpm: f32) -> Car {
            self.speed = speed;
            self.wheel = speed / RADIUS * RPM_PER_RAD_S;
            self.rpm = rpm;
            self
        }

        fn drive(&self, throttle: f32) -> Drive {
            // The game looks the curve up at the engine's own speed (`seen_as`).
            let curve = (0.4 + self.rpm / 5000.0 * 0.6).clamp(0.0, 1.0);
            let torque = self.torque
                * if throttle > 0.0 {
                    throttle * curve
                } else {
                    -0.1
                };
            Drive {
                rpm: self.rpm,
                geared_torque: torque * self.gear_ratio,
                gear_ratio: self.gear_ratio,
                max_torque: self.torque,
                flywheel: self.flywheel,
                wheel_ratio: self.wheel_ratio,
                wheel_inertia: WHEELS_INERTIA,
                reaction: self.ground / self.wheel_ratio,
                line: self.line,
                wheel_rpm: self.wheel,
                idle: 800.0,
                max: 8100.0,
            }
        }

        /// One tick; returns the car's acceleration (m/s²).
        fn tick(&mut self, throttle: f32, share: f32) -> f32 {
            let d = self.drive(throttle);
            let target = match self.clutch.tick(&d, share, DT) {
                Some(slip) => {
                    self.rpm = slip.rpm;
                    slip.wheel_rpm
                }
                None => {
                    self.rpm = game(&d, DT);
                    self.clutch.follow(self.rpm);
                    d.wheels_for(self.rpm)
                }
            };
            let force = grip(target, self.speed) * MASS * 9.8;
            self.ground = -force * RADIUS;
            self.wheel = target;
            let gain = force / MASS;
            self.speed += gain * DT;
            gain
        }
    }

    /// The game's own closed-clutch engine speed (`FUN_1406e01e8`, 2.50).
    fn game(d: &Drive, dt: f32) -> f32 {
        let net = d.geared_torque + d.reaction;
        let gain = net * dt / (d.flywheel + d.wheel_inertia / d.wheel_ratio) * RPM_PER_RAD_S;
        (d.rpm + gain).clamp(d.idle, d.max + 100.0)
    }

    #[test]
    fn a_slow_pedal_pulls_away_in_3rd() {
        let mut car = Car::third();
        car.rpm = 2500.0;
        let mut slipped = 0;
        for i in 0..600 {
            let share = (i as f32 / 180.0).min(1.0);
            car.tick(0.6, share);
            assert!(!car.clutch.choked, "tick {i}, {} rpm", car.rpm);
            slipped += usize::from(car.clutch.slipping());
        }
        assert!(slipped > 60, "{slipped}");
        assert!(!car.clutch.slipping() && car.speed > 8.0, "{}", car.speed);
    }

    #[test]
    fn a_dropped_clutch_at_idle_chokes_the_engine() {
        let mut car = Car::third();
        assert!((0..60).any(|_| {
            car.tick(0.0, 1.0);
            car.clutch.choked
        }));
        assert!(car.rpm >= 400.0 - 1.0);
    }

    /// Let in slowly at idle in 3rd, the engine creeps the car along gently, then dies.
    #[test]
    fn a_slow_pedal_at_idle_creeps_then_chokes() {
        let mut car = Car::third();
        let mut hardest = 0.0_f32;
        let choked = (0..300).any(|i| {
            hardest = hardest.max(car.tick(0.0, (i as f32 / 200.0).min(1.0)));
            car.clutch.choked
        });
        assert!(
            choked && hardest > 0.2 && hardest < 1.2,
            "{choked} {hardest}"
        );
    }

    #[test]
    fn a_clutch_dropped_at_idle_in_1st_creeps() {
        let mut car = Car::new(3.0, (1.4, 800.0), (14.0, 6600.0));
        for i in 0..240 {
            car.tick(0.0, 1.0);
            // Held down only while it gets the car moving (`gearbox::decide` lets 1st do that).
            assert!(
                !car.clutch.dead() || car.speed < 1.0,
                "tick {i}, {} rpm",
                car.rpm
            );
        }
        assert!(car.speed > 0.8, "{}", car.speed);
    }

    /// Let in while rolling back at 20 km/h the engine dies, dropped at once or off the throttle. A
    /// strong one at full throttle, with half a second on the pedal, drives out of it.
    #[test]
    fn rolling_back_into_1st_kills_the_engine_unless_it_pulls() {
        let dies = |throttle, ramp: f32| {
            let mut car = Car::new(3.0, (1.4, 800.0), (14.0, 6600.0)).rolling(-5.6, 800.0);
            car.torque = 1600.0;
            (0..180).any(|i| {
                car.tick(throttle, (i as f32 * DT / ramp).clamp(0.0, 1.0));
                car.clutch.dead()
            })
        };
        assert!(dies(0.0, 0.5) && dies(1.0, 0.01));
        assert!(!dies(1.0, 0.5));
    }

    /// Coasting down in 3rd off the throttle on a slight climb: the engine lugs on under idle and
    /// dies well below the speed that gives idle (6 m/s), not at it.
    #[test]
    fn coasting_down_in_gear_dies_well_under_idle() {
        let mut car = Car::third().rolling(9.0, 1600.0);
        let mut low = f32::MAX;
        let died = (0..3600).find(|_| {
            car.tick(0.0, 1.0);
            car.speed -= 0.4 * DT;
            low = low.min(car.rpm);
            car.clutch.dead()
        });
        assert!(
            died.is_some() && car.speed < 4.5 && car.speed > 1.0,
            "{}",
            car.speed
        );
    }

    /// Wheels that can't turn (a handbrake at speed) kill the engine, at full throttle too.
    #[test]
    fn locked_wheels_kill_the_engine() {
        let mut car = Car::third().rolling(18.0, 5000.0);
        let died = (0..60).position(|_| {
            let mut d = car.drive(1.0);
            d.wheel_rpm = 0.0;
            d.reaction = -4000.0;
            car.clutch.shaft = Some(d.on_line(0.0));
            if let Some(slip) = car.clutch.tick(&d, 1.0, DT) {
                car.rpm = slip.rpm;
            }
            car.clutch.dead()
        });
        assert!(died.is_some_and(|i| i > 8), "{died:?}");
    }

    /// The Avenger at 17 km/h in 3rd, clutch closed at 6,848 RPM: it died at once (2026-12-17).
    #[test]
    fn a_revving_engine_carries_the_car_into_the_gear() {
        let mut car = Car::third().rolling(4.7, 6848.0);
        let mut before = car.rpm;
        for i in 0..120 {
            car.tick(0.82, 1.0);
            assert!(!car.clutch.choked, "tick {i}");
            if car.clutch.slipping() {
                assert!(car.rpm < before + 1.0, "tick {i}");
                before = car.rpm;
            }
        }
        assert!(!car.clutch.slipping() && car.speed > 6.0, "{}", car.speed);
    }

    #[test]
    fn a_closed_clutch_is_the_games_own_drive() {
        let d = Car::third().drive(0.0);
        let rpm = d.on_line(20.0 / RADIUS * RPM_PER_RAD_S);
        let mut car = Car::third().rolling(20.0, rpm);
        let gains: Vec<f32> = (0..120).map(|_| car.tick(0.5, 1.0)).collect();
        let mut own = Car::third().rolling(20.0, rpm);
        for (i, gain) in gains.iter().enumerate() {
            let d = own.drive(0.5);
            own.rpm = game(&d, DT);
            own.wheel = d.wheels_for(own.rpm);
            let grip = grip(own.wheel, own.speed);
            own.ground = -grip * MASS * 9.8 * RADIUS;
            own.speed += grip * 9.8 * DT;
            // The first tick is the model's: it can't know yet that they turn as one.
            assert!(
                i < 10 || (gain - grip * 9.8).abs() < 0.05,
                "tick {i}: {gain} {grip}"
            );
        }
        assert!((own.speed - car.speed).abs() < 0.05);
    }

    /// Half a clutch at the gear's speed braked at 0.25 g, a closed one at 0.10 to 0.15.
    #[test]
    fn half_a_clutch_doesnt_brake_harder_than_a_closed_one() {
        let coast = |share: f32| {
            let d = Car::third().drive(0.0);
            let rpm = d.on_line(20.0 / RADIUS * RPM_PER_RAD_S);
            let mut car = Car::third().rolling(20.0, rpm);
            (0..60).for_each(|_| {
                car.tick(0.0, share);
            });
            20.0 - car.speed
        };
        assert!(coast(1.0) > 0.1, "{}", coast(1.0));
        assert!(coast(0.5) <= coast(1.0) * 1.02, "{}", coast(0.5));
        assert!(coast(0.1) < coast(1.0) * 0.6, "{}", coast(0.1));
    }

    /// An idling engine let into a gear: the car gives it its speed, gently for a light pedal.
    #[test]
    fn a_downshift_at_idle_tugs_no_harder_than_the_clutch_holds() {
        let hardest = |share: f32| {
            let mut car = Car::third().rolling(20.0, 800.0);
            let hardest = (0..240).map(|_| car.tick(0.0, share)).fold(0.0, f32::min);
            (hardest, car.clutch.slipping())
        };
        let (full, slips) = hardest(1.0);
        assert!(!slips);
        let (light, _) = hardest(0.3);
        assert!(light > full * 0.5, "{light} {full}");
    }

    /// A line that crosses standstill far over idle (the Avenger's 2nd).
    #[test]
    fn a_high_line_pulls_forward_from_a_stop() {
        let mut car = Car::new(2.2, (0.0, 2244.0), (29.6, 8100.0));
        car.rpm = 1800.0;
        for i in 0..400 {
            car.tick(0.5, (i as f32 / 120.0).min(1.0));
            assert!(car.speed > -0.01, "tick {i}: {}", car.speed);
            assert!(!car.clutch.choked, "tick {i}");
        }
        assert!(!car.clutch.slipping() && car.speed > 5.0, "{}", car.speed);
    }

    /// A gear whose line reaches idle only at 34 m/s (the Caliburn's 6th) held at 25 m/s with
    /// the clutch closed: the engine stalled, at full throttle too (G923, 2026-12-17).
    #[test]
    fn a_tall_gear_under_its_band_lugs_without_dying() {
        for throttle in [0.0, 1.0] {
            let mut car = Car::new(0.23, (34.0, 800.0), (43.0, 9000.0)).rolling(25.0, 2000.0);
            for i in 0..240 {
                car.tick(throttle, 1.0);
                assert!(!car.clutch.choked, "{throttle}, tick {i}: {} rpm", car.rpm);
            }
            assert!(
                car.rpm > 400.0 && car.rpm < 800.0,
                "{throttle}: {} rpm",
                car.rpm
            );
        }
        // Off the throttle it doesn't push the car along (4th from 35 mph, 2026-12-17).
        let mut car = Car::new(0.32, (23.4, 800.0), (34.0, 9000.0)).rolling(15.6, 520.0);
        for _ in 0..600 {
            car.tick(0.0, 1.0);
        }
        // No road drag here: next to nothing gained in 10 s.
        assert!(car.speed < 15.7, "{}", car.speed);
        // Far under it, the engine dies.
        let mut car = Car::new(0.23, (34.0, 800.0), (43.0, 9000.0)).rolling(8.0, 800.0);
        assert!((0..120).any(|_| {
            car.tick(0.0, 1.0);
            car.clutch.dead()
        }));
    }

    /// Whatever the car's numbers, the clutch takes up once: it doesn't chatter between
    /// slipping and locked, and the car is never thrown backward.
    #[test]
    fn it_takes_up_once_on_any_car() {
        for flywheel in [0.5, 1.5, 5.0] {
            for wheel_ratio in [2.0, 3.5, 6.0, 15.0, 20.0] {
                for torque in [250.0, 600.0, 1500.0] {
                    let mut car = Car::third();
                    (car.flywheel, car.wheel_ratio, car.torque) = (flywheel, wheel_ratio, torque);
                    car.rpm = 4000.0;
                    let (mut takes_up, mut slipped) = (0, true);
                    for i in 0..900 {
                        let gain = car.tick(0.7, (i as f32 / 200.0).min(1.0));
                        let slipping = car.clutch.slipping();
                        takes_up += u32::from(slipped && !slipping);
                        slipped = slipping;
                        let car_is = format!("{flywheel} {wheel_ratio} {torque}, tick {i}");
                        assert!(gain > -1.0, "{car_is}: {gain}");
                        assert!(car.rpm.is_finite() && car.rpm >= 399.0, "{car_is}");
                    }
                    let car_is = format!("{flywheel} {wheel_ratio} {torque}");
                    assert!(takes_up <= 2, "{car_is}: {takes_up}");
                    assert!(!slipped, "{car_is}: {} m/s, {} rpm", car.speed, car.rpm);
                }
            }
        }
    }

    /// A greatest torque read far too low (1 for 600, 2026-12-17) left the engine at the limiter
    /// and the car standing.
    #[test]
    fn a_closed_clutch_always_drives_the_car() {
        let mut car = Car::third();
        car.rpm = 6000.0;
        for _ in 0..600 {
            let mut d = car.drive(1.0);
            d.max_torque = 1.0;
            let target = match car.clutch.tick(&d, 1.0, DT) {
                Some(slip) => {
                    car.rpm = slip.rpm;
                    slip.wheel_rpm
                }
                None => {
                    car.rpm = game(&d, DT);
                    car.clutch.follow(car.rpm);
                    d.wheels_for(car.rpm)
                }
            };
            let force = grip(target, car.speed) * MASS * 9.8;
            car.ground = -force * RADIUS;
            car.wheel = target;
            car.speed += force / MASS * DT;
        }
        assert!(!car.clutch.slipping() && car.speed > 8.0, "{}", car.speed);
    }

    /// The handbrake uncouples the driven wheels in the game.
    #[test]
    fn the_handbrake_leaves_the_engine_free() {
        let mut car = Car::third().rolling(15.0, 3000.0);
        car.tick(0.5, 1.0);
        let mut d = car.drive(0.8);
        (d.wheel_inertia, d.reaction, d.wheel_rpm) = (0.0, 0.0, 0.0);
        let slip = car.clutch.tick(&d, 1.0, DT).unwrap();
        assert!(slip.rpm > d.rpm && slip.wheel_rpm.abs() < 1e-3, "{slip:?}");
        assert!(!car.clutch.choked && car.clutch.slipping());
    }

    #[test]
    fn the_engine_is_seen_at_its_own_speed() {
        let d = Car::third().drive(0.5);
        assert!((d.on_line(d.seen_as(5000.0).unwrap()) - 5000.0).abs() < 0.1);
        let high = Car::new(2.2, (0.0, 2244.0), (29.6, 8100.0)).drive(0.5);
        assert_eq!(high.seen_as(1000.0), Some(0.0));
        assert_eq!(high.seen_as(f32::NAN), None);
    }

    #[test]
    fn the_mode_follows_the_clutch() {
        let mut car = Car::third();
        assert_eq!(car.clutch.mode(), Mode::Off);
        car.rpm = 4000.0;
        car.tick(0.7, 0.2);
        assert_eq!(car.clutch.mode(), Mode::Slipping);
        assert!(car.clutch.line_rpm.is_finite() && car.clutch.met_rpm.is_finite());
        let mut stopped = Car::third();
        let dead = (0..60).any(|_| {
            stopped.tick(0.0, 1.0);
            stopped.clutch.mode() == Mode::Dead
        });
        assert!(dead && stopped.clutch.idle_help > 0.0);
    }

    #[test]
    fn unreadable_values_leave_the_game_alone() {
        let mut clutch = Clutch::default();
        let mut d = Car::third().drive(0.5);
        d.flywheel = 0.0;
        assert_eq!(clutch.tick(&d, 0.5, DT), None);
        d.flywheel = 0.5;
        d.reaction = f32::NAN;
        assert_eq!(clutch.tick(&d, 0.5, DT), None);
        assert!(!clutch.slipping());
    }
}
