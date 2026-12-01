//! DirectInput8 device layer for force-feedback wheels (docs/tasks/03-device-ffb-in-game.md,
//! tested on the Logitech G923).
//!
//! Opens the first force-feedback game controller, preferring one with a known profile
//! (`profile.rs`), reads its axes and buttons, and owns one constant-force
//! effect plus the device's own spring, damper and friction condition effects (docs/tasks/
//! 08-ffb/08.2 and 08.3) and a sine vibration (08.7, slip), which run in the wheel's
//! firmware at its own rate. The same code runs in the standalone probe (`task probe`) and in the game; the
//! only difference is the window handle passed to [`Wheel::open`].

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};

use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::core::{BOOL, GUID, Interface, Result};

use crate::profile::{self, WheelProfile};

/// `DIDFT_OPTIONAL`, missing from the `windows` crate: don't fail if the device lacks the object.
const DIDFT_OPTIONAL: u32 = 0x8000_0000;
const INFINITE: u32 = u32::MAX;
/// Axis range we ask DirectInput to report every axis in.
pub const AXIS_MIN: i32 = -32768;
pub const AXIS_MAX: i32 = 32767;

/// `MAKEDIPROP(n)`: DirectInput property IDs are small integers passed as GUID pointers.
/// (The `windows` crate exposes them as GUID values, which DirectInput would misread.)
fn make_diprop(id: usize) -> *const GUID {
    id as *const GUID
}
const DIPROP_RANGE_ID: usize = 4;
const DIPROP_AUTOCENTER_ID: usize = 9;

/// An attached game controller as DirectInput reports it.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub force_feedback: bool,
    /// DirectInput's device type is "driving" (a wheel), so an unknown one may be opened.
    pub driving: bool,
    instance: GUID,
}

/// One snapshot of the device. Axes are scaled to `AXIS_MIN..=AXIS_MAX`.
#[derive(Clone, Debug)]
pub struct State {
    /// X, Y, Z, Rx, Ry, Rz, slider 0, slider 1, in DirectInput order.
    pub axes: [i32; 8],
    /// First POV hat in hundredths of a degree, or `u32::MAX` when centered.
    pub pov: u32,
    pub buttons: [bool; 128],
}

/// The H-shifter position: neutral when no gear button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Reverse,
    Neutral,
    /// 1–6.
    Forward(u8),
}

impl std::fmt::Display for Gear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Gear::Reverse => write!(f, "R"),
            Gear::Neutral => write!(f, "N"),
            Gear::Forward(n) => write!(f, "{n}"),
        }
    }
}

impl State {
    pub fn pressed(&self) -> impl Iterator<Item = usize> + '_ {
        self.buttons
            .iter()
            .enumerate()
            .filter(|(_, b)| **b)
            .map(|(i, _)| i)
    }

    /// The D-pad (first POV hat) angle in whole degrees clockwise from up, or `None` when
    /// centered. DirectInput reports centered as 0xFFFF in the low word.
    pub fn dpad_degrees(&self) -> Option<u32> {
        (self.pov & 0xFFFF != 0xFFFF).then_some(self.pov / 100)
    }

    /// The D-pad as Xbox pad D-pad bits ([`pad`](crate::profile::pad)); a diagonal sets two.
    pub fn dpad_pad_bits(&self) -> u16 {
        use crate::profile::pad;
        let Some(d) = self.dpad_degrees() else {
            return 0;
        };
        // Each direction covers its 90° quarter plus the diagonals either side.
        let near = |center: u32| {
            let off = (d + 360 - center) % 360;
            off <= 45 || off >= 315
        };
        [
            (0, pad::DPAD_UP),
            (90, pad::DPAD_RIGHT),
            (180, pad::DPAD_DOWN),
            (270, pad::DPAD_LEFT),
        ]
        .iter()
        .filter(|(center, _)| near(*center))
        .fold(0, |bits, (_, bit)| bits | bit)
    }

    /// The D-pad direction as text: "up", "up-right", …, or "-" when centered.
    pub fn dpad(&self) -> &'static str {
        const NAMES: [&str; 8] = [
            "up",
            "up-right",
            "right",
            "down-right",
            "down",
            "down-left",
            "left",
            "up-left",
        ];
        match self.dpad_degrees() {
            Some(degrees) => NAMES[(((degrees + 22) / 45) % 8) as usize],
            None => "-",
        }
    }

    /// The shifter gear, with reverse at button `reverse_button` and gears 1–6 on the next
    /// six buttons (the profile's `shifter_reverse_button`). If several gear buttons read as
    /// held, the lowest wins.
    pub fn gear(&self, reverse_button: usize) -> Gear {
        let first = reverse_button;
        match (first..=first + 6).find(|&b| self.buttons.get(b).is_some_and(|&held| held)) {
            Some(b) if b == first => Gear::Reverse,
            Some(b) => Gear::Forward((b - first) as u8),
            None => Gear::Neutral,
        }
    }
}

/// The buffer layout our data format describes (the same as `DIJOYSTATE2`'s first part).
#[repr(C)]
struct RawState {
    axes: [i32; 6],
    sliders: [i32; 2],
    pov: [u32; 4],
    buttons: [u8; 128],
}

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
    device: IDirectInputDevice8W,
    effect: Option<IDirectInputEffect>,
    /// The constant force's magnitude last sent, to skip unchanged updates.
    last_magnitude: Option<i32>,
    /// Times `poll` re-acquired the device (another program took it).
    reacquires: u32,
    /// Spring, damper, friction (in [`Condition::ALL`] order); `None` if the device refused
    /// to create one. With the coefficient last sent, to skip unchanged updates.
    conditions: [Option<(IDirectInputEffect, i32)>; 3],
    /// Sine vibration, with the magnitude and period last sent; `None` if not created.
    vibration: Option<(IDirectInputEffect, (u32, u32))>,
    // Keeps DirectInput alive as long as the device.
    _di: IDirectInput8W,
}

fn direct_input() -> Result<IDirectInput8W> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let mut out: *mut c_void = null_mut();
        DirectInput8Create(
            module.into(),
            DIRECTINPUT_VERSION,
            &IDirectInput8W::IID,
            &mut out,
            None,
        )?;
        Ok(IDirectInput8W::from_raw(out))
    }
}

unsafe extern "system" fn collect(instance: *mut DIDEVICEINSTANCEW, found: *mut c_void) -> BOOL {
    let (instance, found) = unsafe { (&*instance, &mut *(found as *mut Vec<DIDEVICEINSTANCEW>)) };
    found.push(*instance);
    BOOL(DIENUM_CONTINUE as i32)
}

fn utf16(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// `DI8DEVTYPE_DRIVING`, the low byte of `dwDevType` for wheels.
const DI8DEVTYPE_DRIVING: u32 = 0x16;

fn enumerate(di: &IDirectInput8W) -> Result<Vec<DeviceInfo>> {
    let all = enumerate_flags(di, DIEDFL_ATTACHEDONLY)?;
    let ffb = enumerate_flags(di, DIEDFL_ATTACHEDONLY | DIEDFL_FORCEFEEDBACK)?;
    Ok(all
        .iter()
        .map(|d| DeviceInfo {
            name: utf16(&d.tszProductName),
            // DirectInput packs the USB IDs into the product GUID: Data1 = MAKELONG(VID, PID).
            vid: (d.guidProduct.data1 & 0xFFFF) as u16,
            pid: (d.guidProduct.data1 >> 16) as u16,
            force_feedback: ffb.iter().any(|f| f.guidInstance == d.guidInstance),
            driving: d.dwDevType & 0xFF == DI8DEVTYPE_DRIVING,
            instance: d.guidInstance,
        })
        .collect())
}

fn enumerate_flags(di: &IDirectInput8W, flags: u32) -> Result<Vec<DIDEVICEINSTANCEW>> {
    let mut found: Vec<DIDEVICEINSTANCEW> = Vec::new();
    unsafe {
        di.EnumDevices(
            DI8DEVCLASS_GAMECTRL,
            Some(collect),
            &mut found as *mut _ as *mut c_void,
            flags,
        )?;
    }
    Ok(found)
}

/// Attached game controllers, for diagnostics.
pub fn list_devices() -> Result<Vec<DeviceInfo>> {
    enumerate(&direct_input()?)
}

/// Set the data format to [`RawState`]. DirectInput copies the format, so the arrays only
/// need to live for the call.
fn set_data_format(device: &IDirectInputDevice8W) -> Result<()> {
    let flags = DIDFT_ANYINSTANCE | DIDFT_OPTIONAL;
    let axis_guids = [
        GUID_XAxis,
        GUID_YAxis,
        GUID_ZAxis,
        GUID_RxAxis,
        GUID_RyAxis,
        GUID_RzAxis,
        GUID_Slider,
        GUID_Slider,
    ];
    let mut objects = Vec::with_capacity(8 + 4 + 128);
    for (i, guid) in axis_guids.iter().enumerate() {
        objects.push(DIOBJECTDATAFORMAT {
            pguid: guid,
            dwOfs: (i * 4) as u32,
            dwType: DIDFT_AXIS | flags,
            dwFlags: DIDOI_ASPECTPOSITION,
        });
    }
    for i in 0..4 {
        objects.push(DIOBJECTDATAFORMAT {
            pguid: &GUID_POV,
            dwOfs: (32 + i * 4) as u32,
            dwType: DIDFT_POV | flags,
            dwFlags: 0,
        });
    }
    for i in 0..128 {
        objects.push(DIOBJECTDATAFORMAT {
            pguid: null(),
            dwOfs: (48 + i) as u32,
            dwType: DIDFT_BUTTON | flags,
            dwFlags: 0,
        });
    }
    let mut format = DIDATAFORMAT {
        dwSize: size_of::<DIDATAFORMAT>() as u32,
        dwObjSize: size_of::<DIOBJECTDATAFORMAT>() as u32,
        dwFlags: DIDF_ABSAXIS,
        dwDataSize: size_of::<RawState>() as u32,
        dwNumObjs: objects.len() as u32,
        rgodf: objects.as_mut_ptr(),
    };
    unsafe { device.SetDataFormat(&mut format) }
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
fn periodic_params(magnitude: u32, period: u32) -> DIPERIODIC {
    DIPERIODIC {
        dwMagnitude: magnitude,
        lOffset: 0,
        dwPhase: 0,
        dwPeriod: period,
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

fn header<T>(how: u32) -> DIPROPHEADER {
    DIPROPHEADER {
        dwSize: size_of::<T>() as u32,
        dwHeaderSize: size_of::<DIPROPHEADER>() as u32,
        dwObj: 0,
        dwHow: how,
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
            .filter(|d| d.force_feedback)
            .collect();
        // A known wheel first; otherwise only a device DirectInput calls a wheel, so a
        // force-feedback joystick or gamepad isn't taken over (exclusive mode) and read with
        // the wheel mapping.
        let info = candidates
            .iter()
            .find(|d| profile::known(d.vid, d.pid).is_some())
            .or_else(|| candidates.iter().find(|d| d.driving))
            .cloned()
            .ok_or_else(|| {
                windows::core::Error::new(
                    windows::Win32::Foundation::E_FAIL,
                    "no force-feedback wheel attached",
                )
            })?;
        let profile = profile::for_device(info.vid, info.pid);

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
            vibration: None,
            _di: di,
        };
        wheel.effect = Some(wheel.create_constant_force()?);
        // Optional: the wheel still works for constant force without them.
        for (slot, kind) in wheel.conditions.iter_mut().zip(Condition::ALL) {
            *slot = create_condition(&wheel.device, kind)
                .ok()
                .map(|effect| (effect, 0));
        }
        let mut sine = periodic_params(0, 50_000);
        wheel.vibration = create_effect(&wheel.device, &GUID_Sine, &mut sine)
            .ok()
            .map(|effect| (effect, (0, 50_000)));
        Ok(wheel)
    }

    pub fn info(&self) -> &DeviceInfo {
        &self.info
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

    fn create_constant_force(&self) -> Result<IDirectInputEffect> {
        let mut axes = [0u32]; // X axis offset in our data format
        // A one-axis direction must be +1 or -1; 0 is undefined (see `set_force`).
        let mut directions = [1i32];
        let mut force = DICONSTANTFORCE { lMagnitude: 0 };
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
            cbTypeSpecificParams: size_of::<DICONSTANTFORCE>() as u32,
            lpvTypeSpecificParams: &mut force as *mut _ as *mut c_void,
            dwStartDelay: 0,
        };
        let mut effect = None;
        unsafe {
            self.device
                .CreateEffect(&GUID_ConstantForce, &mut params, &mut effect, None)?;
            let effect = effect.expect("CreateEffect succeeded without an effect");
            effect.Start(1, 0)?;
            Ok(effect)
        }
    }

    /// Whether the device created this condition effect.
    pub fn has_condition(&self, kind: Condition) -> bool {
        self.conditions[kind as usize].is_some()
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

    /// Whether the device created the vibration effect.
    pub fn has_vibration(&self) -> bool {
        self.vibration.is_some()
    }

    /// Set the sine vibration: `magnitude` 0..1 of the device maximum (clamped) at
    /// `frequency` Hz. Only sent to the device when it changes.
    pub fn set_vibration(&mut self, magnitude: f32, frequency: f32) -> Result<()> {
        let Some((effect, last)) = &mut self.vibration else {
            return Ok(());
        };
        let magnitude = (magnitude.clamp(0.0, 1.0) * DI_FFNOMINALMAX as f32) as u32;
        let period = (1_000_000.0 / frequency.clamp(1.0, 500.0)) as u32;
        // Unchanged, or both zero (the period doesn't matter then).
        if (magnitude, period) == *last || (magnitude == 0 && last.0 == 0) {
            return Ok(());
        }
        let mut sine = periodic_params(magnitude, period);
        let mut params = DIEFFECT {
            dwSize: size_of::<DIEFFECT>() as u32,
            cbTypeSpecificParams: size_of::<DIPERIODIC>() as u32,
            lpvTypeSpecificParams: &mut sine as *mut _ as *mut c_void,
            ..Default::default()
        };
        unsafe { effect.SetParameters(&mut params, DIEP_TYPESPECIFICPARAMS)? };
        *last = (magnitude, period);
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
            if let Some((effect, last)) = &mut self.vibration {
                let _ = effect.Start(1, 0);
                *last = (u32::MAX, 0);
            }
        }
        self.last_magnitude = None;
    }

    /// Set the constant force: positive pushes the wheel right, negative left, full scale at
    /// ±1.0. Values are clamped. The force sign maps this onto the device's DirectInput sign.
    /// An unchanged magnitude isn't sent again.
    ///
    /// The device gets the size as a non-negative magnitude and the side as the effect's
    /// direction (+1 or -1 on X), both on every update. Until 2026-11-30 the effect had a
    /// direction of 0, which DirectInput leaves undefined on one axis, and the side came
    /// from the magnitude's sign. (That wasn't shown to cause the drift, which was the rev
    /// lights; this is the documented form.)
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

    /// Show `rpm` on the wheel's rev lights through the Logitech driver (G HUB or LGS), as
    /// a DirectInput escape on this same device: the first light comes on at
    /// `first_led_on`, all are lit from just below `red_line` (above it they stay lit: the
    /// driver doesn't flash them on the G923, so a caller that wants a blink does it itself).
    /// Any units work as long as the three agree (0..1 here). This is the path behind
    /// the Logitech SDK's `LogiPlayLedsDInput`; the escape's layout (command 0, then size,
    /// version 1 and the three floats) is from ikt32's GTAVManualTransmission
    /// (docs/references/credits.md). Nothing else opens the wheel (the HID++ way, removed
    /// 2026-12-01, wrote through a second handle and broke the force feedback). Other wheels and drivers reject it or ignore it.
    pub fn play_leds(&mut self, rpm: f32, first_led_on: f32, red_line: f32) -> Result<()> {
        /// The escape's input, as the driver reads it.
        #[repr(C)]
        struct LedData {
            size: u32,
            version: u32,
            rpm: f32,
            first_led_on: f32,
            red_line: f32,
        }
        const COMMAND_LEDS: u32 = 0;
        const VERSION: u32 = 1;
        let mut data = LedData {
            size: size_of::<LedData>() as u32,
            version: VERSION,
            rpm,
            first_led_on,
            red_line,
        };
        let mut escape = DIEFFESCAPE {
            dwSize: size_of::<DIEFFESCAPE>() as u32,
            dwCommand: COMMAND_LEDS,
            lpvInBuffer: &mut data as *mut _ as *mut c_void,
            cbInBuffer: size_of::<LedData>() as u32,
            lpvOutBuffer: null_mut(),
            cbOutBuffer: 0,
        };
        unsafe { self.device.Escape(&mut escape) }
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
            let vibration = self.vibration.take().map(|(effect, _)| effect);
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

/// Read a device's current state, re-acquiring once if the device was lost.
fn read_state(device: &IDirectInputDevice8W) -> Result<State> {
    read_state_reacquired(device).map(|(state, _)| state)
}

/// [`read_state`], and whether it had to re-acquire the device.
fn read_state_reacquired(device: &IDirectInputDevice8W) -> Result<(State, bool)> {
    let mut raw = RawState {
        axes: [0; 6],
        sliders: [0; 2],
        pov: [0; 4],
        buttons: [0; 128],
    };
    let read = |raw: &mut RawState| unsafe {
        let _ = device.Poll();
        device.GetDeviceState(size_of::<RawState>() as u32, raw as *mut _ as *mut c_void)
    };
    let mut reacquired = false;
    if read(&mut raw).is_err() {
        unsafe { device.Acquire()? };
        read(&mut raw)?;
        reacquired = true;
    }
    let mut axes = [0; 8];
    axes[..6].copy_from_slice(&raw.axes);
    axes[6..].copy_from_slice(&raw.sliders);
    Ok((
        State {
            axes,
            pov: raw.pov[0],
            buttons: raw.buttons.map(|b| b & 0x80 != 0),
        },
        reacquired,
    ))
}

/// An input-only game controller, such as a standalone handbrake: no force feedback, and
/// opened non-exclusively so other programs (SimHub) can still read it.
pub struct InputDevice {
    info: DeviceInfo,
    device: IDirectInputDevice8W,
    _di: IDirectInput8W,
}

impl InputDevice {
    /// Open the first attached game controller that `pick` accepts.
    pub fn open(window: HWND, pick: impl Fn(&DeviceInfo) -> bool) -> Result<Self> {
        let di = direct_input()?;
        let info = enumerate(&di)?
            .into_iter()
            .find(|d| pick(d))
            .ok_or_else(|| {
                windows::core::Error::new(
                    windows::Win32::Foundation::E_FAIL,
                    "no matching device attached",
                )
            })?;
        let mut device = None;
        unsafe { di.CreateDevice(&info.instance, &mut device, None)? };
        let device: IDirectInputDevice8W = device.expect("CreateDevice succeeded without a device");
        set_data_format(&device)?;
        unsafe {
            device.SetCooperativeLevel(window, DISCL_NONEXCLUSIVE | DISCL_BACKGROUND)?;
            let mut range = DIPROPRANGE {
                diph: header::<DIPROPRANGE>(DIPH_DEVICE),
                lMin: AXIS_MIN,
                lMax: AXIS_MAX,
            };
            device.SetProperty(make_diprop(DIPROP_RANGE_ID), &mut range.diph)?;
            device.Acquire()?;
        }
        Ok(InputDevice {
            info,
            device,
            _di: di,
        })
    }

    pub fn info(&self) -> &DeviceInfo {
        &self.info
    }

    pub fn poll(&mut self) -> Result<State> {
        read_state(&self.device)
    }
}

impl Drop for InputDevice {
    fn drop(&mut self) {
        let _ = unsafe { self.device.Unacquire() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_buttons(held: &[usize]) -> State {
        let mut buttons = [false; 128];
        for &b in held {
            buttons[b] = true;
        }
        State {
            axes: [0; 8],
            pov: u32::MAX,
            buttons,
        }
    }

    #[test]
    fn dpad_bits_from_the_pov_angle() {
        use crate::profile::pad;
        let at = |pov: u32| State {
            pov,
            ..with_buttons(&[])
        };
        assert_eq!(at(u32::MAX).dpad_pad_bits(), 0);
        assert_eq!(at(0).dpad_pad_bits(), pad::DPAD_UP);
        assert_eq!(at(9000).dpad_pad_bits(), pad::DPAD_RIGHT);
        assert_eq!(at(4500).dpad_pad_bits(), pad::DPAD_UP | pad::DPAD_RIGHT);
        assert_eq!(at(31500).dpad_pad_bits(), pad::DPAD_UP | pad::DPAD_LEFT);
        assert_eq!(at(18000).dpad_pad_bits(), pad::DPAD_DOWN);
    }

    #[test]
    fn gear_from_the_reverse_button_up() {
        assert_eq!(with_buttons(&[]).gear(11), Gear::Neutral);
        assert_eq!(with_buttons(&[11]).gear(11), Gear::Reverse);
        assert_eq!(with_buttons(&[12]).gear(11), Gear::Forward(1));
        assert_eq!(with_buttons(&[17]).gear(11), Gear::Forward(6));
        assert_eq!(with_buttons(&[18]).gear(11), Gear::Neutral);
        assert_eq!(with_buttons(&[14, 16]).gear(11), Gear::Forward(3));
        // Near the end of the button array: no panic.
        assert_eq!(with_buttons(&[127]).gear(124), Gear::Forward(3));
    }
}
