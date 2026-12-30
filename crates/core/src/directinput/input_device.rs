//! An input-only game controller, such as separate pedals or a standalone handbrake.

use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::HWND;
use windows::core::Result;

use super::{
    DIPROP_RANGE_ID, DeviceInfo, direct_input, header, make_diprop, opening, read_state,
    set_data_format,
};
use crate::input::{AXIS_MAX, AXIS_MIN, State};

/// An input-only game controller, such as a standalone handbrake: no force feedback, and
/// opened non-exclusively so other programs (SimHub) can still read it.
pub struct InputDevice {
    info: DeviceInfo,
    device: IDirectInputDevice8W,
    _di: IDirectInput8W,
}

impl InputDevice {
    /// Open a controller from a list already taken (`list_devices`), without enumerating the
    /// controllers again, which can take seconds with some USB devices attached.
    pub fn open(window: HWND, info: &DeviceInfo) -> Result<Self> {
        Self::create(direct_input()?, window, info.clone())
    }

    fn create(di: IDirectInput8W, window: HWND, info: DeviceInfo) -> Result<Self> {
        let _opening = opening();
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
