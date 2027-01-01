use std::time::Duration;

use crate::envelope::Envelope;
use crate::force::Force;
use crate::mixer::TrackId;
use crate::signal::Signal;

/// ln 20: what it takes to decay to 5%.
const DECAY_RATE: f32 = 2.995_732_3;
/// Closer than this (of the whole motor) counts as there.
const CLOSE_ENOUGH: f32 = 0.001;

/// One force playing on a track. A track can have several hits at once.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Voice {
    pub track: TrackId,
    /// Where its strength is going. Its direction is the first pull.
    goal: Force,
    /// Its strength now, before the signal.
    strength: Force,
    lets_go: LetsGo,
    elapsed: Duration,
    /// How far through the wave it is, 0 to 1.
    phase: f32,
    /// The share left after making room for newer forces, 0 to 1.
    pub kept: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LetsGo {
    /// A hit: once at full strength for this long.
    After(Duration),
    WhenTold,
}

impl Voice {
    pub fn hit(track: TrackId, force: Force, envelope: &Envelope) -> Self {
        Self::new(track, force, LetsGo::After(envelope.hold))
    }

    pub fn held(track: TrackId, force: Force) -> Self {
        Self::new(track, force, LetsGo::WhenTold)
    }

    fn new(track: TrackId, goal: Force, lets_go: LetsGo) -> Self {
        Self {
            track,
            goal,
            strength: Force::ZERO,
            lets_go,
            elapsed: Duration::ZERO,
            phase: 0.0,
            kept: 1.0,
        }
    }

    pub fn is_held(&self) -> bool {
        self.lets_go == LetsGo::WhenTold && self.goal != Force::ZERO
    }

    pub fn is_hit(&self) -> bool {
        matches!(self.lets_go, LetsGo::After(_))
    }

    /// Its strength, or what it is rising to.
    pub fn still_to_come(&self) -> Force {
        if self.goal == Force::ZERO {
            self.strength
        } else {
            self.goal
        }
    }

    pub fn is_over(&self) -> bool {
        self.goal == Force::ZERO && self.strength == Force::ZERO
    }

    pub fn strength(&self) -> Force {
        self.strength
    }

    pub fn go_to(&mut self, goal: Force) {
        self.goal = goal;
    }

    pub fn follow(&mut self, envelope: &Envelope, dt: Duration) {
        if self.strength == self.goal
            && let LetsGo::After(left) = &mut self.lets_go
        {
            if left.is_zero() {
                self.goal = Force::ZERO;
            }
            *left = left.saturating_sub(dt);
        }
        let share_of = |time: Duration| dt.as_secs_f32() / time.as_secs_f32();
        let (now, goal) = (self.strength.0, self.goal.0);
        let rising = goal.abs() > now.abs() && now * goal >= 0.0;
        let next = match (rising, envelope.rise, envelope.decay) {
            (true, Duration::ZERO, _) | (false, _, Duration::ZERO) => goal,
            (true, rise, _) => {
                goal.signum() * (now.abs() + goal.abs() * share_of(rise)).min(goal.abs())
            }
            (false, _, decay) => goal + (now - goal) * (-DECAY_RATE * share_of(decay)).exp(),
        };
        let there = (next - goal).abs() < CLOSE_ENOUGH;
        self.strength = if there { self.goal } else { Force(next) };
    }

    /// The force this tick, before the volume, then on to the next one.
    pub fn play(&mut self, signal: &Signal, dt: Duration) -> Force {
        let height = match signal {
            Signal::Steady => 1.0,
            Signal::Wave { shape, hz } => {
                let height = shape.at(self.phase);
                self.phase = (self.phase + hz * dt.as_secs_f32()).rem_euclid(1.0);
                height
            }
            Signal::Clip(clip) => match clip.at(self.elapsed) {
                Some(sample) => sample,
                // A held one starts over.
                None if self.is_held() => {
                    self.elapsed = Duration::ZERO;
                    clip.at(self.elapsed).unwrap_or(0.0)
                }
                None => {
                    (self.goal, self.strength) = (Force::ZERO, Force::ZERO);
                    0.0
                }
            },
        };
        self.elapsed += dt;
        self.strength * height
    }
}
