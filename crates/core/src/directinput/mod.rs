//! DirectInput8 device layer for force-feedback wheels (docs/using/hardware/wheels.md).
//!
//! [`Wheel`] opens the first force-feedback game controller, preferring one with a known
//! profile (`profile.rs`), reads its axes and buttons, and owns one constant-force effect plus
//! the device's own spring, damper and friction condition effects and a sine vibration, which
//! run in the wheel's firmware at its own rate. [`InputDevice`] opens an input-only controller
//! (pedals, a handbrake). The same code runs in the standalone probes (`crates/core/examples/`) and in the
//! game; the only difference is the window handle passed to `open`.

mod input_device;
mod logitech;
mod wheel;

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, MutexGuard};

use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::core::{BOOL, GUID, Interface, Result};

pub use input_device::InputDevice;
pub use wheel::{Condition, Wheel};

use crate::input::State;

/// `DIDFT_OPTIONAL`, missing from the `windows` crate: don't fail if the device lacks the object.
const DIDFT_OPTIONAL: u32 = 0x8000_0000;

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
    /// DirectInput's device type, the low byte of `dwDevType` (`DI8DEVTYPE_*`).
    pub dev_type: u8,
    instance: GUID,
}

impl DeviceInfo {
    /// Its USB IDs, as binds name it.
    pub fn id(&self) -> input_binds::DeviceId {
        input_binds::DeviceId {
            vid: self.vid,
            pid: self.pid,
        }
    }
}

/// The buffer layout the data format describes (the same as `DIJOYSTATE2`'s first part).
#[repr(C)]
struct RawState {
    axes: [i32; 6],
    sliders: [i32; 2],
    pov: [u32; 4],
    buttons: [u8; 128],
}

/// Held while a device is opened, so only one is at a time: opening a second controller while
/// the wheel's effects are created can leave the wheel's open hanging forever.
static OPENING: Mutex<()> = Mutex::new(());

fn opening() -> MutexGuard<'static, ()> {
    OPENING.lock().unwrap_or_else(|e| e.into_inner())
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

/// `DI8DEVTYPE_DRIVING`: wheels.
const DI8DEVTYPE_DRIVING: u8 = 0x16;
/// `DI8DEVTYPE_1STPERSON`: what Moza bases report.
const DI8DEVTYPE_1STPERSON: u8 = 0x18;

impl DeviceInfo {
    /// DirectInput types the device as a wheel ("driving") or as "first person", as Moza
    /// bases are, so one without a profile may be opened as a wheel. Joysticks and gamepads
    /// aren't: they would be taken over in exclusive mode and read with the wheel mapping.
    pub fn wheel_type(&self) -> bool {
        matches!(self.dev_type, DI8DEVTYPE_DRIVING | DI8DEVTYPE_1STPERSON)
    }

    /// [`Wheel::open`] may take this device: a force feedback device with a profile, or one
    /// typed as a wheel. Nothing else opens such a device, since a second handle on the wheel
    /// while it's being opened exclusively left the wheel reading zeros.
    pub fn wheel_candidate(&self) -> bool {
        self.force_feedback
            && (crate::profile::known(self.vid, self.pid).is_some() || self.wheel_type())
    }
}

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
            dev_type: (d.dwDevType & 0xFF) as u8,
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

fn header<T>(how: u32) -> DIPROPHEADER {
    DIPROPHEADER {
        dwSize: size_of::<T>() as u32,
        dwHeaderSize: size_of::<DIPROPHEADER>() as u32,
        dwObj: 0,
        dwHow: how,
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
