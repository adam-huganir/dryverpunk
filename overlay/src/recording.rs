//! The overlay's own view of a recording: every value it draws, one [`Frame`] per recorded game
//! frame. Inputs (`crate::input`) convert their format into this, so the drawing code never sees a
//! file format. Every field defaults to zero, so an input that doesn't have a value yet leaves it
//! out and the overlay draws nothing for it.

use serde::{Deserialize, Serialize};

/// A whole recording: what doesn't change, then the frames in time order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recording {
    pub meta: Meta,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// Where the recording came from (a file name), for messages.
    pub source: String,
    /// The wheel's steering range, rim degrees lock to lock. The soft lock sits at half of it.
    pub steer_range_deg: f32,
    /// Recording times, seconds, of the mark key's presses, which line the recording up with
    /// footage (`--sync`).
    pub marks: Vec<f64>,
}

impl Default for Meta {
    fn default() -> Self {
        Meta {
            source: String::new(),
            steer_range_deg: 540.0,
            marks: Vec::new(),
        }
    }
}

/// One recorded frame. Forces are in the plugin's units: −1..1 of the wheel's full force, right
/// positive.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    /// Seconds from the start of the recording.
    pub t: f64,
    /// The FFB gate was open (driving, focused, no menu).
    pub gate_open: bool,
    pub speed_kmh: f32,
    pub rpm: f32,
    /// Dryverpunk's convention: `0` reverse, `-1` neutral, `1..` forward gears.
    pub gear: i32,
    /// Rim angle, degrees, right positive.
    pub rim_deg: f32,
    /// The force sent to the wheel, after shaping and clipping.
    pub delivered: f32,
    /// The total force asked for, before clipping (can pass ±1).
    pub requested: f32,
    pub clipped: bool,
    pub forces: Forces,
    pub conditions: Conditions,
    pub vibrations: Vibrations,
}

/// The parts of the force, each signed like `delivered`.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Forces {
    pub aligning: f32,
    pub counter_steer: f32,
    pub pull: f32,
    /// Flat tire wobble.
    pub wobble: f32,
    pub heave: f32,
    pub torque_steer: f32,
    /// High-speed centering.
    pub centering: f32,
    pub speed_damper: f32,
    pub soft_lock: f32,
    pub impact: f32,
}

/// The wheel's own condition effects, strengths 0..1.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
}

/// One vibration cue.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Vibration {
    /// The strength the cue asks for, 0..1.
    pub requested: f32,
    /// The strength it actually played at, 0..1, after mixing and headroom.
    pub played: f32,
    pub hz: f32,
}

/// Every vibration cue the model has.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Vibrations {
    pub front_slip: Vibration,
    pub rear_slide: Vibration,
    pub wheelspin: Vibration,
    pub thump: Vibration,
    pub road: Vibration,
    pub stall: Vibration,
    pub engine: Vibration,
    pub limiter: Vibration,
    pub shift: Vibration,
    pub crank: Vibration,
    pub brake: Vibration,
    pub lockup: Vibration,
    pub grind: Vibration,
}

/// A vibration cue, for looping over [`Vibrations`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    FrontSlip,
    RearSlide,
    Wheelspin,
    Thump,
    Road,
    Stall,
    Engine,
    Limiter,
    Shift,
    Crank,
    Brake,
    Lockup,
    Grind,
}

impl Cue {
    pub const ALL: [Cue; 13] = [
        Cue::FrontSlip,
        Cue::RearSlide,
        Cue::Wheelspin,
        Cue::Thump,
        Cue::Road,
        Cue::Stall,
        Cue::Engine,
        Cue::Limiter,
        Cue::Shift,
        Cue::Crank,
        Cue::Brake,
        Cue::Lockup,
        Cue::Grind,
    ];

    /// The cue's frequency before a recording has played it: the model's fixed frequencies, or
    /// a middle value for the ones that vary.
    pub fn default_hz(self) -> f32 {
        match self {
            Cue::FrontSlip => 40.0,
            Cue::RearSlide => 15.0,
            Cue::Wheelspin => 25.0,
            Cue::Thump => 10.0,
            Cue::Road => 30.0,
            Cue::Stall => 5.0,
            Cue::Engine => 40.0,
            Cue::Limiter => 18.0,
            Cue::Shift => 12.0,
            Cue::Crank => 8.0,
            Cue::Brake => 22.0,
            Cue::Lockup => 12.5,
            Cue::Grind => 38.0,
        }
    }
}

impl Vibrations {
    pub fn get(&self, cue: Cue) -> &Vibration {
        match cue {
            Cue::FrontSlip => &self.front_slip,
            Cue::RearSlide => &self.rear_slide,
            Cue::Wheelspin => &self.wheelspin,
            Cue::Thump => &self.thump,
            Cue::Road => &self.road,
            Cue::Stall => &self.stall,
            Cue::Engine => &self.engine,
            Cue::Limiter => &self.limiter,
            Cue::Shift => &self.shift,
            Cue::Crank => &self.crank,
            Cue::Brake => &self.brake,
            Cue::Lockup => &self.lockup,
            Cue::Grind => &self.grind,
        }
    }

    pub fn get_mut(&mut self, cue: Cue) -> &mut Vibration {
        match cue {
            Cue::FrontSlip => &mut self.front_slip,
            Cue::RearSlide => &mut self.rear_slide,
            Cue::Wheelspin => &mut self.wheelspin,
            Cue::Thump => &mut self.thump,
            Cue::Road => &mut self.road,
            Cue::Stall => &mut self.stall,
            Cue::Engine => &mut self.engine,
            Cue::Limiter => &mut self.limiter,
            Cue::Shift => &mut self.shift,
            Cue::Crank => &mut self.crank,
            Cue::Brake => &mut self.brake,
            Cue::Lockup => &mut self.lockup,
            Cue::Grind => &mut self.grind,
        }
    }
}

fn lerp(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

impl Forces {
    fn lerp(&self, b: &Forces, u: f32) -> Forces {
        Forces {
            aligning: lerp(self.aligning, b.aligning, u),
            counter_steer: lerp(self.counter_steer, b.counter_steer, u),
            pull: lerp(self.pull, b.pull, u),
            wobble: lerp(self.wobble, b.wobble, u),
            heave: lerp(self.heave, b.heave, u),
            torque_steer: lerp(self.torque_steer, b.torque_steer, u),
            centering: lerp(self.centering, b.centering, u),
            speed_damper: lerp(self.speed_damper, b.speed_damper, u),
            soft_lock: lerp(self.soft_lock, b.soft_lock, u),
            impact: lerp(self.impact, b.impact, u),
        }
    }
}

impl Conditions {
    fn lerp(&self, b: &Conditions, u: f32) -> Conditions {
        Conditions {
            spring: lerp(self.spring, b.spring, u),
            damper: lerp(self.damper, b.damper, u),
            friction: lerp(self.friction, b.friction, u),
        }
    }
}

impl Frame {
    /// The frame `u` (0..1) of the way from `self` to `b`: continuous values blend; discrete ones
    /// (gear, flags) and the vibrations come from `self`. Vibrations switch from one cue to
    /// another between frames, so a blend would show two cues playing where the wheel played one,
    /// and frequencies it never played.
    pub fn lerp(&self, b: &Frame, u: f32) -> Frame {
        Frame {
            t: self.t + (b.t - self.t) * f64::from(u),
            gate_open: self.gate_open,
            speed_kmh: lerp(self.speed_kmh, b.speed_kmh, u),
            rpm: lerp(self.rpm, b.rpm, u),
            gear: self.gear,
            rim_deg: lerp(self.rim_deg, b.rim_deg, u),
            delivered: lerp(self.delivered, b.delivered, u),
            requested: lerp(self.requested, b.requested, u),
            clipped: self.clipped,
            forces: self.forces.lerp(&b.forces, u),
            conditions: self.conditions.lerp(&b.conditions, u),
            vibrations: self.vibrations,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lerp_holds_vibrations_across_a_cue_switch() {
        let mut a = Frame::default();
        a.vibrations.front_slip = Vibration {
            requested: 0.15,
            played: 0.15,
            hz: 40.0,
        };
        let mut b = Frame {
            t: 1.0,
            delivered: 1.0,
            ..Frame::default()
        };
        b.vibrations.thump = Vibration {
            requested: 0.4,
            played: 0.4,
            hz: 10.0,
        };
        let mid = a.lerp(&b, 0.5);
        assert_eq!(mid.delivered, 0.5);
        assert_eq!(mid.vibrations.front_slip.played, 0.15);
        assert_eq!(mid.vibrations.thump.played, 0.0);
    }
}
