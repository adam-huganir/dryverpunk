//! Vibrations as force: the device stage works out each vibration's wave and adds it to the
//! force it sends. The wheel's own periodic effects can't do this: on the G923, changing one's
//! strength or frequency starts its wave over, so one that changes every frame only ever plays
//! the start of its first swing (it barely shakes, and pushes the rim to one side).

use std::f32::consts::TAU;

use super::types::{Cue, Side, Waveform};

/// One vibration's place in its wave. It starts at zero force on its cue's side, and the
/// strength, the frequency and the cue can change while it plays without starting it over.
#[derive(Default)]
pub(super) struct Wave {
    /// How far through the wave it is, 0..1; `None` while silent.
    turn: Option<f32>,
}

impl Wave {
    /// The force this device tick, `dt` seconds after the last one.
    pub(super) fn update(&mut self, strength: f32, hz: f32, cue: Cue, dt: f32) -> f32 {
        if strength <= 0.0 {
            self.turn = None;
            return 0.0;
        }
        let turn = self.turn.map_or(0.0, |turn| (turn + hz * dt).fract());
        self.turn = Some(turn);
        let side = match cue.first_pull() {
            Side::Left => -1.0,
            Side::Right => 1.0,
        };
        side * strength * cue.waveform().at(turn)
    }
}

impl Waveform {
    /// The wave's height, -1..1, `turn` (0..1) of the way through. Every wave starts at 0 and
    /// rises.
    fn at(self, turn: f32) -> f32 {
        match self {
            Waveform::Sine => (TAU * turn).sin(),
            Waveform::SawUp => 2.0 * (turn + 0.5).fract() - 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.002;

    /// The forces over `seconds` of a wave whose strength follows `strength` of the time.
    fn play(cue: Cue, hz: f32, seconds: f32, strength: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut wave = Wave::default();
        (0..(seconds / DT).round() as u32)
            .map(|tick| wave.update(strength(tick as f32 * DT), hz, cue, DT))
            .collect()
    }

    fn highest(forces: &[f32]) -> f32 {
        forces.iter().copied().fold(f32::MIN, f32::max)
    }

    fn lowest(forces: &[f32]) -> f32 {
        forces.iter().copied().fold(f32::MAX, f32::min)
    }

    #[test]
    fn a_wave_starts_at_zero_and_first_pulls_right() {
        for cue in [Cue::Thump, Cue::Limiter] {
            let forces = play(cue, 10.0, 0.02, |_| 0.2);
            assert_eq!(forces[0], 0.0);
            assert!(forces[1..].iter().all(|&force| force > 0.0), "{forces:?}");
        }
    }

    #[test]
    fn a_changing_strength_still_swings_both_ways() {
        // A new strength every game frame, like a cue that follows the car.
        let forces = play(Cue::Wheelspin, 10.0, 0.5, |t| {
            if ((t / 0.016) as u32).is_multiple_of(2) {
                0.2
            } else {
                0.19
            }
        });
        assert!(highest(&forces) > 0.18 && lowest(&forces) < -0.18);
        let mean = forces.iter().sum::<f32>() / forces.len() as f32;
        assert!(mean.abs() < 0.01, "{mean}");
    }

    #[test]
    fn every_wave_uses_its_full_strength() {
        for cue in [Cue::Road, Cue::Limiter] {
            let forces = play(cue, 18.0, 0.5, |_| 0.2);
            assert!(highest(&forces) > 0.18 && highest(&forces) <= 0.2);
            assert!(lowest(&forces) < -0.18 && lowest(&forces) >= -0.2);
        }
    }

    #[test]
    fn another_cue_takes_over_without_starting_over() {
        let mut wave = Wave::default();
        for _ in 0..10 {
            wave.update(0.2, 10.0, Cue::Wheelspin, DT);
        }
        assert!(wave.update(0.2, 10.0, Cue::RearRumble, DT) > 0.1);
    }

    #[test]
    fn silence_starts_it_over() {
        let mut wave = Wave::default();
        for _ in 0..10 {
            wave.update(0.2, 10.0, Cue::Thump, DT);
        }
        assert_eq!(wave.update(0.0, 10.0, Cue::Thump, DT), 0.0);
        assert_eq!(wave.update(0.2, 10.0, Cue::Thump, DT), 0.0);
    }
}
