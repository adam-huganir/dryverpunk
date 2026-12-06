//! The drive log (setting `debug.drive_log`): what the car and the force feedback are doing,
//! in the plugin log, so a drive can be read back afterwards without a recording. Ported from
//! Hardwired's log, which answered most "why did the wheel do that" questions on its own.
//!
//! - `car:` once per car: its name, record, mass, axles and tire radius.
//! - `drive:` twice a second while driving: speed, yaw rate, steering angle, front slip and
//!   the weight it gives, load, the forces, the cue playing, wheelspin, brake slip, flat
//!   tires, wall grind, the pedals and the gear.
//! - `wheel N:` every two seconds: each wheel's surface speed, ground speed, slip ratio, load,
//!   suspension and surface.
//! - Events as they happen: `gear:` (with the RPM and the driven wheels' slip over the next
//!   half second), `gate:`, `air:`, `tire:`, `grind:`, `lock:`.

use std::time::{Duration, Instant};

use dryverpunk_core::car::Chassis;
use dryverpunk_core::ffb::{self, Cue, Gate, GrindStart};
use red4ext_rs::SdkEnv;
use red4ext_rs::log::info;

use super::Tick;
use crate::game;
use crate::natives::car;

const DRIVE_EVERY: Duration = Duration::from_millis(500);
const WHEELS_EVERY: Duration = Duration::from_secs(2);
/// How long after a gear change the RPM and the wheels' slip are watched.
const SHIFT_WATCH: Duration = Duration::from_millis(500);
/// How long to wait for the CET mod to name a new car before logging it unnamed.
const NAME_WAIT: Duration = Duration::from_secs(3);

/// A gear change being watched.
struct Shift {
    at: Instant,
    from: i32,
    to: i32,
    rpm: f32,
    speed: f32,
    /// The largest slip ratio seen since, and its wheel.
    peak: (f32, usize),
}

pub(super) struct DriveLog {
    vehicle: usize,
    vehicle_since: Instant,
    named: bool,
    last_drive: Instant,
    last_wheels: Instant,
    gear: Option<i32>,
    shift: Option<Shift>,
    gate: Option<Gate>,
    flat: u8,
    air_since: Option<Instant>,
    grind_since: Option<Instant>,
    locked: bool,
    /// The front suspension's range against its average since the last `drive:` line, m.
    heave: (f32, f32),
}

impl Default for DriveLog {
    fn default() -> Self {
        let now = Instant::now();
        DriveLog {
            vehicle: 0,
            vehicle_since: now,
            named: false,
            last_drive: now,
            last_wheels: now,
            gear: None,
            shift: None,
            gate: None,
            flat: 0,
            air_since: None,
            grind_since: None,
            locked: false,
            heave: (0.0, 0.0),
        }
    }
}

fn cue_name(cue: Cue) -> &'static str {
    match cue {
        Cue::None => "-",
        Cue::FrontBuzz => "front slip",
        Cue::RearRumble => "rear slip",
        Cue::Wheelspin => "wheelspin",
        Cue::Thump => "impact",
        Cue::Stall => "stalled",
        Cue::Limiter => "rev limiter",
        Cue::Road => "road",
        Cue::Shift => "gear shift",
        Cue::Engine => "engine",
        Cue::Brake => "brake slip",
        Cue::Lockup => "wheels locked",
        Cue::Grind => "wall grind",
    }
}

fn gear_name(gear: i32) -> String {
    match gear {
        -1 => "N".into(),
        0 => "R".into(),
        g => g.to_string(),
    }
}

fn flat_names(bits: u8) -> String {
    let names = ["front left", "front right", "rear right", "rear left"];
    let flat: Vec<&str> = names
        .iter()
        .enumerate()
        .filter(|(i, _)| bits & (1 << i) != 0)
        .map(|(_, n)| *n)
        .collect();
    if flat.is_empty() {
        "none".into()
    } else {
        flat.join(", ")
    }
}

/// The largest slip ratio among the wheels on the ground, and its wheel.
fn peak_ratio(ch: &Chassis) -> Option<(f32, usize)> {
    (0..4)
        .filter_map(|w| ffb::slip_ratio(ch, w).map(|r| (r, w)))
        .fold(None, |best: Option<(f32, usize)>, x| match best {
            Some(b) if b.0.abs() >= x.0.abs() => Some(b),
            _ => Some(x),
        })
}

impl DriveLog {
    /// Called every tick after the FFB. `on` is the setting; off, the trackers still follow
    /// along so turning it on mid-drive logs no stale events.
    pub(super) fn update(
        &mut self,
        env: &SdkEnv,
        on: bool,
        t: &Tick,
        out: &ffb::Output,
        c: &ffb::Conditions,
    ) {
        let now = Instant::now();
        let chassis = c.chassis.as_ref();
        if t.vehicle != self.vehicle {
            *self = DriveLog {
                vehicle: t.vehicle,
                gate: self.gate,
                ..DriveLog::default()
            };
        }
        if self.gate != Some(out.gate) {
            if on && let Some(before) = self.gate {
                info!(env, "gate: {} -> {}", before.name(), out.gate.name());
            }
            self.gate = Some(out.gate);
        }
        if t.vehicle == 0 {
            return;
        }
        self.car(env, on, t, chassis, now);
        self.events(env, on, t, out, c, chassis, now);
        if !c.driving {
            return;
        }
        let tires = &out.tires;
        self.heave = (self.heave.0.min(tires.heave), self.heave.1.max(tires.heave));
        if on && now.duration_since(self.last_drive) >= DRIVE_EVERY {
            self.last_drive = now;
            let (throttle, brake) = t.pedals.map_or((0.0, 0.0), |p| (p.throttle, p.brake));
            let game_gear = t
                .refs
                .map(|(gear, _)| gear)
                .filter(|g| g.is_finite())
                .map_or("?".into(), |g| gear_name(g as i32));
            info!(
                env,
                "drive: v {:.1} m/s yaw {:+.2} rad/s road {:+.1} deg | front slip {:.1} deg (motion {:+.1}) grip use {:.2} weight {:.2} load {:.2} (body {:.2} g, front {:.0} of {:.0} N) | aligning {:+.2} pull {:+.2} heave {:+.2} (front susp {:+.1} cm, {:+.1} / {:+.1} since) wobble {:+.2} | force {:+.2} cue {} {:.2} at {:.0} Hz | spin {:.2} brake slip {:.2} lock={} flat={} grind={:.1} lift={} down={} air={} | pedals T {:.2} B {:.2} | gear {} (game {}) rpm {}",
                t.speed,
                out.yaw_rate.to_radians(),
                c.road_wheel.map_or(f32::NAN, f32::to_degrees),
                chassis
                    .and_then(ffb::front_tire_slip)
                    .map_or(f32::NAN, f32::to_degrees),
                out.slip_angle,
                out.grip_use,
                out.tire_weight,
                tires.load_factor,
                tires.vert_g,
                tires.front_load,
                tires.rest_load,
                out.aligning,
                tires.pull,
                tires.heave_force,
                tires.heave * 100.0,
                self.heave.0 * 100.0,
                self.heave.1 * 100.0,
                tires.wobble,
                out.force,
                cue_name(out.cue),
                out.vibration,
                out.vibration_hz,
                tires.spin,
                tires.brake_slip,
                u8::from(tires.locked),
                flat_names(c.flat_tires),
                tires.grind,
                u8::from(tires.side_lift),
                tires.wheels_down,
                u8::from(out.in_air),
                throttle,
                brake,
                c.gear.map_or("?".into(), gear_name),
                game_gear,
                c.rpm_fraction
                    .map_or("?".into(), |r| format!("{:.0}%", r * 100.0)),
            );
            self.heave = (0.0, 0.0);
        }
        if on
            && now.duration_since(self.last_wheels) >= WHEELS_EVERY
            && let Some(ch) = chassis
        {
            self.last_wheels = now;
            for &w in ch.wheels() {
                let [along, across] = ch.ground_speed[w];
                info!(
                    env,
                    "wheel {w}: w*r {:+.1} m/s, ground {:+.1} along {:+.1} across, slip ratio {}, load {:.0} N, susp {:.1} cm, damper {:.0} N, {}, {}",
                    ch.wheel_speed[w] * ch.tire_radius[w],
                    along,
                    across,
                    ffb::slip_ratio(ch, w).map_or("-".into(), |r| format!("{r:+.2}")),
                    ch.load[w],
                    ch.spring_compression[w] * 100.0,
                    ch.damper_force[w],
                    if ch.contact[w] {
                        "on the ground"
                    } else {
                        "in the air"
                    },
                    game::wheel_phys::surface_name(w),
                );
            }
        }
    }

    /// The `car:` line, once the CET mod has named the car (or after [`NAME_WAIT`] without).
    fn car(&mut self, env: &SdkEnv, on: bool, t: &Tick, chassis: Option<&Chassis>, now: Instant) {
        if self.named {
            return;
        }
        let (name, record) = car::vehicle_info();
        let waited = now.duration_since(self.vehicle_since) >= NAME_WAIT;
        let Some(ch) = chassis.filter(|_| !name.is_empty() || waited) else {
            if waited && chassis.is_none() {
                self.named = true;
                if on {
                    info!(
                        env,
                        "car: \"{name}\" ({record}), wheel data not readable{}",
                        if t.bike { ", motorcycle" } else { "" }
                    );
                }
            }
            return;
        };
        self.named = true;
        if on {
            let (front, rear) = ch.axles.unwrap_or((f32::NAN, f32::NAN));
            info!(
                env,
                "car: \"{name}\" ({record}), mass {:.0} kg, axles {front:.2} / {rear:.2} m from the center of mass, tire radius {:.2} / {:.2} m, suspension travel {:.2} / {:.2} m{}",
                ch.mass,
                ch.tire_radius[0],
                ch.tire_radius[if ch.two_wheels { 1 } else { 2 }],
                ch.suspension_travel[0],
                ch.suspension_travel[if ch.two_wheels { 1 } else { 2 }],
                if t.bike { ", motorcycle" } else { "" }
            );
        }
    }

    /// Lines for things that just changed.
    #[allow(clippy::too_many_arguments)]
    fn events(
        &mut self,
        env: &SdkEnv,
        on: bool,
        t: &Tick,
        out: &ffb::Output,
        c: &ffb::Conditions,
        chassis: Option<&Chassis>,
        now: Instant,
    ) {
        let tires = &out.tires;
        let rpm = c.rpm_fraction.map_or(f32::NAN, |r| r * 100.0);

        // Gear changes, and what the engine and the wheels did in the half second after.
        if let Some(shift) = &mut self.shift {
            if let Some(peak) = chassis.and_then(peak_ratio)
                && peak.0.abs() > shift.peak.0.abs()
            {
                shift.peak = peak;
            }
            if now.duration_since(shift.at) >= SHIFT_WATCH {
                if on {
                    info!(
                        env,
                        "gear: {} -> {} done: rpm {:.0}% -> {:.0}%, v {:.1} -> {:.1} m/s, largest wheel slip ratio since {:+.2} (wheel {})",
                        gear_name(shift.from),
                        gear_name(shift.to),
                        shift.rpm,
                        rpm,
                        shift.speed,
                        t.speed,
                        shift.peak.0,
                        shift.peak.1
                    );
                }
                self.shift = None;
            }
        }
        if c.gear != self.gear {
            if let (Some(from), Some(to)) = (self.gear, c.gear) {
                let by = match (t.manual, t.paddle_shift) {
                    (false, _) => "the game's automatic",
                    (true, true) => "manual gearbox, paddles or shifter",
                    (true, false) => "manual gearbox, shifter",
                };
                if on {
                    info!(
                        env,
                        "gear: {} -> {} ({by}) at rpm {rpm:.0}%, v {:.1} m/s, throttle {:.2}",
                        gear_name(from),
                        gear_name(to),
                        t.speed,
                        c.throttle
                    );
                }
                self.shift = Some(Shift {
                    at: now,
                    from,
                    to,
                    rpm,
                    speed: t.speed,
                    peak: (0.0, 0),
                });
            }
            self.gear = c.gear;
        }

        if c.flat_tires != self.flat {
            if on {
                info!(
                    env,
                    "tire: flat now {} (was {})",
                    flat_names(c.flat_tires),
                    flat_names(self.flat)
                );
            }
            self.flat = c.flat_tires;
        }

        match (out.in_air, self.air_since) {
            (true, None) => {
                self.air_since = Some(now);
                if on {
                    info!(env, "air: left the ground at v {:.1} m/s", t.speed);
                }
            }
            (false, Some(since)) => {
                self.air_since = None;
                if on {
                    info!(
                        env,
                        "air: landed after {:.2} s, thump {:.2}",
                        now.duration_since(since).as_secs_f32(),
                        out.thump
                    );
                }
            }
            _ => {}
        }

        match (tires.grind > 0.0, self.grind_since) {
            (true, None) => {
                self.grind_since = Some(now);
                if on {
                    let by = match tires.grind_start {
                        GrindStart::Steering => "the steering held against it",
                        GrindStart::SideHit => "a hit from the side",
                        GrindStart::Touch => "a hit with the steering turned that way",
                        GrindStart::None => "?",
                    };
                    info!(
                        env,
                        "grind: wall or car on the {}, started by {by} (road {:+.1} deg, yaw {:+.2} rad/s, v {:.1} m/s); grip cue muted",
                        if tires.grind_side > 0 {
                            "right"
                        } else {
                            "left"
                        },
                        c.road_wheel.map_or(f32::NAN, f32::to_degrees),
                        out.yaw_rate.to_radians(),
                        t.speed
                    );
                }
            }
            (false, Some(since)) => {
                self.grind_since = None;
                if on {
                    info!(
                        env,
                        "grind: over after {:.1} s",
                        now.duration_since(since).as_secs_f32()
                    );
                }
            }
            _ => {}
        }

        if tires.locked != self.locked {
            self.locked = tires.locked;
            if on && tires.locked {
                info!(
                    env,
                    "lock: a front wheel is close to locked (brake slip {:.2}) at v {:.1} m/s, brake pedal {:.2}",
                    tires.brake_slip,
                    t.speed,
                    c.brake
                );
            }
        }
    }
}
