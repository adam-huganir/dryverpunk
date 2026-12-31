//! Road texture, by the surface material (`surfaces::SURFACES`) under the front wheels.

use super::by_speed;
use super::surfaces::{SURFACE_UNKNOWN, texture as surface_texture};
use dryverpunk_logic::car::Chassis;

/// Speed range (m/s) over which the texture fades in.
const SURFACE_SPEEDS: (f32, f32) = (2.0, 15.0);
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
