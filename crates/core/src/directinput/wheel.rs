//! The force-feedback wheel: its constant force, condition effects and vibration.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::HWND;
use windows::core::{GUID, Result};

use super::{
    DIPROP_AUTOCENTER_ID, DIPROP_RANGE_ID, DeviceInfo, direct_input, enumerate, header,
    make_diprop, opening, read_state_reacquired, set_data_format,
};
use crate::ffb::{Side, Waveform};
use crate::input::{AXIS_MAX, AXIS_MIN, State};
use crate::profile::{self, WheelProfile};

const INFINITE: u32 = u32::MAX;

/// The device's condition effects (`DICONDITION`), computed by the wheel itself from its
/// own position (spring), velocity (damper) or motion (friction).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Spring,
    Damper,
    Friction,
}

impl Condition {
    pub const ALL: [Condition; 3] = [Condition::Spring, Condition::Damper, Condition::Friction];

    fn guid(self) -> GUID {
        match self {
            Condition::Spring => GUID_Spring,
            Condition::Damper => GUID_Damper,
            Condition::Friction => GUID_Friction,
        }
    }
}

pub struct Wheel {
    info: DeviceInfo,
    profile: &'static WheelProfile,
    /// Multiplier from our force convention to the DirectInput magnitude (the profile's,
    /// possibly flipped by the plugin's settings).
    force_sign: f32,
    pub(super) device: IDirectInputDevice8W,
    effect: Option<IDirectInputEffect>,
    /// The constant force's magnitude last sent, to skip unchanged updates.
    last_magnitude: Option<i32>,
    /// Times `poll` re-acquired the device (another program took it).
    reacquires: u32,
    /// Spring, damper, friction (in [`Condition::ALL`] order); `None` if the device refused
    /// to create one. With the coefficient last sent, to skip unchanged updates.
    conditions: [Option<(IDirectInputEffect, i32)>; 3],
    /// The vibration's periodic effects, one per [`Waveform`] (by its number), each with what
    /// was last sent; `None` if not created. One plays at a time.
    vibration: [Option<(IDirectInputEffect, Periodic)>; 2],
    // Keeps DirectInput alive as long as the device.
    _di: IDirectInput8W,
}

/// A centered, symmetric condition with no deadband; `coefficient` and saturation in
/// DirectInput units (0..`DI_FFNOMINALMAX`). Coefficients are the same sign for both
/// directions, so they resist (spring toward center, damper and friction against motion)
/// whatever the device's force sign.
fn condition_params(coefficient: i32) -> DICONDITION {
    DICONDITION {
        lOffset: 0,
        lPositiveCoefficient: coefficient,
        lNegativeCoefficient: coefficient,
        dwPositiveSaturation: DI_FFNOMINALMAX,
        dwNegativeSaturation: DI_FFNOMINALMAX,
        lDeadBand: 0,
    }
}

/// Create and start one condition effect on the X axis, at zero strength.
fn create_condition(device: &IDirectInputDevice8W, kind: Condition) -> Result<IDirectInputEffect> {
    let mut condition = condition_params(0);
    create_effect(device, &kind.guid(), &mut condition)
}

/// A sine on the X axis with `magnitude` (0..`DI_FFNOMINALMAX`) and `period` (microseconds).
/// A periodic effect's magnitude, period (µs) and phase (hundredths of a degree), in
/// DirectInput units.
type Periodic = (u32, u32, u32);

fn periodic_params(magnitude: u32, period: u32, phase: u32) -> DIPERIODIC {
    DIPERIODIC {
        dwMagnitude: magnitude,
        lOffset: 0,
        dwPhase: phase,
        dwPeriod: period,
    }
}

/// A periodic effect at phase 0 swings to the positive DirectInput side first (left on the
/// G923, whose force sign is −1); half a period in (180°, in hundredths) it swings the other
/// way. Measured with `task probe:slots` on the G923 (triangle, 2026-12-11).
const HALF_PERIOD_PHASE: u32 = 18_000;

/// The periodic effect's phase (hundredths of a degree) whose first swing pulls to `side`, on a
/// wheel with `force_sign` (our force convention times it is the DirectInput sign).
fn first_pull_phase(side: Side, force_sign: f32) -> u32 {
    if (side == Side::Right) == (force_sign > 0.0) {
        0
    } else {
        HALF_PERIOD_PHASE
    }
}

/// Create and start an infinite effect on the X axis with type-specific parameters `T`.
fn create_effect<T>(
    device: &IDirectInputDevice8W,
    guid: &GUID,
    type_params: &mut T,
) -> Result<IDirectInputEffect> {
    let mut axes = [0u32];
    let mut directions = [1i32]; // +1 or -1 on one axis; 0 is undefined
    let mut params = DIEFFECT {
        dwSize: size_of::<DIEFFECT>() as u32,
        dwFlags: DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS,
        dwDuration: INFINITE,
        dwSamplePeriod: 0,
        dwGain: DI_FFNOMINALMAX,
        dwTriggerButton: DIEB_NOTRIGGER,
        dwTriggerRepeatInterval: 0,
        cAxes: 1,
        rgdwAxes: axes.as_mut_ptr(),
        rglDirection: directions.as_mut_ptr(),
        lpEnvelope: null_mut(),
        cbTypeSpecificParams: size_of::<T>() as u32,
        lpvTypeSpecificParams: type_params as *mut T as *mut c_void,
        dwStartDelay: 0,
    };
    let mut effect = None;
    unsafe {
        device.CreateEffect(guid, &mut params, &mut effect, None)?;
        let effect = effect.expect("CreateEffect succeeded without an effect");
        effect.Start(1, 0)?;
        Ok(effect)
    }
}

impl Wheel {
    /// Open the first attached force-feedback game controller, preferring one with a known
    /// profile, and start a zero constant force.
    ///
    /// `window` must be a top-level window of this process; DirectInput needs it for
    /// exclusive access, which force feedback requires.
    pub fn open(window: HWND) -> Result<Self> {
        let di = direct_input()?;
        let candidates: Vec<DeviceInfo> = enumerate(&di)?
            .into_iter()
            .filter(DeviceInfo::wheel_candidate)
            .collect();
        // A known wheel first; otherwise only a device DirectInput types as a wheel
        // (`DeviceInfo::wheel_type`).
        let info = candidates
            .iter()
            .find(|d| profile::known(d.vid, d.pid).is_some())
            .or_else(|| candidates.iter().find(|d| d.wheel_type()))
            .cloned()
            .ok_or_else(|| {
                windows::core::Error::new(
                    windows::Win32::Foundation::E_FAIL,
                    "no force-feedback wheel attached",
                )
            })?;
        let profile = profile::for_device(info.vid, info.pid);

        let _opening = opening();
        let mut device = None;
        unsafe { di.CreateDevice(&info.instance, &mut device, None)? };
        let device: IDirectInputDevice8W = device.expect("CreateDevice succeeded without a device");

        set_data_format(&device)?;
        unsafe {
            device.SetCooperativeLevel(window, DISCL_EXCLUSIVE | DISCL_BACKGROUND)?;

            let mut range = DIPROPRANGE {
                diph: header::<DIPROPRANGE>(DIPH_DEVICE),
                lMin: AXIS_MIN,
                lMax: AXIS_MAX,
            };
            device.SetProperty(make_diprop(DIPROP_RANGE_ID), &mut range.diph)?;
            // The plugin owns all force; turn off the device's own centering spring.
            let mut autocenter = DIPROPDWORD {
                diph: header::<DIPROPDWORD>(DIPH_DEVICE),
                dwData: DIPROPAUTOCENTER_OFF,
            };
            device.SetProperty(make_diprop(DIPROP_AUTOCENTER_ID), &mut autocenter.diph)?;

            device.Acquire()?;
        }

        let mut wheel = Wheel {
            info,
            profile,
            force_sign: profile.force_sign,
            device,
            effect: None,
            last_magnitude: None,
            reacquires: 0,
            conditions: [None, None, None],
            vibration: [None, None],
            _di: di,
        };
        wheel.effect = Some(create_effect(
            &wheel.device,
            &GUID_ConstantForce,
            &mut DICONSTANTFORCE { lMagnitude: 0 },
        )?);
        // Optional: the wheel still works for constant force without them.
        for (slot, kind) in wheel.conditions.iter_mut().zip(Condition::ALL) {
            *slot = create_condition(&wheel.device, kind)
                .ok()
                .map(|effect| (effect, 0));
        }
        for (slot, guid) in wheel.vibration.iter_mut().zip([GUID_Sine, GUID_SawtoothUp]) {
            let mut periodic = periodic_params(0, 50_000, 0);
            *slot = create_effect(&wheel.device, &guid, &mut periodic)
                .ok()
                .map(|effect| (effect, (0, 50_000, 0)));
        }
        Ok(wheel)
    }

    pub fn info(&self) -> &DeviceInfo {
        &self.info
    }

    /// The DirectInput device, for bench probes that create their own effects.
    #[doc(hidden)]
    pub fn device(&self) -> &IDirectInputDevice8W {
        &self.device
    }

    /// The profile matched at open ([`profile::GENERIC`] for an unknown device).
    pub fn profile(&self) -> &'static WheelProfile {
        self.profile
    }

    /// Set the force sign (the profile's, or flipped by a setting). Applies from the next
    /// [`Wheel::set_force`].
    pub fn set_force_sign(&mut self, sign: f32) {
        self.force_sign = sign;
    }

    /// Set a condition effect's strength, 0..1 of the device maximum (clamped), centered,
    /// symmetric, no deadband. Only sent to the device when it changes.
    pub fn set_condition(&mut self, kind: Condition, coefficient: f32) -> Result<()> {
        let Some((effect, last)) = &mut self.conditions[kind as usize] else {
            return Ok(());
        };
        let value = (coefficient.clamp(0.0, 1.0) * DI_FFNOMINALMAX as f32) as i32;
        if value == *last {
            return Ok(());
        }
        let mut condition = condition_params(value);
        let mut params = DIEFFECT {
            dwSize: size_of::<DIEFFECT>() as u32,
            cbTypeSpecificParams: size_of::<DICONDITION>() as u32,
            lpvTypeSpecificParams: &mut condition as *mut _ as *mut c_void,
            ..Default::default()
        };
        unsafe { effect.SetParameters(&mut params, DIEP_TYPESPECIFICPARAMS)? };
        *last = value;
        Ok(())
    }

    /// Set the vibration: `magnitude` 0..1 of the device maximum (clamped) at `frequency` Hz,
    /// as a `waveform`, on that shape's effect; the other shapes' effects go silent. A shape
    /// the device refused plays on the sine. Only sent to the device when it changes.
    ///
    /// `first_pull`: the side the wave's first swing pulls to, through the force sign
    /// ([`HALF_PERIOD_PHASE`]). It takes effect when the vibration starts from silence or its
    /// shape or side changes: the effect is restarted at that phase then, so the first pull is
    /// always on that side; strength and frequency changes don't restart it.
    pub fn set_vibration(
        &mut self,
        magnitude: f32,
        frequency: f32,
        waveform: Waveform,
        first_pull: Side,
    ) -> Result<()> {
        let wanted = waveform as usize;
        let playing = if self.vibration[wanted].is_some() {
            wanted
        } else {
            Waveform::Sine as usize
        };
        let magnitude = (magnitude.clamp(0.0, 1.0) * DI_FFNOMINALMAX as f32) as u32;
        let period = (1_000_000.0 / frequency.clamp(1.0, 500.0)) as u32;
        let phase = first_pull_phase(first_pull, self.force_sign);
        for (i, slot) in self.vibration.iter_mut().enumerate() {
            let Some((effect, last)) = slot else { continue };
            let (magnitude, period, phase) = if i == playing {
                (magnitude, period, phase)
            } else {
                (0, last.1, last.2)
            };
            // Unchanged, or both zero (the period doesn't matter then).
            if (magnitude, period, phase) == *last || (magnitude == 0 && last.0 == 0) {
                continue;
            }
            // Starting from silence, or on the other side: restart at the phase.
            let restart = magnitude > 0 && (last.0 == 0 || phase != last.2);
            let mut periodic = periodic_params(magnitude, period, phase);
            let mut params = DIEFFECT {
                dwSize: size_of::<DIEFFECT>() as u32,
                cbTypeSpecificParams: size_of::<DIPERIODIC>() as u32,
                lpvTypeSpecificParams: &mut periodic as *mut _ as *mut c_void,
                ..Default::default()
            };
            let flags = if restart {
                DIEP_TYPESPECIFICPARAMS | DIEP_START
            } else {
                DIEP_TYPESPECIFICPARAMS
            };
            unsafe { effect.SetParameters(&mut params, flags)? };
            *last = (magnitude, period, phase);
        }
        Ok(())
    }

    /// Read the current state, re-acquiring once if the device was lost. After a
    /// re-acquire every effect is started again and the force re-sent: losing the device
    /// (to another program taking it exclusively) stops all effects, and updates alone don't
    /// restart them. Counted in [`Wheel::reacquires`].
    pub fn poll(&mut self) -> Result<State> {
        let (state, reacquired) = read_state_reacquired(&self.device)?;
        if reacquired {
            self.reacquires += 1;
            self.restart_effects();
        }
        Ok(state)
    }

    /// How many times [`Wheel::poll`] had to re-acquire the device.
    pub fn reacquires(&self) -> u32 {
        self.reacquires
    }

    /// Start every effect again and forget the values last sent, so the next updates send
    /// them all.
    pub fn restart_effects(&mut self) {
        unsafe {
            if let Some(effect) = &self.effect {
                let _ = effect.Start(1, 0);
            }
            for (effect, last) in self.conditions.iter_mut().flatten() {
                let _ = effect.Start(1, 0);
                *last = -1;
            }
            for (effect, last) in self.vibration.iter_mut().flatten() {
                let _ = effect.Start(1, 0);
                // Unknown, so the next set resends; a real period for a slot that stays silent.
                *last = (u32::MAX, 50_000, 0);
            }
        }
        self.last_magnitude = None;
    }

    /// Set the constant force: positive pushes the wheel right, negative left, full scale at
    /// ±1.0. Values are clamped. The force sign maps this onto the device's DirectInput sign.
    /// An unchanged magnitude isn't sent again.
    ///
    /// The device gets the size as a non-negative magnitude and the side as the effect's
    /// direction (+1 or -1 on X), both on every update, as DirectInput documents for one axis
    /// (a direction of 0 is undefined there).
    pub fn set_force(&mut self, force: f32) -> Result<()> {
        let Some(effect) = &self.effect else {
            return Ok(());
        };
        let magnitude = (self.force_sign * force.clamp(-1.0, 1.0) * DI_FFNOMINALMAX as f32) as i32;
        if self.last_magnitude == Some(magnitude) {
            return Ok(());
        }
        let mut constant = DICONSTANTFORCE {
            lMagnitude: magnitude.abs(),
        };
        let mut axes = [0u32];
        let mut directions = [if magnitude < 0 { -1i32 } else { 1 }];
        let mut params = DIEFFECT {
            dwSize: size_of::<DIEFFECT>() as u32,
            dwFlags: DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS,
            cAxes: 1,
            rgdwAxes: axes.as_mut_ptr(),
            rglDirection: directions.as_mut_ptr(),
            cbTypeSpecificParams: size_of::<DICONSTANTFORCE>() as u32,
            lpvTypeSpecificParams: &mut constant as *mut _ as *mut c_void,
            ..Default::default()
        };
        unsafe { effect.SetParameters(&mut params, DIEP_TYPESPECIFICPARAMS | DIEP_DIRECTION)? };
        self.last_magnitude = Some(magnitude);
        Ok(())
    }
}

impl Drop for Wheel {
    /// Stop and release every effect so the wheel never keeps pulling after we're gone.
    fn drop(&mut self) {
        unsafe {
            let conditions = self
                .conditions
                .iter_mut()
                .filter_map(|c| c.take().map(|(effect, _)| effect));
            let vibration = self
                .vibration
                .iter_mut()
                .filter_map(|v| v.take().map(|(effect, _)| effect));
            for effect in self
                .effect
                .take()
                .into_iter()
                .chain(conditions)
                .chain(vibration)
            {
                let _ = effect.Stop();
                let _ = effect.Unload();
            }
            let _ = self.device.SendForceFeedbackCommand(DISFFC_STOPALL);
            let _ = self.device.Unacquire();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HALF_PERIOD_PHASE, Side, first_pull_phase};

    #[test]
    fn the_first_pull_follows_the_force_sign() {
        // G923 (force sign -1): phase 0 goes left, half a period in goes right.
        assert_eq!(first_pull_phase(Side::Left, -1.0), 0);
        assert_eq!(first_pull_phase(Side::Right, -1.0), HALF_PERIOD_PHASE);
        // A wheel with the DirectInput sign: the other way round.
        assert_eq!(first_pull_phase(Side::Right, 1.0), 0);
        assert_eq!(first_pull_phase(Side::Left, 1.0), HALF_PERIOD_PHASE);
    }
}
