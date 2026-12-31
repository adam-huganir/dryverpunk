//! Vibrations as force: the device stage works out each vibration's wave and adds it to the
//! force it sends. The wheel's own periodic effects can't do this: on the G923, changing one's
//! strength or frequency starts its wave over, so one that changes every frame only ever plays
//! the start of its first swing (it barely shakes, and pushes the rim to one side).

use std::f32::consts::TAU;

use super::types::{Side, Waveform};

/// One vibration's place in its wave. The strength, the frequency and the shape can change while
/// it plays without starting it over.
#[derive(Default)]
pub(super) struct Wave {
    playing: Option<Playing>,
}

struct Playing {
    /// How far through the wave it is, 0..1.
    turn: f32,
    first_pull: Side,
}

impl Wave {
    /// The force this device tick, `dt` seconds after the last one. From silence, the wave
    /// starts over and pulls to `first_pull`.
    pub(super) fn update(
        &mut self,
        strength: f32,
        hz: f32,
        waveform: Waveform,
        first_pull: Side,
        dt: f32,
    ) -> f32 {
        // A bad reading is silent too: added to the steering force it would cancel that.
        let audible = strength > 0.0 && hz.is_finite();
        if !audible {
            self.playing = None;
            return 0.0;
        }
        let playing = match self.playing.take() {
            Some(playing) => Playing {
                turn: (playing.turn + hz * dt).fract(),
                ..playing
            },
            None => Playing {
                turn: 0.0,
                first_pull,
            },
        };
        let side = match playing.first_pull {
            Side::Left => -1.0,
            Side::Right => 1.0,
        };
        let force = side * strength * waveform.at(playing.turn);
        self.playing = Some(playing);
        force
    }
}

impl Waveform {
    /// The wave's height, -1..1, `turn` (0..1) of the way through. Every wave first goes
    /// up; only the square starts at its full height.
    fn at(self, turn: f32) -> f32 {
        match self {
            Waveform::Sine => (TAU * turn).sin(),
            Waveform::SawUp => 2.0 * (turn + 0.5).fract() - 1.0,
            Waveform::Square => {
                if turn < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.002;

    /// The forces over `seconds` of a wave whose strength follows `strength` of the time.
    fn play(waveform: Waveform, hz: f32, seconds: f32, strength: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut wave = Wave::default();
        (0..(seconds / DT).round() as u32)
            .map(|tick| wave.update(strength(tick as f32 * DT), hz, waveform, Side::Right, DT))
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
        for waveform in [Waveform::Sine, Waveform::SawUp] {
            let forces = play(waveform, 10.0, 0.02, |_| 0.2);
            assert_eq!(forces[0], 0.0);
            assert!(forces[1..].iter().all(|&force| force > 0.0), "{forces:?}");
        }
    }

    #[test]
    fn the_first_pull_is_kept_until_it_ends() {
        let mut wave = Wave::default();
        wave.update(0.2, 10.0, Waveform::Sine, Side::Left, DT);
        assert!(wave.update(0.2, 10.0, Waveform::Sine, Side::Left, DT) < 0.0);
        assert!(wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT) < 0.0);
    }

    #[test]
    fn a_changing_strength_still_swings_both_ways() {
        // A new strength every game frame, like a cue that follows the car.
        let forces = play(Waveform::Sine, 10.0, 0.5, |t| {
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
        for waveform in [Waveform::Sine, Waveform::SawUp, Waveform::Square] {
            let forces = play(waveform, 18.0, 0.5, |_| 0.2);
            assert!(highest(&forces) > 0.18 && highest(&forces) <= 0.2);
            assert!(lowest(&forces) < -0.18 && lowest(&forces) >= -0.2);
        }
    }

    #[test]
    fn another_shape_takes_over_without_starting_over() {
        let mut wave = Wave::default();
        for _ in 0..10 {
            wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT);
        }
        assert!(wave.update(0.2, 10.0, Waveform::SawUp, Side::Right, DT) > 0.05);
    }

    #[test]
    fn a_bad_reading_is_silent() {
        let mut wave = Wave::default();
        for (strength, hz) in [(f32::NAN, 10.0), (0.2, f32::NAN)] {
            wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT);
            let force = wave.update(strength, hz, Waveform::Sine, Side::Right, DT);
            assert_eq!(force, 0.0);
        }
        wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT);
        assert!(wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT) > 0.0);
    }

    #[test]
    fn silence_starts_it_over() {
        let mut wave = Wave::default();
        for _ in 0..10 {
            wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT);
        }
        assert_eq!(wave.update(0.0, 10.0, Waveform::Sine, Side::Right, DT), 0.0);
        assert_eq!(wave.update(0.2, 10.0, Waveform::Sine, Side::Right, DT), 0.0);
    }
}
