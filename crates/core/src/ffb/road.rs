//! Road texture: a buzz by the surface material (`surfaces::SURFACES`) under the front wheels,
//! its pitch rising with speed.

use super::by_speed;
use super::surfaces::{SURFACE_UNKNOWN, texture as surface_texture};
use dryverpunk_logic::car::Chassis;

/// The buzz on a surface of roughness 1. Asphalt's stays under the engine buzz, and loose
/// ground's under a clear bump, so neither is covered up.
pub(super) const ROAD_VIB: f32 = 0.25;
/// Speed range (m/s) over which the texture fades in.
const SURFACE_SPEEDS: (f32, f32) = (2.0, 12.0);
/// The road has one ripple in this distance (m).
const RIPPLE_M: f32 = 0.5;
/// The periods (ms) the buzz can have, so its pitch changes in steps instead of all the time.
const RIPPLE_PERIODS_MS: [f32; 8] = [70.0, 56.0, 45.0, 35.0, 28.0, 22.0, 18.0, 14.0];
/// The texture eases to a new surface over this time (s).
const SURFACE_EASE_S: f32 = 0.1;

/// Roughness level (`0..1`) for a `physMaterial` name (`SURFACES`, falling back to
/// [`SURFACE_UNKNOWN`] for non-empty unknown names and `0.0` when empty).
pub fn surface_level(name: &str) -> f32 {
    if name.is_empty() {
        0.0
    } else {
        surface_texture(name).unwrap_or(SURFACE_UNKNOWN)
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

/// The texture under the front wheels on the ground (the rougher one), 0..1, from
/// `SURFACES`; an unlisted material gets `SURFACE_UNKNOWN`.
fn front_surface(surfaces: &[String; 2], chassis: Option<Chassis>) -> f32 {
    let Some(ch) = chassis else {
        return 0.0;
    };
    front_surfaces(surfaces, &ch)
        .map(|name| surface_texture(name).unwrap_or(SURFACE_UNKNOWN))
        .fold(0.0, f32::max)
}

/// The buzz's frequency (Hz) at `speed`: the longest period that keeps up with the ripples.
pub(super) fn ripple_hz(speed: f32) -> f32 {
    let [.., shortest_ms] = RIPPLE_PERIODS_MS;
    let ripple_ms = 1000.0 * RIPPLE_M / speed.abs();
    let period_ms = RIPPLE_PERIODS_MS
        .into_iter()
        .find(|&period_ms| period_ms <= ripple_ms)
        .unwrap_or(shortest_ms);
    1000.0 / period_ms
}

#[derive(Default)]
pub(super) struct Road {
    pub(super) surface_level: f32,
}

impl Road {
    /// This frame's road texture, 0..1. Tracked whether or not the gate is open.
    pub(super) fn update(
        &mut self,
        surfaces: &[String; 2],
        chassis: Option<Chassis>,
        speed: f32,
        dt: f32,
    ) -> f32 {
        let target = front_surface(surfaces, chassis) * by_speed(speed, (0.0, 1.0), SURFACE_SPEEDS);
        self.surface_level += (target - self.surface_level) * (dt / (SURFACE_EASE_S + dt));
        self.surface_level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffb::test_chassis as chassis;
    use dryverpunk_logic::car::Layout;

    #[test]
    fn motorcycle_surface_ignores_rear_wheel() {
        let bike = |damper: [f32; 2]| Chassis {
            layout: Layout::Motorcycle,
            ..chassis(damper, true)
        };
        let surfaces = ["asphalt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(front_surface(&surfaces, Some(bike([0.0; 2]))), 0.08);
    }

    #[test]
    fn the_pitch_rises_with_speed_in_steps() {
        let slowest = 1000.0 / RIPPLE_PERIODS_MS[0];
        assert_eq!(ripple_hz(0.0), slowest);
        // 10 m/s passes 20 ripples a second: the next step up, 45 ms.
        assert!((ripple_hz(10.0) - 22.2).abs() < 0.1);
        assert_eq!(ripple_hz(10.0), ripple_hz(10.5));
        assert_eq!(ripple_hz(-10.0), ripple_hz(10.0));
        let mut last = 0.0;
        for speed in 0..80 {
            let hz = ripple_hz(speed as f32);
            assert!(hz >= last, "{speed} m/s: {hz} after {last}");
            last = hz;
        }
        assert!((last - 71.4).abs() < 0.1, "{last}");
    }

    #[test]
    fn fades_in_with_speed_and_eases_to_a_new_surface() {
        let on = |surface: &str| [format!("{surface}.physmat"), format!("{surface}.physmat")];
        let car = Some(chassis([0.0; 2], true));
        let settled = |speed| {
            let mut road = Road::default();
            for _ in 0..200 {
                road.update(&on("dirt"), car, speed, 0.016);
            }
            road
        };
        assert_eq!(settled(1.0).surface_level, 0.0);
        let half = settled(7.0).surface_level;
        let mut full = settled(12.0);
        assert!(half > 0.0 && half < full.surface_level, "{half}");
        assert!((full.surface_level - 0.45).abs() < 1e-3);

        let onto_asphalt = full.update(&on("asphalt"), car, 12.0, 0.016);
        assert!(onto_asphalt < 0.45 && onto_asphalt > 0.3, "{onto_asphalt}");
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
}
