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
//! - The manual gearbox's `rev match:` (each throttle cut), `free rev:` (each spell with the
//!   clutch in or in neutral), `high gears:` (each 7th-and-up decision) and `gearbox:` (a
//!   refused gear).
//! - Events as they happen: `gear:` (with the RPM every 50 ms and the driven wheels' slip over
//!   the next half second), `gate:`, `air:`, `tire:`, `grind:`, `lock:`, `impact:`, `bump:`,
//!   and `dpad:` (the D-pad as the game's pad sees it, with how long the last state was held).

use std::time::{Duration, Instant};

use dryverpunk_core::car::Chassis;
use dryverpunk_core::ffb::{self, Cue, Gate, GrindStart};
use dryverpunk_core::pad;
use red4ext_rs::SdkEnv;
use red4ext_rs::log::info;

use super::Tick;
use crate::game;
use crate::natives::car;

const DRIVE_EVERY: Duration = Duration::from_millis(500);
const WHEELS_EVERY: Duration = Duration::from_secs(2);
/// How long after a gear change the RPM and the wheels' slip are watched.
const SHIFT_WATCH: Duration = Duration::from_millis(500);
/// The RPM is noted this often after a gear change, for the `gear: ... done` line's trace.
const SHIFT_SAMPLE: Duration = Duration::from_millis(50);
/// How long to wait for the CET mod to name a new car before logging it unnamed, and for
/// its wheel data before logging it as not readable (it isn't there on the first frames).
const NAME_WAIT: Duration = Duration::from_secs(3);
const CHASSIS_WAIT: Duration = Duration::from_secs(15);
/// A road thump is logged from this strength, at most once per `BUMP_GAP`.
const BUMP_LOG: f32 = 0.1;
const BUMP_GAP: Duration = Duration::from_millis(300);

/// A gear change being watched.
struct Shift {
    at: Instant,
    from: i32,
    to: i32,
    rpm: f32,
    speed: f32,
    /// The largest slip ratio seen since, and its wheel.
    peak: (f32, usize),
    /// The RPM (percent) every [`SHIFT_SAMPLE`] since.
    trace: Vec<f32>,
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
    /// The strongest road thump since the last `drive:` line, and when one was last logged.
    bump_peak: f32,
    last_bump: Instant,
    /// The D-pad's bits as last published, and since when.
    dpad: u16,
    dpad_since: Instant,
    /// Rev matching's throttle cut: since when, the RPM (%) it started at, and when the gear
    /// engaged during it.
    cut: Option<(Instant, f32, Option<Instant>)>,
    /// The manual gearbox refused the selected gear last tick.
    over_rev: bool,
    /// A free rev under way: its start, the game's RPM % then and at its peak, the highest
    /// RPM written and the highest throttle.
    free: Option<(Instant, f32, f32, f32, f32)>,
    no_clutch: bool,
    high_choice: Option<dryverpunk_core::gearbox::HighChoice>,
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
            bump_peak: 0.0,
            last_bump: now,
            dpad: 0,
            dpad_since: now,
            cut: None,
            over_rev: false,
            free: None,
            no_clutch: false,
            high_choice: None,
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
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        env: &SdkEnv,
        on: bool,
        t: &Tick,
        out: &ffb::Output,
        c: &ffb::Conditions,
        pad_buttons: u16,
        gearbox: &game::transmission::Gearbox,
    ) {
        let now = Instant::now();
        let chassis = c.chassis.as_ref();
        if t.vehicle != self.vehicle {
            *self = DriveLog {
                vehicle: t.vehicle,
                gate: self.gate,
                dpad: self.dpad,
                dpad_since: self.dpad_since,
                ..DriveLog::default()
            };
        }
        // The D-pad as published to the game's pad, on foot and in menus too: a held
        // direction that drops out for a frame shows as its own lines.
        let dpad = pad_buttons & (pad::DPAD_UP | pad::DPAD_DOWN | pad::DPAD_LEFT | pad::DPAD_RIGHT);
        if dpad != self.dpad {
            if on {
                info!(
                    env,
                    "dpad: {} -> {} (after {} ms)",
                    pad::text(self.dpad),
                    pad::text(dpad),
                    now.duration_since(self.dpad_since).as_millis()
                );
            }
            self.dpad = dpad;
            self.dpad_since = now;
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
        self.gearbox(env, on, t, c, gearbox, now);
        if !c.driving {
            return;
        }
        let tires = &out.tires;
        self.heave = (self.heave.0.min(tires.heave), self.heave.1.max(tires.heave));
        self.bump_peak = self.bump_peak.max(tires.bump_thump());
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
                "drive: v {:.1} m/s yaw {:+.2} rad/s road {:+.1} deg | front slip {:.1} deg (motion {:+.1}, rear {:+.1}) grip use {:.2} weight {:.2} load {:.2} (body {:.2} g, front {:.0} of {:.0} N, downforce x{:.2} {}) | aligning {:+.2} pull {:+.2} heave {:+.2} (front susp {:+.1} cm, {:+.1} / {:+.1} since) wobble {:+.2} counter {:+.2} torque steer {:+.2} | texture {:.2} bump {:.2} | force {:+.2} cue {} {:.2} at {:.0} Hz | spin {:.2} brake slip {:.2} lock={} flat={} grind={:.1} lift={} down={} air={} water={} abs={} | pedals T {:.2} B {:.2} | engaged {} (game {}) rpm {}",
                t.speed,
                out.yaw_rate.to_radians(),
                c.road_wheel.map_or(f32::NAN, f32::to_degrees),
                chassis
                    .and_then(ffb::front_tire_slip)
                    .map_or(f32::NAN, f32::to_degrees),
                out.slip_angle,
                out.rear_slip,
                out.grip_use,
                out.tire_weight,
                tires.load_factor,
                tires.vert_g,
                tires.front_load,
                tires.rest_load,
                tires.aero_load,
                if tires.aero_learning {
                    "learning"
                } else {
                    "held"
                },
                out.aligning,
                tires.pull,
                tires.heave_force,
                tires.heave * 100.0,
                self.heave.0 * 100.0,
                self.heave.1 * 100.0,
                tires.wobble,
                out.counter,
                tires.torque_steer,
                out.texture,
                self.bump_peak,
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
                u8::from(c.in_water),
                u8::from(c.abs_pulse > 0.0),
                throttle,
                brake,
                c.gear.map_or("?".into(), gear_name),
                game_gear,
                c.rpm_fraction
                    .map_or("?".into(), |r| format!("{:.0}%", r * 100.0)),
            );
            self.heave = (0.0, 0.0);
            self.bump_peak = 0.0;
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
        let age = now.duration_since(self.vehicle_since);
        let waited = age >= NAME_WAIT;
        let Some(ch) = chassis.filter(|_| !name.is_empty() || waited) else {
            if age >= CHASSIS_WAIT && chassis.is_none() {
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
            let (angle, ratio) = car::tire_scales();
            let scale = |s: Option<f32>| s.map_or("?".into(), |s| format!("{s:.2}"));
            let s = &t.settings;
            let set = (s.ffb_tire_peak_deg, s.ffb_tire_fade_deg);
            let (peak, fade) = ffb::car_window(set, angle.filter(|_| s.ffb_tire_per_car));
            let [f, r] = car::tire_friction();
            info!(
                env,
                "car: \"{name}\" ({record}), mass {:.0} kg, axles {front:.2} / {rear:.2} m from the center of mass, tire radius {:.2} / {:.2} m, suspension travel {:.2} / {:.2} m, tire curve scales: slip angle {} slip ratio {}, tire friction front {:.2} (lateral x{:.2}, longitudinal x{:.2}) rear {:.2} (x{:.2}, x{:.2}), grip window {peak:.1} to {fade:.1} deg ({}){}",
                ch.mass,
                ch.tire_radius[0],
                ch.tire_radius[if ch.two_wheels { 1 } else { 2 }],
                ch.suspension_travel[0],
                ch.suspension_travel[if ch.two_wheels { 1 } else { 2 }],
                scale(angle),
                scale(ratio),
                f[0],
                f[1],
                f[2],
                r[0],
                r[1],
                r[2],
                if s.ffb_tire_per_car {
                    "per car"
                } else {
                    "as set; ffb.tire_per_car is off"
                },
                if t.bike { ", motorcycle" } else { "" }
            );
        }
    }

    /// The manual gearbox's own events: rev matching's throttle cut and a refused gear.
    fn gearbox(
        &mut self,
        env: &SdkEnv,
        on: bool,
        t: &Tick,
        c: &ffb::Conditions,
        gearbox: &game::transmission::Gearbox,
        now: Instant,
    ) {
        let rpm = c.rpm_fraction.map_or(f32::NAN, |r| r * 100.0);
        match (&mut self.cut, gearbox.cut_throttle) {
            (None, true) => self.cut = Some((now, rpm, gearbox.cut_settling.then_some(now))),
            (Some((_, _, engaged @ None)), true) if gearbox.cut_settling => {
                *engaged = Some(now);
            }
            (Some((since, from, engaged)), false) => {
                let (since, from, engaged) = (*since, *from, *engaged);
                if on {
                    // Waiting: the clutch in with a gear selected. After: the part
                    // `gearbox.rev_match_ms` limits.
                    let total = now.duration_since(since).as_millis();
                    let after = engaged.map_or(0, |at| now.duration_since(at).as_millis());
                    info!(
                        env,
                        "rev match: throttle cut for {total} ms ({} ms with the gear out, {after} ms after the gear engaged), rpm {from:.0}% -> {rpm:.0}%, v {:.1} m/s, throttle pedal {:.2}",
                        total - after,
                        t.speed,
                        c.throttle
                    );
                }
                self.cut = None;
            }
            _ => {}
        }
        if gearbox.high_choice != self.high_choice {
            self.high_choice = gearbox.high_choice;
            if on && let Some(h) = gearbox.high_choice {
                info!(
                    env,
                    "high gears: lever {}, last gear {}, v {:.1} m/s: gear {} {} (last gear next to it: {}, it fits the speed: {}, gear {} fits the speed: {})",
                    h.pos,
                    h.last,
                    h.speed,
                    h.pos + 6,
                    if h.high { "chosen" } else { "not chosen" },
                    h.adjacent,
                    h.fits_high,
                    h.pos,
                    h.fits_low
                );
            }
        }
        match (&mut self.free, gearbox.free_rpm) {
            (None, Some(w)) => self.free = Some((now, rpm, rpm, w, c.throttle)),
            (Some((_, _, peak, wrote, throttle)), Some(w)) => {
                *peak = peak.max(rpm);
                *wrote = wrote.max(w);
                *throttle = throttle.max(c.throttle);
            }
            (Some((since, from, peak, wrote, throttle)), None) => {
                if on {
                    info!(
                        env,
                        "free rev: {} ms, wrote up to {wrote:.0} rpm, the game's rpm {from:.0}% -> peak {peak:.0}% -> {rpm:.0}%, throttle pedal up to {throttle:.2}, v {:.1} m/s",
                        now.duration_since(*since).as_millis(),
                        t.speed
                    );
                }
                self.free = None;
            }
            (None, None) => {}
        }
        if gearbox.no_clutch != self.no_clutch {
            self.no_clutch = gearbox.no_clutch;
            if on {
                let gear = gearbox.selected_gear.map_or("?".into(), gear_name);
                if gearbox.no_clutch {
                    let (clutch, ago) = gearbox.clutch_seen;
                    info!(
                        env,
                        "gearbox: {gear} not engaged at {:.1} m/s, the lever moved without the clutch (clutch pedal {clutch:.2}, last past the bite point {})",
                        t.speed,
                        ago.map_or("never".into(), |a| format!("{} ms ago", a.as_millis()))
                    );
                } else {
                    info!(
                        env,
                        "gearbox: clutch-to-shift released by {} at {:.1} m/s",
                        gearbox.block_cleared,
                        t.speed
                    );
                }
            }
        }
        if gearbox.over_rev != self.over_rev {
            self.over_rev = gearbox.over_rev;
            if on {
                let gear = gearbox.selected_gear.map_or("?".into(), gear_name);
                if gearbox.over_rev {
                    info!(
                        env,
                        "gearbox: {gear} not engaged at {:.1} m/s, the engine would over-rev",
                        t.speed
                    );
                } else {
                    info!(
                        env,
                        "gearbox: over-rev guard released at {:.1} m/s", t.speed
                    );
                }
            }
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
            let due = SHIFT_SAMPLE * (shift.trace.len() as u32 + 1);
            if now.duration_since(shift.at) >= due {
                shift.trace.push(rpm);
            }
            if let Some(peak) = chassis.and_then(peak_ratio)
                && peak.0.abs() > shift.peak.0.abs()
            {
                shift.peak = peak;
            }
            if now.duration_since(shift.at) >= SHIFT_WATCH {
                if on {
                    info!(
                        env,
                        "gear: {} -> {} done: rpm {:.0}% -> {:.0}%, v {:.1} -> {:.1} m/s, largest wheel slip ratio since {:+.2} (wheel {}), rpm every 50 ms: {}",
                        gear_name(shift.from),
                        gear_name(shift.to),
                        shift.rpm,
                        rpm,
                        shift.speed,
                        t.speed,
                        shift.peak.0,
                        shift.peak.1,
                        shift
                            .trace
                            .iter()
                            .map(|r| format!("{r:.0}"))
                            .collect::<Vec<_>>()
                            .join(" ")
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
                    trace: Vec::new(),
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
                        "grind: wall or car on the {}, started by {by} (road {:+.1} deg, yaw {:+.2} rad/s, v {:.1} m/s); {}",
                        if tires.grind_side > 0 {
                            "right"
                        } else {
                            "left"
                        },
                        c.road_wheel.map_or(f32::NAN, f32::to_degrees),
                        out.yaw_rate.to_radians(),
                        t.speed,
                        if tires.grind_holds {
                            "running along it, the steering keeps its weight"
                        } else {
                            "spinning or sliding into it, the grip is left to go light"
                        }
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

        if on && let Some(hit) = out.hit {
            info!(
                env,
                "impact: speed change {:.1} m/s ({:.0} km/h), sideways part {:+.1} m/s (+ = pushed right), thump {:.2}, v now {:.1} m/s",
                hit.dv,
                hit.dv * 3.6,
                hit.side,
                hit.thump,
                t.speed
            );
        }

        let thump = tires.bump_thump();
        if on && thump >= BUMP_LOG && now.duration_since(self.last_bump) >= BUMP_GAP {
            self.last_bump = now;
            info!(
                env,
                "bump: front {} suspension at {:.0} cm/s, level {:.2}, thump {:.2}, v {:.1} m/s",
                if tires.bump_side > 0 { "right" } else { "left" },
                tires.bump_rate * 100.0,
                tires.bump,
                thump,
                t.speed
            );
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
