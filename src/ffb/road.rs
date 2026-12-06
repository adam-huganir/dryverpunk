//! Road texture (`docs/tasks/08-ffb/08.5-road-suspension.md`): the dampers' force minus its
//! short average, with a floor per surface material ([`SURFACES`]) under the front wheels.

use super::by_speed;
use crate::car::Chassis;

/// Each wheel's damper force minus its short average (time constant `ROAD_TAU`, s;
/// short enough to keep weight transfer under braking out) is the bumps. Its size (N) where
/// the buzz starts and is full (asphalt stays below the start), and the speed (m/s) over
/// which it fades in. The fade is low so a curb taken at walking pace is felt; a parked car's
/// damper force is steady, so the fade only stops stray readings at a standstill.
const ROAD_TAU: f32 = 0.05;
const ROAD_MIN: f32 = 2000.0;
const ROAD_FULL: f32 = 8000.0;
/// The strength holds its peaks and decays with this time constant (s), so the 30 Hz tone's
/// amplitude doesn't change faster than its period.
const ROAD_HOLD: f32 = 0.1;
const ROAD_SPEEDS: (f32, f32) = (0.3, 1.5);
/// Weight of a rear wheel's bumps against a front wheel's: the wheel is the only channel, so a
/// rear wheel going over a curb is felt there too.
const ROAD_REAR: f32 = 1.0;
/// Per-surface texture floor: the damper force follows the ground's shape more than its
/// material, so each material also gets a steady texture, 0..1 of the road cue's full scale,
/// fading in over `SURFACE_SPEEDS` (m/s). Names without `.physmat`. A material not listed
/// gets `SURFACE_UNKNOWN`; the plugin writes it to its triage file
/// ([`unknown_surfaces`]) to be given a value here.
const SURFACES: [(&str, f32); 29] = [
    // A light floor so smooth roads aren't dead.
    ("asphalt", 0.08),
    // Running people over: the impact cues cover it.
    ("character_flesh", 0.0),
    // Most of a drive, including roads at speed.
    ("default_material", 0.08),
    ("concrete", 0.1),
    ("fabrics", 0.1),
    ("linoleum", 0.1),
    ("paper", 0.15),
    ("tiles", 0.15),
    ("cardboard", 0.2),
    ("plastic", 0.2),
    ("plastic_electronics", 0.2),
    // Scraping along a wall.
    ("plaster", 0.2),
    ("trash", 0.2),
    ("trash_bag", 0.2),
    ("cyberware_metal", 0.25),
    ("metal", 0.25),
    ("metal_heavypiercable", 0.25),
    ("metal_hollow", 0.25),
    ("metal_painted", 0.25),
    ("metal_techpiercable", 0.25),
    ("metal_transparent", 0.25),
    // Driving over other cars.
    ("metal_car", 0.3),
    ("vehicle_chassis", 0.3),
    ("grass", 0.35),
    ("stone", 0.4),
    ("dirt", 0.45),
    ("metal_catwalk", 0.5),
    ("mud", 0.5),
    ("sand", 0.55),
];
pub const SURFACE_UNKNOWN: f32 = 0.2;
const SURFACE_SPEEDS: (f32, f32) = (2.0, 15.0);

/// A surface material's texture floor (`SURFACES`), by name with or without `.physmat`.
fn surface_texture(name: &str) -> Option<f32> {
    let name = name.strip_suffix(".physmat").unwrap_or(name);
    SURFACES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

/// Roughness level (`0..1`) for a `physMaterial` name (`SURFACES`, falling back to
/// [`SURFACE_UNKNOWN`] for non-empty unknown names and `0.0` when empty).
pub fn surface_level(name: &str) -> f32 {
    if name.is_empty() {
        0.0
    } else {
        surface_texture(name).unwrap_or(SURFACE_UNKNOWN)
    }
}

/// Road texture by surface (ported from Hardwired): a buzz while rolling, `TEXTURE_VIB` times
/// the surface's roughness ([`roughness`]: 0.4 on asphalt, 2.0 unpaved), fading in over
/// `TEXTURE_SPEEDS` (m/s), at most `TEXTURE_MAX`. One ripple per `TEXTURE_RIPPLE` (m) of road,
/// in steps of period (ms) so the tone doesn't slide all the time.
const TEXTURE_VIB: f32 = 0.125;
const TEXTURE_MAX: f32 = 0.3;
const TEXTURE_SPEEDS: (f32, f32) = (2.0, 12.0);
const TEXTURE_RIPPLE: f32 = 0.5;
const TEXTURE_PERIODS: [f32; 8] = [70.0, 56.0, 45.0, 35.0, 28.0, 22.0, 18.0, 14.0];

/// How rough a surface material is for the texture buzz, by the words in its name: 2.0
/// unpaved, 1.3 loose stone, 1.0 gratings, 0.8 wood and tiles, 0.7 metal, 0.6 concrete, 0.4
/// asphalt and the game's default material, 0.5 anything else; 0 without a name.
pub fn roughness(name: &str) -> f32 {
    let name = name.strip_suffix(".physmat").unwrap_or(name);
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if name.is_empty() {
        0.0
    } else if has(&["dirt", "sand", "mud", "grass", "soil", "ground", "snow"]) {
        2.0
    } else if has(&["gravel", "rock", "stone", "brick", "cobble", "rubble"]) {
        1.3
    } else if has(&["hollow", "grat", "grid", "catwalk"]) {
        1.0
    } else if has(&["wood", "tile", "trash"]) {
        0.8
    } else if has(&["metal"]) {
        0.7
    } else if has(&["concrete"]) {
        0.6
    } else if has(&["asphalt", "default"]) {
        0.4
    } else {
        0.5
    }
}

/// The texture buzz under the front wheels on the ground (the rougher one) at `speed`: its
/// strength (before the setting) and frequency, Hz.
pub(super) fn texture(surfaces: &[String; 2], chassis: Option<Chassis>, speed: f32) -> (f32, f32) {
    let v = speed.abs();
    let rough = chassis.map_or(0.0, |ch| {
        front_surfaces(surfaces, &ch)
            .map(roughness)
            .fold(0.0, f32::max)
    });
    let strength = (TEXTURE_VIB * rough * by_speed(v, (0.0, 1.0), TEXTURE_SPEEDS)).min(TEXTURE_MAX);
    // The longest step not over the ripple's period, the shortest when faster than that.
    let want = 1000.0 * TEXTURE_RIPPLE / v.max(0.1);
    let period = TEXTURE_PERIODS
        .iter()
        .copied()
        .find(|p| *p <= want)
        .unwrap_or(TEXTURE_PERIODS[TEXTURE_PERIODS.len() - 1]);
    (strength, 1000.0 / period)
}

/// The front wheels on the ground (a motorcycle's one front wheel) with a surface name.
fn front_surfaces<'a>(
    surfaces: &'a [String; 2],
    ch: &'a Chassis,
) -> impl Iterator<Item = &'a str> + 'a {
    ch.front_wheels()
        .iter()
        .copied()
        .filter(|&w| ch.contact[w] && !surfaces[w].is_empty())
        .map(|w| surfaces[w].as_str())
}

/// The surfaces under the front wheels on the ground that `SURFACES` doesn't list (they get
/// [`SURFACE_UNKNOWN`]).
pub fn unknown_surfaces<'a>(
    surfaces: &'a [String; 2],
    chassis: Option<&'a Chassis>,
) -> impl Iterator<Item = &'a str> + 'a {
    chassis
        .into_iter()
        .flat_map(|ch| front_surfaces(surfaces, ch))
        .filter(|name| surface_texture(name).is_none())
}

/// The texture floor under the front wheels on the ground (the rougher one), 0..1, from
/// `SURFACES`; an unlisted material gets `SURFACE_UNKNOWN`.
fn front_surface(surfaces: &[String; 2], chassis: Option<Chassis>) -> f32 {
    let Some(ch) = chassis else {
        return 0.0;
    };
    front_surfaces(surfaces, &ch)
        .map(|name| surface_texture(name).unwrap_or(SURFACE_UNKNOWN))
        .fold(0.0, f32::max)
}

/// The road texture's state: each front wheel's short average of its damper force (None
/// until it is on the ground with a finite reading), the held bump strength, and the smoothed
/// surface floor.
#[derive(Default)]
pub(super) struct Road {
    average: [Option<f32>; 4],
    level: f32,
    pub(super) surface_level: f32,
}

impl Road {
    /// This frame's road texture: the bumps faded in with speed, and the surface floor, both
    /// 0..1. Tracked whether or not the gate is open.
    pub(super) fn update(
        &mut self,
        surfaces: &[String; 2],
        chassis: Option<Chassis>,
        speed: f32,
        dt: f32,
    ) -> (f32, f32) {
        // The floor eases toward its target (time constant `ROAD_HOLD`), so a change of
        // material or a front wheel lifting doesn't step the 30 Hz tone in one tick.
        let target = front_surface(surfaces, chassis) * by_speed(speed, (0.0, 1.0), SURFACE_SPEEDS);
        self.surface_level += (target - self.surface_level) * (dt / (ROAD_HOLD + dt));
        let bumps = self.bumps(chassis, dt) * by_speed(speed, (0.0, 1.0), ROAD_SPEEDS);
        (bumps, self.surface_level)
    }

    /// The bumps, 0..1: how far a wheel's damper force is from its short average (rear wheels
    /// weighted by `ROAD_REAR`), the largest over the wheels on the ground, with peaks held for `ROAD_HOLD`. A wheel's average is
    /// reseeded on touchdown, so landing or a wheel dropping off a curb isn't read as a bump
    /// (the force jumps from about 0 to the static load; the landing thump covers that).
    fn bumps(&mut self, chassis: Option<Chassis>, dt: f32) -> f32 {
        let Some(ch) = chassis else {
            self.average = [None; 4];
            self.level = 0.0;
            return 0.0;
        };
        let alpha = dt / (ROAD_TAU + dt);
        let mut bump = 0.0_f32;
        for w in 0..4 {
            // A motorcycle has wheels 0 (front) and 1 (rear) only.
            if !ch.wheels().contains(&w) {
                self.average[w] = None;
                continue;
            }
            // Per wheel, so one wheel's bad reading or lift doesn't clear the others.
            let force = ch.damper_force[w];
            if !ch.contact[w] || !force.is_finite() {
                self.average[w] = None;
                continue;
            }
            let average = self.average[w].get_or_insert(force);
            let fast = force - *average;
            *average += fast * alpha;
            let weight = if ch.front_wheels().contains(&w) {
                1.0
            } else {
                ROAD_REAR
            };
            bump = bump.max(fast.abs() * weight);
        }
        let raw = ((bump - ROAD_MIN) / (ROAD_FULL - ROAD_MIN)).clamp(0.0, 1.0);
        self.level = raw.max(self.level * (-dt / ROAD_HOLD).exp());
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::test_chassis as chassis;

    #[test]
    fn motorcycle_surface_ignores_rear_wheel_but_bumps_count_it() {
        let bike = |damper: [f32; 2]| Chassis {
            two_wheels: true,
            ..chassis(damper, true)
        };
        let surfaces = ["asphalt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(front_surface(&surfaces, Some(bike([0.0; 2]))), 0.08);

        let mut road = Road::default();
        road.bumps(Some(bike([10_000.0, 10_000.0])), 0.016);
        // A big jump on wheel 1 (the rear on a bike) is a bump.
        assert!(road.bumps(Some(bike([10_000.0, 30_000.0])), 0.016) > 0.0);
    }

    #[test]
    fn texture_follows_the_surface_and_the_speed() {
        let on = |name: &str| [format!("{name}.physmat"), String::new()];
        let ch = Some(chassis([0.0; 2], true));
        // Asphalt at speed: 5%; sand: 18.75%; the game's default material like asphalt.
        let (asphalt, hz) = texture(&on("asphalt"), ch, 20.0);
        assert!((asphalt - 0.05).abs() < 1e-6, "{asphalt}");
        // 20 m/s: a ripple every 25 ms, the 22 ms step.
        assert!((hz - 1000.0 / 22.0).abs() < 1e-3, "{hz}");
        assert!((texture(&on("sand"), ch, 20.0).0 - 0.25).abs() < 1e-6);
        assert_eq!(texture(&on("default_material"), ch, 20.0).0, asphalt);
        // Fades in from 2 m/s; slow is the longest step; very fast the shortest.
        assert_eq!(texture(&on("sand"), ch, 2.0).0, 0.0);
        assert!((texture(&on("sand"), ch, 3.0).1 - 1000.0 / 70.0).abs() < 1e-3);
        assert!((texture(&on("sand"), ch, 80.0).1 - 1000.0 / 14.0).abs() < 1e-3);
        // No chassis, or no front wheel on the ground: none.
        assert_eq!(texture(&on("sand"), None, 20.0).0, 0.0);
        assert_eq!(
            texture(&on("sand"), Some(chassis([0.0; 2], false)), 20.0).0,
            0.0
        );
        assert_eq!(roughness("metal_catwalk.physmat"), 1.0);
        assert_eq!(roughness("glass"), 0.5);
    }

    #[test]
    fn rear_wheel_over_a_curb_is_a_bump() {
        let car = |rear: f32| Chassis {
            damper_force: [5_000.0, 5_000.0, rear, 5_000.0],
            ..chassis([5_000.0; 2], true)
        };
        let mut road = Road::default();
        for _ in 0..50 {
            assert_eq!(road.bumps(Some(car(5_000.0)), 0.016), 0.0);
        }
        let bump = road.bumps(Some(car(15_000.0)), 0.016);
        assert!(bump > 0.9 * ROAD_REAR, "{bump}");
    }

    #[test]
    fn surface_texture_by_name() {
        assert_eq!(surface_texture("asphalt.physmat"), Some(0.08));
        assert_eq!(surface_texture("dirt"), Some(0.45));
        assert_eq!(surface_texture("gravel.physmat"), None);
        let surfaces = ["dirt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(
            front_surface(&surfaces, Some(chassis([0.0; 2], true))),
            0.55
        );
        assert_eq!(
            front_surface(&surfaces, Some(chassis([0.0; 2], false))),
            0.0
        );
        let unknown = ["gravel.physmat".to_string(), String::new()];
        let on_ground = chassis([0.0; 2], true);
        assert_eq!(front_surface(&unknown, Some(on_ground)), SURFACE_UNKNOWN);
        assert_eq!(
            unknown_surfaces(&unknown, Some(&on_ground)).collect::<Vec<_>>(),
            ["gravel.physmat"]
        );
        assert_eq!(unknown_surfaces(&surfaces, Some(&on_ground)).count(), 0);
    }

    #[test]
    fn road_texture_follows_bumps_not_load() {
        let mut road = Road::default();
        // A steady (even large) damper force is load, not texture.
        for _ in 0..200 {
            assert_eq!(road.bumps(Some(chassis([20_000.0; 2], true)), 0.016), 0.0);
        }
        // A sudden jump is a bump; the cue is full for a big one.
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
        let (bumps, _) = road.update(
            &surfaces,
            Some(chassis([15_000.0, 5_000.0], true)),
            1.5,
            0.016,
        );
        assert!(bumps > 0.9, "{bumps}");
        // The same jump parked gives nothing.
        let mut parked = Road::default();
        parked.update(&surfaces, Some(chassis([5_000.0; 2], true)), 0.0, 0.016);
        let (bumps, _) = parked.update(
            &surfaces,
            Some(chassis([15_000.0, 5_000.0], true)),
            0.0,
            0.016,
        );
        assert_eq!(bumps, 0.0);
    }

    #[test]
    fn road_texture_ignores_touchdown() {
        let mut road = Road::default();
        for _ in 0..50 {
            road.bumps(Some(chassis([0.0; 2], false)), 0.016);
        }
        // Back on the ground at the static load: no bump.
        assert_eq!(road.bumps(Some(chassis([15_000.0; 2], true)), 0.016), 0.0);
        assert_eq!(road.bumps(Some(chassis([15_000.0; 2], true)), 0.016), 0.0);
    }

    #[test]
    fn road_texture_holds_its_peak_briefly() {
        let mut road = Road::default();
        road.bumps(Some(chassis([10_000.0; 2], true)), 0.016);
        let peak = road.bumps(Some(chassis([20_000.0; 2], true)), 0.016);
        let next = road.bumps(Some(chassis([20_000.0; 2], true)), 0.016);
        assert!(peak > 0.9 && next > 0.5 && next < peak, "{peak} {next}");
    }

    #[test]
    fn road_texture_ignores_wheels_in_the_air_and_missing_data() {
        let mut road = Road::default();
        road.bumps(Some(chassis([0.0; 2], false)), 0.016);
        assert_eq!(road.bumps(Some(chassis([30_000.0; 2], false)), 0.016), 0.0);
        assert_eq!(road.bumps(Some(chassis([f32::NAN; 2], true)), 0.016), 0.0);
        assert_eq!(road.bumps(None, 0.016), 0.0);
    }
}
