//! Impacts (`docs/tasks/08-ffb/08.6-impacts.md`): a jump in world velocity within one tick
//! jolts the wheel toward the side that was hit, plus a thump on hits and landings.

use super::vibration::CUE_FLOOR;
use crate::car::Motion;

/// World-velocity change in one tick (m/s) that counts as a hit (well above normal driving),
/// and the change for full strength.
const IMPACT_DV_MIN: f32 = 1.0;
const IMPACT_DV_FULL: f32 = 6.0;
/// Longest tick (s) checked for hits: the thresholds are per tick, so over a frame hitch
/// ordinary cornering or braking would pass them (1 g over 120 ms is 1.2 m/s).
const IMPACT_DT_MAX: f32 = 0.05;
/// Largest jolt (force, after the master gain; kept well below full scale for thumbs), and
/// its decay time constant, s.
const IMPACT_GAIN: f32 = 0.6;
const IMPACT_TAU: f32 = 0.08;
/// Thump on the vibration effect: strength, frequency, decay time constant (s).
const THUMP_GAIN: f32 = 0.4;
pub(super) const THUMP_HZ: f32 = 10.0;
const THUMP_TAU: f32 = 0.12;
/// Landing: least time in the air (s), and the downward speed (m/s) for a full thump.
const AIR_TIME_MIN: f32 = 0.15;
const LANDING_VZ_FULL: f32 = 6.0;

/// The decaying jolt and thump, with the last world velocity and the time in the air (s).
#[derive(Default)]
pub(super) struct Impacts {
    last_velocity: Option<[f32; 3]>,
    pub(super) jolt: f32,
    pub(super) thump: f32,
    air_time: f32,
}

impl Impacts {
    /// Detect hits and landings from the car's world velocity and update the decaying jolt
    /// and thump. Runs whether or not the gate is open, so a hit just before it opens doesn't
    /// replay.
    pub(super) fn update(&mut self, motion: Option<Motion>, in_air: bool, dt: f32) {
        let Some(m) = motion else {
            *self = Impacts::default();
            return;
        };
        self.jolt *= (-dt / IMPACT_TAU).exp();
        self.thump *= (-dt / THUMP_TAU).exp();
        if self.thump < CUE_FLOOR {
            self.thump = 0.0;
        }
        let [vx, vy, vz] = m.world_velocity;
        if let Some([lx, ly, lz]) = self.last_velocity {
            let (dx, dy) = (vx - lx, vy - ly);
            let [fx, fy] = m.forward;
            let side = dx * fy - dy * fx; // change toward the car's right
            let change = dx.hypot(dy);
            if !in_air && dt <= IMPACT_DT_MAX && change > IMPACT_DV_MIN {
                let strength =
                    ((change - IMPACT_DV_MIN) / (IMPACT_DV_FULL - IMPACT_DV_MIN)).clamp(0.0, 1.0);
                // Pushed left means hit on the right: jolt the wheel right (toward the hit).
                let jolt = -side.signum() * IMPACT_GAIN * (side.abs() / IMPACT_DV_FULL).min(1.0);
                if jolt.abs() > self.jolt.abs() {
                    self.jolt = jolt;
                }
                self.thump = self.thump.max(THUMP_GAIN * strength);
            }
            if in_air {
                self.air_time += dt;
            } else {
                if self.air_time > AIR_TIME_MIN {
                    // Landing: the downward speed just before touching down.
                    self.thump = self
                        .thump
                        .max(THUMP_GAIN * (-lz / LANDING_VZ_FULL).clamp(0.0, 1.0));
                }
                self.air_time = 0.0;
            }
        }
        self.last_velocity = Some([vx, vy, vz]);
    }
}
