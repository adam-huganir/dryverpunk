//! Steering math (docs/using/settings.md): the rim position to the game's `TurnX` while
//! `general.enabled` injects the wheel, and back from the tires' angle to the rim for the autodrive follow.
//!
//! With CyberpunkVR Port's cabin lock (`vr.match_cabin_lock`, docs/using/vr-compatibility.md)
//! the car's cabin steering wheel turns `cabin_deg(n) = 112.375 n + 50.125 n^3` degrees for
//! `TurnX = n`; direct steering inverts that so the cabin wheel matches the rim 1:1.

/// Wheel jitter around center that stays exactly at zero stick, and that leaves the game's
/// own steering (keyboard) untouched.
pub const CENTER_EPSILON: f32 = 0.002;

/// Lock-to-lock cabin steering wheel rotation shipped by CyberpunkVR Port's animation archive
/// (±162.5° = 325°, `mulFactor = 2.5` over the vanilla ±65°).
pub const CABIN_LOCK_DEG: f32 = 325.0;
/// Linear and cubic coefficients of CyberpunkVR Port's car cabin wheel animation curve
/// (`cabin_deg(n) = 112.375 * n + 50.125 * n^3`, summing to `162.5°` at `n = 1`).
pub const CABIN_LINEAR_DEG: f32 = 112.375;
pub const CABIN_CUBIC_DEG: f32 = 50.125;
pub const CABIN_HALF_LOCK_DEG: f32 = CABIN_LINEAR_DEG + CABIN_CUBIC_DEG;

/// The cabin wheel's angle, degrees, for `TurnX = n`.
fn cabin_deg(n: f32) -> f32 {
    CABIN_LINEAR_DEG * n + CABIN_CUBIC_DEG * n * n * n
}

/// The normalized `TurnX` input (-1..1) that places CyberpunkVR Port's car cabin steering
/// wheel at `degrees` (clamped to ±162.5°), inverting `112.375 * n + 50.125 * n^3`.
///
/// The curve is strictly monotonic with slope ≥ 112.375° per unit everywhere, so 4 Newton
/// iterations from the linear guess converge well within 1e-5 with smooth finite slope at 0°.
pub fn cabin_input_for_angle(degrees: f32) -> f32 {
    if !degrees.is_finite() || degrees == 0.0 {
        return 0.0;
    }
    let target = degrees.abs().min(CABIN_HALF_LOCK_DEG);
    let mut n = target / CABIN_HALF_LOCK_DEG;
    for _ in 0..4 {
        let err = cabin_deg(n) - target;
        let deriv = CABIN_LINEAR_DEG + 3.0 * CABIN_CUBIC_DEG * n * n;
        n -= err / deriv;
    }
    n.clamp(0.0, 1.0).copysign(degrees)
}

/// Direct-mode steering: ±`range` of wheel (the mapping's `steer_range`) is full lock, with
/// the response curve `scaled^(1/curve)` (setting `steer.curve`; 1.0 is linear, because
/// `startup_tweaks.lua` puts every car on the game's linear turn branch). Past
/// [`CENTER_EPSILON`], the magnitude is rescaled from `0..1` so `curve > 1` never jumps
/// discontinuously off center, and the output starts at `CENTER_EPSILON`: below that the
/// plugin's input detour would leave the game's own steering in place, widening the center
/// band.
pub fn direct_steer(wheel: f32, range: f32, curve: f32) -> f32 {
    let s = (wheel / range).clamp(-1.0, 1.0);
    let mag = s.abs();
    if mag <= CENTER_EPSILON {
        0.0
    } else {
        let scaled = (mag - CENTER_EPSILON) / (1.0 - CENTER_EPSILON);
        s.signum() * (CENTER_EPSILON + (1.0 - CENTER_EPSILON) * scaled.powf(1.0 / curve))
    }
}

/// Direct-mode `TurnX` for wheel position `wheel` (±1 over the half rotation): with
/// `cabin_lock`, the input that puts the cabin wheel at the rim's angle (a smooth 1:1 match
/// with no center step); otherwise [`direct_steer`] with `curve`.
pub fn steer_command(wheel: f32, range: f32, curve: f32, cabin_lock: bool) -> f32 {
    if cabin_lock {
        cabin_input_for_angle((wheel / range).clamp(-1.0, 1.0) * CABIN_HALF_LOCK_DEG)
    } else {
        direct_steer(wheel, range, curve)
    }
}

/// The rim position (±1 over the half rotation) that matches the front tires' angle:
/// `road_wheel` rad (right positive) as a fraction `n` of the car's full lock `max_turn_deg`.
/// Normally `n` maps linearly to `steer_range` (the drive model's linear turn branch, without
/// the steering curve). With `cabin_lock` direct steering sends the inverse of the cabin
/// cubic, so the rim goes where that cubic puts `n`: `cabin_deg(n) / 162.5°` of
/// `steer_range`.
pub fn follow_position(
    road_wheel: f32,
    max_turn_deg: f32,
    steer_range: f32,
    cabin_lock: bool,
) -> f32 {
    let n = (road_wheel.to_degrees() / max_turn_deg).clamp(-1.0, 1.0);
    let rim = if cabin_lock {
        cabin_deg(n) / CABIN_HALF_LOCK_DEG
    } else {
        n
    };
    rim * steer_range
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_steer_pinned_values() {
        // Full lock at ±0.6 of the wheel (540° of 900°).
        let range = 0.6;
        // Full lock at and past the range, linear with curve 1, and the half-range point under
        // curve 1.4 (0.5^(1/1.4) = 0.6095 after the epsilon rescale).
        assert_eq!(direct_steer(-0.9, range, 1.4), -1.0);
        assert_eq!(direct_steer(0.6, range, 1.4), 1.0);
        assert!((direct_steer(0.3, range, 1.0) - 0.5).abs() < 1e-3);
        assert!((direct_steer(0.3, range, 1.4) - 0.6095).abs() < 1e-3);
        assert!((direct_steer(-0.3, range, 1.4) + 0.6095).abs() < 1e-3);
        // Just past the deadband: no step jump, but at least CENTER_EPSILON so the detour
        // writes it instead of leaving the game's own steering in place.
        let just_past = (CENTER_EPSILON + 1e-4) * range;
        let out = direct_steer(just_past, range, 1.9);
        assert!(out > CENTER_EPSILON && out < 0.01, "{out}");
        assert_eq!(direct_steer(CENTER_EPSILON * range, range, 1.9), 0.0);
    }

    #[test]
    fn cabin_input_inverts_vr_cubic_smoothly() {
        assert_eq!(cabin_input_for_angle(0.0), 0.0);
        assert_eq!(cabin_input_for_angle(f32::NAN), 0.0);
        for deg in [
            -162.5_f32, -90.0, -45.0, -15.0, -5.0, -1.0, -0.5, 0.5, 1.0, 5.0, 15.0, 45.0, 90.0,
            162.5,
        ] {
            let n = cabin_input_for_angle(deg);
            let cabin = cabin_deg(n.abs()).copysign(n);
            assert!(
                (cabin - deg).abs() < 1e-3,
                "deg={deg} -> n={n} -> cabin={cabin}"
            );
        }
        // Beyond full lock clamps cleanly to ±1.
        assert_eq!(cabin_input_for_angle(220.0), 1.0);
        assert_eq!(cabin_input_for_angle(-220.0), -1.0);
    }

    #[test]
    fn cabin_lock_matches_the_rim_one_to_one() {
        // The cabin cubic, not the steering curve (even with steer.curve > 1 saved).
        let range = CABIN_LOCK_DEG / 900.0;
        let one_deg_wheel = 1.0 / 450.0;
        let cmd = steer_command(one_deg_wheel, range, 1.9, true);
        assert!(
            (cabin_deg(cmd) - 1.0).abs() < 1e-3,
            "1° -> {}°",
            cabin_deg(cmd)
        );
    }

    #[test]
    fn follow_position_maps_road_wheel_linearly() {
        let (range, max) = (0.6, 35.0_f32);
        for fraction in [-1.0_f32, -0.5, -0.25, 0.0, 0.25, 0.5, 1.0] {
            let back = follow_position((fraction * max).to_radians(), max, range, false);
            assert!(
                (back - fraction * range).abs() < 1e-4,
                "{fraction} -> {back}"
            );
        }
        assert!(
            (follow_position((2.0 * max).to_radians(), max, range, false) - range).abs() < 1e-4
        );
    }

    #[test]
    fn follow_position_inverts_direct_steer_with_cabin_lock() {
        // The rim follow puts the wheel where cabin-lock direct steering sends the same TurnX.
        let (range, max) = (325.0 / 900.0, 35.0_f32);
        for n in [-1.0_f32, -0.6, -0.2, 0.0, 0.3, 0.5, 0.9] {
            let rim = follow_position((n * max).to_radians(), max, range, true);
            let back = steer_command(rim, range, 1.0, true);
            assert!((back - n).abs() < 1e-3, "{n} -> rim {rim} -> {back}");
        }
    }
}
