//! Driving into water (setting `ffb.water_feel`; the game's `IsInWater` from CET): a dull thump
//! on entry by the speed and the fall, then a light rim with some drag while the car still
//! moves, and one short shudder as the engine dies. Our own effect, not from the game's
//! physics: in water the tires have nothing to push against.

use super::vibration::CUE_FLOOR;

/// The entry thump: its floor, the share from the speed (full at `SPLASH_SPEED` m/s) and from
/// the fall (full at `SPLASH_FALL` m/s down), its cap, and how long it lasts (s; longer than
/// a collision's, water gives way).
const SPLASH_MIN: f32 = 0.25;
const SPLASH_BY_SPEED: f32 = 0.45;
const SPLASH_SPEED: f32 = 30.0;
const SPLASH_BY_FALL: f32 = 0.3;
const SPLASH_FALL: f32 = 10.0;
const SPLASH_MAX: f32 = 0.9;
const SPLASH_TAU: f32 = 0.35;
/// The steering forces' share left once in the water, and how fast it gets there (s).
const LIGHT: f32 = 0.2;
const SINK_TAU: f32 = 0.3;
/// Extra damping while the car still moves through the water, full at `DRAG_SPEED` m/s.
const DRAG: f32 = 0.3;
const DRAG_SPEED: f32 = 10.0;
/// The engine's last shudder, s.
const SHUDDER: f32 = 0.5;

#[derive(Default)]
pub(super) struct Water {
    was_in: bool,
    was_dead: bool,
    splash: f32,
    depth: f32,
    shudder: f32,
}

/// The water's part this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WaterFeel {
    /// In the water with the effect on: the tire and road cues are silent.
    pub active: bool,
    /// The entry thump, 0..`SPLASH_MAX`.
    pub splash: f32,
    /// Factor on the steering forces, 1 on land.
    pub light: f32,
    /// Extra damping.
    pub drag: f32,
    /// The dying engine's shudder plays.
    pub shudder: bool,
}

impl Water {
    /// `active`: in the water with the effect on; `fall`: the fastest downward speed of the
    /// fall that ended in it (m/s); `stalled`: the engine has died (manual gearbox).
    pub(super) fn update(
        &mut self,
        active: bool,
        speed: f32,
        fall: f32,
        stalled: bool,
        dt: f32,
    ) -> WaterFeel {
        let finite = |x: f32| if x.is_finite() { x.abs() } else { 0.0 };
        if active && !self.was_in {
            self.splash = (SPLASH_MIN
                + SPLASH_BY_SPEED * (finite(speed) / SPLASH_SPEED).min(1.0)
                + SPLASH_BY_FALL * (finite(fall) / SPLASH_FALL).min(1.0))
            .min(SPLASH_MAX);
        }
        self.was_in = active;
        self.splash *= (-dt / SPLASH_TAU).exp();
        if self.splash < CUE_FLOOR {
            self.splash = 0.0;
        }
        let goal = if active { 1.0 } else { 0.0 };
        self.depth += (goal - self.depth) * (dt / (SINK_TAU + dt));
        let dead = active && stalled;
        if dead && !self.was_dead {
            self.shudder = SHUDDER;
        }
        self.was_dead = dead;
        self.shudder = (self.shudder - dt).max(0.0);
        WaterFeel {
            active,
            splash: self.splash,
            light: 1.0 - self.depth * (1.0 - LIGHT),
            drag: self.depth * DRAG * (finite(speed) / DRAG_SPEED).min(1.0),
            shudder: active && self.shudder > 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_thumps_by_speed_and_fall_then_the_rim_goes_light() {
        let mut w = Water::default();
        let dry = w.update(false, 30.0, 0.0, false, 0.01);
        assert_eq!(
            (dry.splash, dry.light, dry.drag, dry.active),
            (0.0, 1.0, 0.0, false)
        );
        // Fast and off a drop: the cap. Slow and level: near the floor.
        let hit = w.update(true, 36.0, 12.0, false, 0.01);
        assert!(hit.splash > 0.85 && hit.splash <= SPLASH_MAX, "{hit:?}");
        let mut slow = Water::default();
        let soft = slow.update(true, 3.0, 0.0, false, 0.01);
        assert!(soft.splash > 0.25 && soft.splash < 0.35, "{soft:?}");
        // One thump, fading; the rim settles light, with drag only while moving.
        let mut last = hit;
        for _ in 0..300 {
            last = w.update(true, 5.0, 0.0, false, 0.01);
        }
        assert_eq!(last.splash, 0.0);
        assert!((last.light - LIGHT).abs() < 0.01 && last.drag > 0.1);
        assert!(w.update(true, 0.0, 0.0, false, 0.01).drag < 1e-6);
        // Out again: back to normal.
        for _ in 0..300 {
            last = w.update(false, 5.0, 0.0, false, 0.01);
        }
        assert!(last.light > 0.99 && last.drag < 0.01);
    }

    #[test]
    fn the_engine_shudders_once_as_it_dies() {
        let mut w = Water::default();
        w.update(true, 10.0, 0.0, false, 0.01);
        assert!(!w.update(true, 5.0, 0.0, false, 0.01).shudder);
        assert!(w.update(true, 2.0, 0.0, true, 0.01).shudder);
        let mut on = 0;
        for _ in 0..300 {
            on += usize::from(w.update(true, 0.0, 0.0, true, 0.01).shudder);
        }
        assert!((40..=55).contains(&on), "{on}");
        // Stalled on land: not the water's.
        let mut land = Water::default();
        assert!(!land.update(false, 0.0, 0.0, true, 0.01).shudder);
    }
}
