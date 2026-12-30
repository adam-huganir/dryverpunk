use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

use super::REV_MATCH_MIN_SPEED_M_S;
use crate::gearbox::car::Car;
use crate::gearbox::input::Controls;

/// After this long the driver is sitting in neutral, not shifting.
const MAX_SHIFT_THROTTLE_CUT_TIME: Duration = Duration::from_millis(500);
/// Pressing the throttle this much further than when the gear was left is revving up for the next one.
const REV_UP_MIN_THROTTLE_RISE: f32 = 0.15;

/// Cuts the throttle while the shifter moves between gears without the clutch, so the engine
/// doesn't rev up in neutral.
#[derive(Default)]
pub struct ShiftThrottleCut {
    last_gear: Gear,
    /// And the throttle then. `None` once the cut has ended early.
    gear_left_at: Option<(Instant, f32)>,
}

impl ShiftThrottleCut {
    /// Whether the throttle is cut. `selected_gear`: the shifter's, also when it is refused.
    pub fn update(
        &mut self,
        selected_gear: Gear,
        controls: &Controls,
        car: &Car,
        now: Instant,
    ) -> bool {
        let in_neutral = selected_gear == Gear::Neutral;
        let just_left_gear = in_neutral && self.last_gear.forward().is_some();
        self.last_gear = selected_gear;

        let throttle = controls.throttle.position();
        let driver_revving_up = self
            .gear_left_at
            .is_some_and(|(_, throttle_then)| throttle > throttle_then + REV_UP_MIN_THROTTLE_RISE);
        let can_cut = in_neutral
            && controls.throttle.pressed()
            && !controls.clutch.pressed()
            && !driver_revving_up
            && car.motion.speed_m_s.abs() >= REV_MATCH_MIN_SPEED_M_S;

        if !can_cut {
            self.gear_left_at = None;
        } else if just_left_gear {
            self.gear_left_at = Some((now, throttle));
        }
        self.gear_left_at
            .is_some_and(|(left_at, _)| now - left_at < MAX_SHIFT_THROTTLE_CUT_TIME)
    }
}
