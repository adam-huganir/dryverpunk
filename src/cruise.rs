//! Cruise control and a speed limiter, on the plugin's own throttle: what they give goes to the
//! game in place of the pedal, so the engine, clutch, gearbox and force feedback all see it
//! (docs/using/cruise-control.md).
//!
//! - **Cruise** holds a set speed with the throttle only: it closes the throttle on a downhill
//!   and never brakes, as a real one does. Pressing the throttle past what cruise gives drives
//!   the car while held, then cruise takes over again. The brake, the clutch, the handbrake,
//!   neutral, a stall, an impact, lugging the engine or falling under its lowest speed cancel
//!   it, with the reason.
//! - **The limiter** cuts the throttle above a set speed and never brakes. A kickdown (the
//!   throttle past [`KICKDOWN`]) passes it while held.
//!
//! One is on at a time: switching one on switches the other off. Speeds are m/s inside, km/h in
//! the settings and messages.

use std::time::Duration;

/// Throttle per m/s of speed error.
const KP: f32 = 0.12;
/// Throttle per m/s of error per second.
const KI: f32 = 0.05;
/// The throttle past which the limiter lets the driver through.
pub const KICKDOWN: f32 = 0.95;
/// Pedal travel that counts as pressing the brake, against the pedal's noise.
const BRAKE_CANCEL: f32 = 0.05;
/// A speed drop that's an impact, m/s², not braking or a climb (about 2 g).
const IMPACT: f32 = 20.0;
/// How long + or − is held before it steps by the hold step, and how often after that.
const REPEAT_AFTER: Duration = Duration::from_millis(500);
/// The step while + or − is held, km/h.
const HOLD_STEP_KMH: f32 = 5.0;
/// The limiter's lowest limit, km/h.
const LIMITER_MIN_KMH: f32 = 10.0;

pub const KMH: f32 = 3.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Cruise,
    Limiter,
}

/// Why cruise switched itself off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancel {
    Brake,
    Clutch,
    Handbrake,
    Neutral,
    Stalled,
    TooSlow,
    Lugging,
    Impact,
    LeftCar,
}

impl Cancel {
    pub fn reason(self) -> &'static str {
        match self {
            Cancel::Brake => "brake",
            Cancel::Clutch => "clutch",
            Cancel::Handbrake => "handbrake",
            Cancel::Neutral => "neutral",
            Cancel::Stalled => "engine off",
            Cancel::TooSlow => "too slow",
            Cancel::Lugging => "engine lugging, shift down",
            Cancel::Impact => "impact",
            Cancel::LeftCar => "left the car",
        }
    }
}

/// The driver's presses this tick (each true on the tick it went down) and holds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Buttons {
    /// Cruise on at the current speed, or off.
    pub cruise: bool,
    /// Cruise back on at the last set speed.
    pub resume: bool,
    /// The set speed up or down; `*_held` while held, for the repeat.
    pub up: bool,
    pub down: bool,
    pub up_held: bool,
    pub down_held: bool,
    /// The limiter on at the current speed, or off.
    pub limiter: bool,
}

/// The car this tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Car {
    /// In a car, driving, out of menus.
    pub driving: bool,
    /// Forward speed, m/s (negative backward).
    pub speed: f32,
    /// The driver's pedals, 0..1.
    pub throttle: f32,
    pub brake: f32,
    /// The clutch pedal past its bite (manual gearbox).
    pub clutch_in: bool,
    pub handbrake: bool,
    /// The manual gearbox is in neutral.
    pub neutral: bool,
    pub stalled: bool,
    /// The engine turns under idle + a margin in gear (manual gearbox).
    pub lugging: bool,
}

/// The settings it uses.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Cruise's lowest speed, km/h.
    pub min_kmh: f32,
    /// The + and − step per press, km/h.
    pub step_kmh: f32,
    /// The limiter lets a kickdown through.
    pub kickdown: bool,
}

/// What happened this tick, for the status, the HUD message and the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    On(Mode, f32),
    Set(Mode, f32),
    Off(Mode),
    Cancelled(Cancel),
    /// Cruise couldn't come on (under its lowest speed, or no speed to resume).
    Refused(&'static str),
}

#[derive(Debug, Default)]
pub struct Cruise {
    mode: Option<Mode>,
    /// The set speed, m/s.
    target: f32,
    /// Cruise's last set speed, for resume.
    last_cruise: Option<f32>,
    /// The controller's integral, throttle 0..1.
    integral: f32,
    /// The last tick's speed, for the impact check.
    last_speed: Option<f32>,
    /// How long + or − has been held, and when it last stepped while held.
    held_for: Duration,
    repeated: Duration,
    /// The throttle it gave last tick (for recordings).
    pub output: f32,
}

impl Cruise {
    pub fn mode(&self) -> Option<Mode> {
        self.mode
    }

    /// The set speed, m/s, while on.
    pub fn target(&self) -> Option<f32> {
        self.mode.map(|_| self.target)
    }

    /// The throttle to send this tick in place of `car.throttle`, and what changed.
    pub fn update(
        &mut self,
        b: &Buttons,
        car: &Car,
        s: &Settings,
        dt: Duration,
    ) -> (f32, Option<Event>) {
        let dt_s = dt.as_secs_f32().min(0.1);
        let decel = self
            .last_speed
            .filter(|_| !dt.is_zero())
            .map_or(0.0, |last| (last - car.speed) / dt.as_secs_f32());
        self.last_speed = car.driving.then_some(car.speed);
        let mut event = self.buttons(b, car, s, dt);
        if self.mode == Some(Mode::Cruise)
            && let Some(cancel) = cancel(car, s, decel)
        {
            self.mode = None;
            event = Some(Event::Cancelled(cancel));
        }
        if self.mode == Some(Mode::Limiter) && !car.driving {
            self.mode = None;
            event = Some(Event::Off(Mode::Limiter));
        }
        let error = self.target - car.speed;
        let throttle = match self.mode {
            None => car.throttle,
            Some(Mode::Cruise) => {
                let given = (KP * error + self.integral).clamp(0.0, 1.0);
                // No wind-up while the driver drives past it.
                if car.throttle <= given {
                    self.integral = (self.integral + KI * error * dt_s).clamp(0.0, 1.0);
                }
                car.throttle.max(given)
            }
            Some(Mode::Limiter) => {
                let allowed = (KP * error + self.integral).clamp(0.0, 1.0);
                if s.kickdown && car.throttle >= KICKDOWN {
                    car.throttle
                } else {
                    // Only winds while it limits, so it doesn't hold back a pedal under the limit.
                    if car.throttle >= allowed || error < 0.0 {
                        self.integral = (self.integral + KI * error * dt_s).clamp(0.0, 1.0);
                    } else {
                        self.integral = 1.0;
                    }
                    car.throttle.min(allowed)
                }
            }
        };
        self.output = throttle;
        (throttle, event)
    }

    fn buttons(&mut self, b: &Buttons, car: &Car, s: &Settings, dt: Duration) -> Option<Event> {
        let speed = car.speed;
        if b.cruise {
            if self.mode == Some(Mode::Cruise) {
                self.mode = None;
                return Some(Event::Off(Mode::Cruise));
            }
            return self.start_cruise(speed, car, s);
        }
        if b.resume {
            let Some(target) = self.last_cruise else {
                return Some(Event::Refused("no speed set yet"));
            };
            if speed * KMH < s.min_kmh {
                return Some(Event::Refused("too slow"));
            }
            self.mode = Some(Mode::Cruise);
            self.target = target;
            self.integral = car.throttle;
            return Some(Event::On(Mode::Cruise, target));
        }
        if b.limiter {
            if self.mode == Some(Mode::Limiter) {
                self.mode = None;
                return Some(Event::Off(Mode::Limiter));
            }
            self.mode = Some(Mode::Limiter);
            self.target = speed.max(LIMITER_MIN_KMH / KMH);
            self.integral = 1.0;
            return Some(Event::On(Mode::Limiter, self.target));
        }
        let mode = self.mode?;
        // + and −: a step per press, then the hold step while held.
        let dir = f32::from(i8::from(b.up_held) - i8::from(b.down_held));
        let mut step_kmh = 0.0;
        if b.up || b.down {
            self.held_for = Duration::ZERO;
            self.repeated = Duration::ZERO;
            step_kmh = f32::from(i8::from(b.up) - i8::from(b.down)) * s.step_kmh;
        } else if dir != 0.0 {
            self.held_for += dt;
            if self.held_for >= REPEAT_AFTER && self.held_for - self.repeated >= REPEAT_AFTER {
                self.repeated = self.held_for;
                step_kmh = dir * HOLD_STEP_KMH;
            }
        } else {
            self.held_for = Duration::ZERO;
            self.repeated = Duration::ZERO;
        }
        if step_kmh == 0.0 {
            return None;
        }
        let lowest = match mode {
            Mode::Cruise => s.min_kmh,
            Mode::Limiter => LIMITER_MIN_KMH,
        };
        let kmh = (self.target * KMH + step_kmh).max(lowest).round();
        self.target = kmh / KMH;
        if mode == Mode::Cruise {
            self.last_cruise = Some(self.target);
        }
        Some(Event::Set(mode, self.target))
    }

    fn start_cruise(&mut self, speed: f32, car: &Car, s: &Settings) -> Option<Event> {
        if speed * KMH < s.min_kmh {
            return Some(Event::Refused("too slow"));
        }
        if let Some(c) = cancel(car, s, 0.0) {
            return Some(Event::Refused(c.reason()));
        }
        self.mode = Some(Mode::Cruise);
        self.target = (speed * KMH).round() / KMH;
        self.last_cruise = Some(self.target);
        // From the pedal it has now, so taking over doesn't jolt the car.
        self.integral = car.throttle;
        Some(Event::On(Mode::Cruise, self.target))
    }
}

/// What cancels cruise this tick, if anything (`decel`: the speed drop, m/s²).
fn cancel(car: &Car, s: &Settings, decel: f32) -> Option<Cancel> {
    if !car.driving {
        Some(Cancel::LeftCar)
    } else if car.brake > BRAKE_CANCEL {
        Some(Cancel::Brake)
    } else if car.clutch_in {
        Some(Cancel::Clutch)
    } else if car.handbrake {
        Some(Cancel::Handbrake)
    } else if car.neutral {
        Some(Cancel::Neutral)
    } else if car.stalled {
        Some(Cancel::Stalled)
    } else if decel > IMPACT {
        Some(Cancel::Impact)
    } else if car.lugging {
        Some(Cancel::Lugging)
    } else if car.speed * KMH < s.min_kmh - 5.0 {
        Some(Cancel::TooSlow)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: Duration = Duration::from_millis(16);
    const S: Settings = Settings {
        min_kmh: 30.0,
        step_kmh: 1.0,
        kickdown: true,
    };

    fn car(kmh: f32, throttle: f32) -> Car {
        Car {
            driving: true,
            speed: kmh / KMH,
            throttle,
            ..Car::default()
        }
    }

    type Change = fn(&mut Car);

    fn press(f: impl FnOnce(&mut Buttons)) -> Buttons {
        let mut b = Buttons::default();
        f(&mut b);
        b
    }

    /// A car whose speed moves by (throttle − drag) each tick, for the controller.
    fn drive(c: &mut Cruise, kmh: &mut f32, ticks: usize, pedal: f32, drag: f32) -> f32 {
        let mut out = 0.0;
        for _ in 0..ticks {
            out = c.update(&Buttons::default(), &car(*kmh, pedal), &S, DT).0;
            *kmh += (out * 6.0 - drag) * DT.as_secs_f32() * KMH;
        }
        out
    }

    #[test]
    fn cruise_comes_on_at_the_speed_and_holds_it() {
        let mut c = Cruise::default();
        let (out, ev) = c.update(&press(|b| b.cruise = true), &car(80.0, 0.3), &S, DT);
        assert_eq!(ev, Some(Event::On(Mode::Cruise, 80.0 / KMH)));
        // Takes over from the pedal without a drop.
        assert!((out - 0.3).abs() < 0.01, "{out}");
        let mut kmh = 80.0;
        // Foot off, a road that takes 0.25 throttle to hold.
        drive(&mut c, &mut kmh, 2000, 0.0, 1.5);
        assert!((kmh - 80.0).abs() < 1.0, "{kmh}");
        assert_eq!(c.mode(), Some(Mode::Cruise));
    }

    #[test]
    fn cruise_closes_the_throttle_downhill_and_never_brakes() {
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(60.0, 0.2), &S, DT);
        let mut kmh = 60.0;
        let out = drive(&mut c, &mut kmh, 500, 0.0, -2.0);
        assert_eq!(out, 0.0);
        assert!(kmh > 60.0);
    }

    #[test]
    fn the_throttle_overrides_cruise_while_pressed() {
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(60.0, 0.2), &S, DT);
        let (out, _) = c.update(&Buttons::default(), &car(60.0, 0.9), &S, DT);
        assert_eq!(out, 0.9);
        assert_eq!(c.mode(), Some(Mode::Cruise));
    }

    #[test]
    fn each_cancel_switches_cruise_off_with_its_reason() {
        let cases: [(Change, Cancel); 7] = [
            (|c| c.brake = 0.2, Cancel::Brake),
            (|c| c.clutch_in = true, Cancel::Clutch),
            (|c| c.handbrake = true, Cancel::Handbrake),
            (|c| c.neutral = true, Cancel::Neutral),
            (|c| c.stalled = true, Cancel::Stalled),
            (|c| c.lugging = true, Cancel::Lugging),
            (|c| c.driving = false, Cancel::LeftCar),
        ];
        for (change, why) in cases {
            let mut c = Cruise::default();
            c.update(&press(|b| b.cruise = true), &car(70.0, 0.2), &S, DT);
            let mut now = car(70.0, 0.2);
            change(&mut now);
            let (_, ev) = c.update(&Buttons::default(), &now, &S, DT);
            assert_eq!(ev, Some(Event::Cancelled(why)));
            assert_eq!(c.mode(), None);
        }
        // A light brush of the brake pedal doesn't.
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(70.0, 0.2), &S, DT);
        let mut now = car(70.0, 0.2);
        now.brake = 0.02;
        assert_eq!(c.update(&Buttons::default(), &now, &S, DT).1, None);
    }

    #[test]
    fn an_impact_and_falling_too_slow_cancel() {
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(70.0, 0.2), &S, DT);
        // 70 to 50 km/h in one tick.
        let (_, ev) = c.update(&Buttons::default(), &car(50.0, 0.2), &S, DT);
        assert_eq!(ev, Some(Event::Cancelled(Cancel::Impact)));
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(32.0, 0.2), &S, DT);
        let (_, ev) = c.update(
            &Buttons::default(),
            &car(24.0, 0.2),
            &S,
            Duration::from_secs(1),
        );
        assert_eq!(ev, Some(Event::Cancelled(Cancel::TooSlow)));
    }

    #[test]
    fn cruise_wont_come_on_too_slow_or_braking_and_resumes_the_last_speed() {
        let mut c = Cruise::default();
        assert_eq!(
            c.update(&press(|b| b.cruise = true), &car(20.0, 0.2), &S, DT)
                .1,
            Some(Event::Refused("too slow"))
        );
        assert_eq!(
            c.update(&press(|b| b.resume = true), &car(50.0, 0.2), &S, DT)
                .1,
            Some(Event::Refused("no speed set yet"))
        );
        let mut braking = car(60.0, 0.0);
        braking.brake = 0.5;
        assert_eq!(
            c.update(&press(|b| b.cruise = true), &braking, &S, DT).1,
            Some(Event::Refused("brake"))
        );
        c.update(&press(|b| b.cruise = true), &car(90.0, 0.3), &S, DT);
        c.update(&Buttons::default(), &braking, &S, DT);
        assert_eq!(c.mode(), None);
        let (_, ev) = c.update(&press(|b| b.resume = true), &car(60.0, 0.0), &S, DT);
        assert_eq!(ev, Some(Event::On(Mode::Cruise, 90.0 / KMH)));
    }

    #[test]
    fn plus_and_minus_step_by_a_press_then_faster_while_held() {
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(80.0, 0.2), &S, DT);
        c.update(
            &press(|b| {
                b.up = true;
                b.up_held = true;
            }),
            &car(80.0, 0.2),
            &S,
            DT,
        );
        assert!((c.target().unwrap() * KMH - 81.0).abs() < 0.01);
        // Held 1.1 s: two hold steps of 5.
        for _ in 0..69 {
            c.update(&press(|b| b.up_held = true), &car(80.0, 0.2), &S, DT);
        }
        assert!(
            (c.target().unwrap() * KMH - 91.0).abs() < 0.01,
            "{}",
            c.target().unwrap() * KMH
        );
        c.update(
            &press(|b| {
                b.down = true;
                b.down_held = true;
            }),
            &car(80.0, 0.2),
            &S,
            DT,
        );
        assert!((c.target().unwrap() * KMH - 90.0).abs() < 0.01);
        // Never under the lowest speed.
        for _ in 0..80 {
            c.update(&press(|b| b.down = true), &car(80.0, 0.2), &S, DT);
        }
        assert!((c.target().unwrap() * KMH - 30.0).abs() < 0.01);
    }

    #[test]
    fn the_limiter_cuts_the_throttle_over_the_limit_with_a_kickdown() {
        let mut c = Cruise::default();
        let (_, ev) = c.update(&press(|b| b.limiter = true), &car(50.0, 0.4), &S, DT);
        assert_eq!(ev, Some(Event::On(Mode::Limiter, 50.0 / KMH)));
        // Under the limit the pedal is the driver's.
        assert_eq!(
            c.update(&Buttons::default(), &car(40.0, 0.6), &S, DT).0,
            0.6
        );
        let mut kmh = 40.0;
        drive(&mut c, &mut kmh, 2000, 0.9, 1.0);
        assert!(kmh < 51.5, "{kmh}");
        assert!(kmh > 47.0, "{kmh}");
        // Kickdown passes it.
        assert_eq!(
            c.update(&Buttons::default(), &car(55.0, 1.0), &S, DT).0,
            1.0
        );
        // The brake doesn't switch the limiter off.
        let mut braking = car(50.0, 0.0);
        braking.brake = 1.0;
        c.update(&Buttons::default(), &braking, &S, DT);
        assert_eq!(c.mode(), Some(Mode::Limiter));
    }

    #[test]
    fn one_at_a_time_and_the_same_button_switches_off() {
        let mut c = Cruise::default();
        c.update(&press(|b| b.cruise = true), &car(70.0, 0.2), &S, DT);
        c.update(&press(|b| b.limiter = true), &car(70.0, 0.2), &S, DT);
        assert_eq!(c.mode(), Some(Mode::Limiter));
        let (_, ev) = c.update(&press(|b| b.limiter = true), &car(70.0, 0.2), &S, DT);
        assert_eq!(ev, Some(Event::Off(Mode::Limiter)));
        c.update(&press(|b| b.cruise = true), &car(70.0, 0.2), &S, DT);
        let (_, ev) = c.update(&press(|b| b.cruise = true), &car(70.0, 0.2), &S, DT);
        assert_eq!(ev, Some(Event::Off(Mode::Cruise)));
        assert_eq!(c.mode(), None);
    }
}
