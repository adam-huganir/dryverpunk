//! Air drag from the car's own size, for setting `physics.air_drag`.
//!
//! The game's air drag is `airResistanceFactor` from the car's TweakDB drive model: a force of
//! about 1.05 × factor × v² N against the velocity ([`GAME_FORCE`]). The factor is a balance
//! value, not the car's shape: a van has 2.0 and the Caliburn 2.4, and as a drag area (Cd × A)
//! the Avenger's 2.4 is 4.2 m² where a car of its size has about 0.7. Coasting, the Avenger lost
//! 0.00138 v² m/s² (2.52 v² N on 1,830 kg; G29, both ways on one road, 2026-12-18).
//!
//! Here the drag area comes from the body's bounding box, which the game keeps for every car:
//! the frontal area is most of width × height, and the drag coefficient goes by the height, low
//! and sleek to tall and boxy. No value is per car.

/// Air density, kg/m³.
const AIR_DENSITY: f32 = 1.2;
/// The game's drag force per unit of its factor and (m/s)², N: measured on the Avenger (factor
/// 2.4, 2.52 v² N). Its code has 1.2 × factor × v² × a multiplier it is called with.
const GAME_FORCE: f32 = 1.05;
/// The share of width × height a car's front fills.
const FRONT_FILL: f32 = 0.85;
/// Drag coefficient by body height (m): a sports car, a saloon, an SUV or van, a truck. The
/// approach is Let There Be Flight's `DragAreaOf` (Jack Humbert, MIT).
const HEIGHTS: [f32; 4] = [1.25, 1.35, 1.8, 2.35];
const COEFFICIENTS: [f32; 4] = [0.30, 0.33, 0.42, 0.70];
/// A motorcycle: its own front counts less than a car's, and the rider is added (m²).
const BIKE_SHARE: f32 = 0.6;
const BIKE_RIDER: f32 = 0.35;

/// The drag coefficient of a car body `height` m tall.
fn coefficient(height: f32) -> f32 {
    let last = HEIGHTS.len() - 1;
    if height <= HEIGHTS[0] {
        return COEFFICIENTS[0];
    }
    for i in 1..=last {
        if height <= HEIGHTS[i] {
            let t = (height - HEIGHTS[i - 1]) / (HEIGHTS[i] - HEIGHTS[i - 1]);
            return COEFFICIENTS[i - 1] + t * (COEFFICIENTS[i] - COEFFICIENTS[i - 1]);
        }
    }
    COEFFICIENTS[last]
}

/// The drag area, Cd × A in m², of a body `width` by `height` m (its bounding box). `None` for a
/// box that isn't a vehicle's.
pub fn drag_area(width: f32, height: f32, bike: bool) -> Option<f32> {
    let sane = (0.2..=5.0).contains(&width) && (0.4..=5.0).contains(&height);
    let front = width * height * FRONT_FILL;
    sane.then(|| {
        if bike {
            BIKE_SHARE * front + BIKE_RIDER
        } else {
            coefficient(height) * front
        }
    })
}

/// The game's air resistance factor that gives a body of this size its real drag,
/// ½ ρ Cd A v².
pub fn factor(width: f32, height: f32, bike: bool) -> Option<f32> {
    drag_area(width, height, bike).map(|area| 0.5 * AIR_DENSITY * area / GAME_FORCE)
}

#[cfg(test)]
mod tests {
    use super::{drag_area, factor};

    /// The boxes the game has for these cars (G29 drive, game 2.5, 2026-12-18).
    #[test]
    fn drag_areas_are_those_of_real_vehicles_and_taller_means_more() {
        let avenger = drag_area(2.33, 1.21, false).unwrap();
        let caliburn = drag_area(2.32, 1.12, false).unwrap();
        let mackinaw = drag_area(2.64, 1.83, false).unwrap();
        let emperor = drag_area(2.34, 1.81, false).unwrap();
        let truck = drag_area(3.32, 2.59, false).unwrap();
        let bike = drag_area(0.44, 0.95, true).unwrap();
        assert!((0.6..0.9).contains(&avenger), "{avenger}");
        assert!((0.5..0.8).contains(&caliburn), "{caliburn}");
        assert!((1.3..2.0).contains(&mackinaw), "{mackinaw}");
        assert!((4.5..7.0).contains(&truck), "{truck}");
        assert!((0.5..0.7).contains(&bike), "{bike}");
        // A van has more than a sports car, which the game's factors (2.0 and 2.4) had backward.
        assert!(caliburn < avenger && avenger < emperor && emperor < mackinaw && mackinaw < truck);
    }

    #[test]
    fn the_factor_gives_the_real_force_and_a_bad_box_gives_none() {
        // The Avenger: about a sixth of the game's 2.4.
        let f = factor(2.33, 1.21, false).unwrap();
        assert!((0.35..0.5).contains(&f), "{f}");
        assert_eq!(factor(0.0, 1.2, false), None);
        assert_eq!(factor(2.0, f32::NAN, false), None);
        assert_eq!(factor(2.0, 40.0, false), None);
    }
}
