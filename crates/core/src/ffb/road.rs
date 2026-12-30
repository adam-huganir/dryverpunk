//! The road (`docs/tasks/08-ffb/08.5-road-suspension.md`): a thump for each bump, from the
//! dampers' force and the front suspension's speed, and a texture by the surface material
//! ([`super::surfaces`]) under the front wheels.

use super::by_speed;
use super::surfaces::{SURFACE_UNKNOWN, TEXTURE_UNKNOWN, surface};
use dryverpunk_logic::car::{Chassis, Wheel};

/// A bump (a curb, a pothole, a joint) is read two ways and the larger counts. The first is how
/// far a wheel's damper force is from its short average (time constant `ROAD_TAU`, s; short
/// enough to keep weight transfer under braking out): the size (N) where it starts and where
/// the bump's level is 1 (asphalt stays below the start).
const ROAD_TAU: f32 = 0.05;
const ROAD_FORCE: (f32, f32) = (2000.0, 8000.0);
/// Weight of a rear wheel's force against a front wheel's: the wheel is the only channel, so a
/// rear wheel going over a curb is felt there too.
const ROAD_REAR: f32 = 1.0;
/// The second is the front suspension's speed (m/s), for what the force misses, from the start
/// to level 1; moving out counts `ROAD_REBOUND` of moving in.
const ROAD_RATE: (f32, f32) = (0.15, 1.5);
const ROAD_REBOUND: f32 = 0.5;
/// A compression (m) over this is a bad reading.
const COMPRESSION_MAX: f32 = 2.0;
/// Harder bumps keep rising, to this level; a bump dies away with `BUMP_DECAY` (s).
const BUMP_LEVEL_MAX: f32 = 6.0;
const BUMP_DECAY: f32 = 0.15;
/// Bumps fade in over these speeds (m/s): low, so a curb taken at walking pace is felt. A
/// parked car's damper force is steady, so this only stops stray readings at a standstill.
const ROAD_SPEEDS: (f32, f32) = (0.3, 1.5);
/// The thump's strength at level 1, and its ceiling (approached gradually, [`soft`]). It is
/// `BUMP_FAST` stronger at the second of `BUMP_FAST_SPEEDS` (m/s) and above, rising from the
/// first: at speed a curb is over sooner and reads smaller.
const BUMP_VIB: f32 = 0.5;
const BUMP_VIB_MAX: f32 = 1.0;
const BUMP_FAST: f32 = 0.15;
const BUMP_FAST_SPEEDS: (f32, f32) = (14.0, 33.0);

/// Road texture: a buzz while rolling, `TEXTURE_VIB` times the surface's own strength, fading
/// in over `TEXTURE_SPEEDS` (m/s), at most `TEXTURE_MAX`. One ripple per `TEXTURE_RIPPLE` (m)
/// of road, in steps of period (ms) so the tone doesn't slide all the time. It eases over
/// `TEXTURE_TAU` (s), so a change of material or a front wheel lifting isn't a step.
const TEXTURE_VIB: f32 = 0.125;
pub(super) const TEXTURE_MAX: f32 = 0.3;
const TEXTURE_SPEEDS: (f32, f32) = (2.0, 12.0);
const TEXTURE_RIPPLE: f32 = 0.5;
const TEXTURE_PERIODS: [f32; 8] = [70.0, 56.0, 45.0, 35.0, 28.0, 22.0, 18.0, 14.0];
const TEXTURE_TAU: f32 = 0.1;

/// Roughness level (`0..1`) for a `physMaterial` name (`SURFACES`, falling back to
/// `SURFACE_UNKNOWN` for non-empty unknown names and `0.0` when empty).
pub fn surface_level(name: &str) -> f32 {
    if name.is_empty() {
        0.0
    } else {
        surface(name).map_or(SURFACE_UNKNOWN, |(level, _)| level)
    }
}

/// The texture's strength under the front wheels on the ground (the rougher one) at `speed`.
fn texture(surfaces: &[String; 2], chassis: Option<Chassis>, speed: f32) -> f32 {
    let rough = chassis.map_or(0.0, |ch| {
        front_surfaces(surfaces, &ch)
            .map(|name| surface(name).map_or(TEXTURE_UNKNOWN, |(_, texture)| texture))
            .fold(0.0, f32::max)
    });
    (TEXTURE_VIB * rough * by_speed(speed, (0.0, 1.0), TEXTURE_SPEEDS)).min(TEXTURE_MAX)
}

/// The texture's frequency at `speed`, Hz: the longest step not over the ripple's period, the
/// shortest when faster than that.
fn texture_hz(speed: f32) -> f32 {
    let want = 1000.0 * TEXTURE_RIPPLE / speed.abs().max(0.1);
    let period = TEXTURE_PERIODS
        .iter()
        .copied()
        .find(|p| *p <= want)
        .unwrap_or(TEXTURE_PERIODS[TEXTURE_PERIODS.len() - 1]);
    1000.0 / period
}

/// `x` up to a knee (0.35, or 0.6 of `max` if lower), then approaching `max` gradually: a
/// harder hit is always a bit stronger, never over `max`.
fn soft(x: f32, max: f32) -> f32 {
    let knee = (0.6 * max).min(0.35);
    if x <= knee {
        x
    } else {
        knee + (max - knee) * (1.0 - (-(x - knee) / (max - knee)).exp())
    }
}

/// The front wheels on the ground (a motorcycle's one front wheel) with a surface name.
fn front_surfaces<'a>(
    surfaces: &'a [String; 2],
    ch: &'a Chassis,
) -> impl Iterator<Item = &'a str> + 'a {
    ch.layout
        .front()
        .iter()
        .filter(|&&w| ch.wheels[w].contact && !surfaces[w.index()].is_empty())
        .map(|&w| surfaces[w.index()].as_str())
}

/// The surfaces under the front wheels on the ground that `SURFACES` doesn't list (their
/// texture is [`TEXTURE_UNKNOWN`]).
pub fn unknown_surfaces<'a>(
    surfaces: &'a [String; 2],
    chassis: Option<&'a Chassis>,
) -> impl Iterator<Item = &'a str> + 'a {
    chassis
        .into_iter()
        .flat_map(|ch| front_surfaces(surfaces, ch))
        .filter(|name| surface(name).is_none())
}

/// What the road gives this frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct RoadFeel {
    /// The bump level: 0 on a smooth road, 1 a clear bump, up to `BUMP_LEVEL_MAX`.
    pub bump: f32,
    /// The bump's thump, 0..`BUMP_VIB_MAX`.
    pub thump: f32,
    /// The surface's texture, 0..`TEXTURE_MAX`, and its frequency, Hz.
    pub texture: f32,
    pub texture_hz: f32,
}

/// The road's state: each wheel's short average of its damper force and its last spring
/// compression (None until it is on the ground with a finite reading), the held bump level,
/// and the eased texture.
#[derive(Default)]
pub(super) struct Road {
    average: [Option<f32>; 4],
    compression: [Option<f32>; 4],
    level: f32,
    pub(super) texture: f32,
}

impl Road {
    /// This frame's bump and texture. Tracked whether or not the gate is open.
    pub(super) fn update(
        &mut self,
        surfaces: &[String; 2],
        chassis: Option<Chassis>,
        speed: f32,
        dt: f32,
    ) -> RoadFeel {
        let target = texture(surfaces, chassis, speed);
        self.texture += (target - self.texture) * (dt / (TEXTURE_TAU + dt));
        let bump = self.bumps(chassis, dt) * by_speed(speed, (0.0, 1.0), ROAD_SPEEDS);
        let fast = by_speed(speed, (1.0, 1.0 + BUMP_FAST), BUMP_FAST_SPEEDS);
        RoadFeel {
            bump,
            thump: soft(BUMP_VIB * bump * fast, BUMP_VIB_MAX),
            texture: self.texture,
            texture_hz: texture_hz(speed),
        }
    }

    /// The bump level, before the speed fade: the larger of the two readings over the wheels,
    /// held and dying away. A wheel that lifts off a curb keeps its average, so it coming down
    /// harder than it stood before is a bump, and only getting its load back isn't. With every
    /// wheel off the ground the readings start again.
    fn bumps(&mut self, chassis: Option<Chassis>, dt: f32) -> f32 {
        let Some(ch) = chassis else {
            *self = Road {
                texture: self.texture,
                ..Road::default()
            };
            return 0.0;
        };
        let alpha = dt / (ROAD_TAU + dt);
        // A frame hitch gives no speed, and the force averages start again after one: braking
        // begun during it isn't a bump.
        let hitch = dt >= 0.1;
        let timed = dt > 0.001 && !hitch;
        let airborne = ch.airborne();
        let (mut force, mut rate) = (0.0_f32, 0.0_f32);
        for wheel in Wheel::ALL {
            let w = wheel.index();
            // A motorcycle has two wheels only.
            if airborne || !ch.layout.wheels().contains(&wheel) {
                self.average[w] = None;
                self.compression[w] = None;
                continue;
            }
            let front = ch.layout.front().contains(&wheel);
            // Per wheel, so one wheel's bad reading or lift doesn't clear the others.
            let state = ch.wheels[wheel];
            let pressed = state.spring_compression_m;
            let last = self.compression[w].take();
            if front && pressed.abs() < COMPRESSION_MAX {
                if let Some(last) = last.filter(|_| timed) {
                    let moved = (pressed - last) / dt;
                    rate = rate.max(if moved < 0.0 {
                        -moved * ROAD_REBOUND
                    } else {
                        moved
                    });
                }
                self.compression[w] = Some(pressed);
            }
            let now = state.damper_force_n;
            if !now.is_finite() {
                self.average[w] = None;
            } else if state.contact {
                if hitch {
                    self.average[w] = None;
                }
                let average = self.average[w].get_or_insert(now);
                let off = now - *average;
                *average += off * alpha;
                force = force.max(off.abs() * if front { 1.0 } else { ROAD_REAR });
            }
        }
        let level = |x: f32, (from, full): (f32, f32)| {
            ((x - from) / (full - from)).clamp(0.0, BUMP_LEVEL_MAX)
        };
        let bump = level(force, ROAD_FORCE).max(level(rate, ROAD_RATE));
        self.level = bump.max(self.level * (-dt / BUMP_DECAY).exp());
        if self.level < 0.01 {
            self.level = 0.0;
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffb::test_chassis as chassis;
    use dryverpunk_logic::car::Layout;

    #[test]
    fn motorcycle_surface_ignores_rear_wheel_but_bumps_count_it() {
        let bike = |damper: [f32; 2]| Chassis {
            layout: Layout::Motorcycle,
            ..chassis(damper, true)
        };
        let surfaces = ["asphalt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(
            texture(&surfaces, Some(bike([0.0; 2])), 20.0),
            TEXTURE_VIB * 0.4
        );

        let mut road = Road::default();
        road.bumps(Some(bike([10_000.0, 10_000.0])), 0.016);
        // A big jump on wheel 1 (the rear on a bike) is a bump.
        assert!(road.bumps(Some(bike([10_000.0, 30_000.0])), 0.016) > 0.0);
    }

    #[test]
    fn braking_begun_in_a_frame_hitch_is_no_bump() {
        let mut road = Road::default();
        road.bumps(Some(chassis([3000.0; 2], true)), 0.016);
        assert_eq!(road.bumps(Some(chassis([11_000.0; 2], true)), 0.35), 0.0);
        assert_eq!(road.bumps(Some(chassis([11_000.0; 2], true)), 0.016), 0.0);
        // The next real bump still counts.
        assert!(road.bumps(Some(chassis([19_000.0; 2], true)), 0.016) > 0.0);
    }

    #[test]
    fn texture_follows_the_surface_and_the_speed() {
        let on = |name: &str| [format!("{name}.physmat"), String::new()];
        let ch = Some(chassis([0.0; 2], true));
        // Asphalt at speed: 5%; sand: 25%; the game's default material like asphalt.
        let asphalt = texture(&on("asphalt"), ch, 20.0);
        assert!((asphalt - 0.05).abs() < 1e-6, "{asphalt}");
        assert!((texture(&on("sand"), ch, 20.0) - 0.25).abs() < 1e-6);
        assert_eq!(texture(&on("default_material"), ch, 20.0), asphalt);
        // Fades in from 2 m/s; none without a chassis or a front wheel on the ground.
        assert_eq!(texture(&on("sand"), ch, 2.0), 0.0);
        assert_eq!(texture(&on("sand"), None, 20.0), 0.0);
        let up = Some(chassis([0.0; 2], false));
        assert_eq!(texture(&on("sand"), up, 20.0), 0.0);
        // 20 m/s: a ripple every 25 ms, the 22 ms step; slow is the longest step, very fast
        // the shortest.
        for (speed, period) in [(20.0, 22.0), (3.0, 70.0), (80.0, 14.0)] {
            assert!((texture_hz(speed) - 1000.0 / period).abs() < 1e-3);
        }
    }

    #[test]
    fn texture_eases_onto_a_new_surface() {
        let sand = ["sand.physmat".to_string(), String::new()];
        let ch = Some(chassis([0.0; 2], true));
        let mut road = Road::default();
        let first = road.update(&sand, ch, 20.0, 0.016).texture;
        assert!(first > 0.0 && first < 0.1, "{first}");
        for _ in 0..100 {
            road.update(&sand, ch, 20.0, 0.016);
        }
        assert!((road.texture - 0.25).abs() < 1e-3, "{}", road.texture);
    }

    #[test]
    fn rear_wheel_over_a_curb_is_a_bump() {
        let car = |rear: f32| {
            let mut ch = chassis([5_000.0; 2], true);
            ch.wheels[Wheel::RearRight].damper_force_n = rear;
            ch
        };
        let mut road = Road::default();
        for _ in 0..50 {
            assert_eq!(road.bumps(Some(car(5_000.0)), 0.016), 0.0);
        }
        let bump = road.bumps(Some(car(15_000.0)), 0.016);
        assert!(bump > 0.9 * ROAD_REAR, "{bump}");
    }

    #[test]
    fn surfaces_by_name() {
        assert_eq!(surface("asphalt.physmat"), Some((0.08, 0.4)));
        assert_eq!(surface("dirt"), Some((0.45, 2.0)));
        assert_eq!(surface("gravel.physmat"), None);
        assert_eq!(surface_level("dirt.physmat"), 0.45);
        assert_eq!(surface_level("gravel.physmat"), SURFACE_UNKNOWN);
        assert_eq!(surface_level(""), 0.0);
        let on_ground = chassis([0.0; 2], true);
        let unknown = ["gravel.physmat".to_string(), String::new()];
        assert_eq!(
            texture(&unknown, Some(on_ground), 20.0),
            TEXTURE_VIB * TEXTURE_UNKNOWN
        );
        assert_eq!(
            unknown_surfaces(&unknown, Some(&on_ground)).collect::<Vec<_>>(),
            ["gravel.physmat"]
        );
        let known = ["dirt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(unknown_surfaces(&known, Some(&on_ground)).count(), 0);
    }

    #[test]
    fn bumps_are_not_load() {
        let mut road = Road::default();
        // A steady (even large) damper force is load, not a bump.
        for _ in 0..200 {
            assert_eq!(road.bumps(Some(chassis([20_000.0; 2], true)), 0.016), 0.0);
        }
        // A sudden jump is a bump.
        let bump = road.bumps(Some(chassis([30_000.0, 20_000.0], true)), 0.016);
        assert!(bump > 0.9, "{bump}");
        // Then it decays back as the average follows.
        let mut last = bump;
        for _ in 0..200 {
            last = road.bumps(Some(chassis([30_000.0, 20_000.0], true)), 0.016);
        }
        assert!(last < 0.01, "{last}");
    }

    #[test]
    fn walking_pace_curb_is_felt_but_parked_is_not() {
        let mut road = Road::default();
        let surfaces = [String::new(), String::new()];
        for _ in 0..50 {
            road.update(&surfaces, Some(chassis([5_000.0; 2], true)), 1.5, 0.016);
        }
        // A curb at 1.5 m/s (about 5 km/h): the front left damper jumps.
        let curb = road.update(
            &surfaces,
            Some(chassis([15_000.0, 5_000.0], true)),
            1.5,
            0.016,
        );
        assert!(curb.bump > 0.9 && curb.thump > 0.4, "{curb:?}");
        // The same jump parked gives nothing.
        let mut parked = Road::default();
        parked.update(&surfaces, Some(chassis([5_000.0; 2], true)), 0.0, 0.016);
        let curb = parked.update(
            &surfaces,
            Some(chassis([15_000.0, 5_000.0], true)),
            0.0,
            0.016,
        );
        assert_eq!((curb.bump, curb.thump), (0.0, 0.0));
    }

    #[test]
    fn bumps_ignore_touchdown() {
        let mut road = Road::default();
        for _ in 0..50 {
            road.bumps(Some(chassis([0.0; 2], false)), 0.016);
        }
        // Back on the ground at the static load: no bump.
        assert_eq!(road.bumps(Some(chassis([15_000.0; 2], true)), 0.016), 0.0);
        assert_eq!(road.bumps(Some(chassis([15_000.0; 2], true)), 0.016), 0.0);
    }

    #[test]
    fn a_bump_holds_its_peak_briefly() {
        let mut road = Road::default();
        road.bumps(Some(chassis([10_000.0; 2], true)), 0.016);
        let peak = road.bumps(Some(chassis([20_000.0; 2], true)), 0.016);
        let next = road.bumps(Some(chassis([20_000.0; 2], true)), 0.016);
        assert!(peak > 0.9 && next > 0.5 && next < peak, "{peak} {next}");
    }

    #[test]
    fn bumps_ignore_wheels_in_the_air_and_missing_data() {
        let mut road = Road::default();
        road.bumps(Some(chassis([0.0; 2], false)), 0.016);
        assert_eq!(road.bumps(Some(chassis([30_000.0; 2], false)), 0.016), 0.0);
        assert_eq!(road.bumps(Some(chassis([f32::NAN; 2], true)), 0.016), 0.0);
        assert_eq!(road.bumps(None, 0.016), 0.0);
    }

    #[test]
    fn a_wheel_coming_down_hard_off_a_curb_is_a_bump() {
        let wheels = |fl: f32, contact: bool| {
            let mut ch = chassis([fl, 5_000.0], true);
            ch.wheels.0[0].contact = contact;
            Some(ch)
        };
        let mut road = Road::default();
        for _ in 0..20 {
            road.bumps(wheels(5_000.0, true), 0.016);
        }
        for _ in 0..10 {
            road.bumps(wheels(0.0, false), 0.016);
        }
        // Back to its load: nothing. Down hard: a bump.
        assert_eq!(road.bumps(wheels(5_000.0, true), 0.016), 0.0);
        road.bumps(wheels(0.0, false), 0.016);
        assert!(road.bumps(wheels(16_000.0, true), 0.016) > 0.9);
    }

    #[test]
    fn the_front_suspension_moving_fast_is_a_bump_and_slowly_is_not() {
        let none = [String::new(), String::new()];
        let mut road = Road::default();
        let mut ch = chassis([5_000.0; 2], true);
        for wheel in ch.wheels.0.iter_mut() {
            wheel.spring_compression_m = 0.10;
        }
        for _ in 0..20 {
            assert_eq!(road.update(&none, Some(ch), 10.0, 0.016).thump, 0.0);
        }
        // The body settling 1 mm per frame (6 cm/s): nothing.
        ch.wheels.0[0].spring_compression_m += 0.001;
        assert_eq!(road.update(&none, Some(ch), 10.0, 0.016).thump, 0.0);
        // The right front pushed in 3 cm in one frame (1.9 m/s): over level 1.
        ch.wheels.0[1].spring_compression_m += 0.03;
        let hit = road.update(&none, Some(ch), 10.0, 0.016);
        assert!(hit.bump > 1.0, "{hit:?}");
        assert!(hit.thump > 0.4 && hit.thump < BUMP_VIB_MAX, "{hit:?}");
        // It fades within a second.
        let mut last = hit;
        for _ in 0..60 {
            last = road.update(&none, Some(ch), 10.0, 0.016);
        }
        assert_eq!(last.thump, 0.0);
        // Coming back out counts half.
        ch.wheels.0[1].spring_compression_m -= 0.03;
        let out = road.update(&none, Some(ch), 10.0, 0.016);
        assert!(out.bump > 0.0 && out.bump < hit.bump, "{out:?}");
        // Through a frame hitch the speed means nothing.
        let mut road = Road::default();
        road.update(&none, Some(ch), 10.0, 0.016);
        ch.wheels.0[1].spring_compression_m += 0.3;
        assert_eq!(road.update(&none, Some(ch), 10.0, 0.35).thump, 0.0);
    }

    #[test]
    fn the_soft_ceiling_keeps_rising_but_never_passes_it() {
        assert_eq!(soft(0.2, 0.8), 0.2);
        assert!(soft(0.6, 0.8) < 0.6 && soft(0.6, 0.8) > 0.35);
        assert!(soft(3.0, 0.8) > soft(1.0, 0.8) && soft(30.0, 0.8) <= 0.8);
    }
}
