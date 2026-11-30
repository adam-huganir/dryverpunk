//! Rev lights on the G923 for Xbox and PC (`046D:C26E`), over HID++ 2.0 feature 0x807A
//! (docs/hardware/g923.md#rev-lights). Exploratory: the byte layout comes from
//! grzesiug/Logitech-G923-RPM-LED-controller (MIT) and the feature's behavior from the
//! mescon/logitech-trueforce-linux-driver wiki (facts only; see docs/references/credits.md).
//!
//! The wheel's vendor interface has two HID collections on usage page 0xFF43: 0x0602 takes
//! commands (20-byte long reports, ID 0x11) and 0x0604 sends the replies. A command is
//! `11 FF <feature index> <fn << 4 | sw id> <params...>`, zero-padded to 20 bytes.
//!
//! Sequence: ask the root feature (index 0) for 0x807A's index; ask 0x807A fn2 which effect
//! the strip shows, and if none (0), start the rev display with fn3 effect 2 (the wheel
//! refuses levels otherwise); then each level is fn2 followed by fn6 `00 01 00 0A 00 LL`,
//! LL 0..=10.

use std::time::{Duration, Instant};

use windows::core::{Result, GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_OVERLAPPED,
    FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

pub const VID: u16 = 0x046D;
/// G923 for Xbox and PC. The PlayStation edition (`C266`) uses a different command
/// (`F8 12 <mask>`) and isn't supported yet.
pub const PID: u16 = 0xC26E;
const USAGE_PAGE: u16 = 0xFF43;
const USAGE_COMMAND: u16 = 0x0602;
const USAGE_REPLY: u16 = 0x0604;
const REPORT_LONG: u8 = 0x11;
const LONG_LEN: usize = 20;
/// The wired wheel base.
const DEVICE: u8 = 0xFF;
/// Our software ID (low nibble of the function byte), so replies to us are told apart from
/// G HUB's (0x0A) and the kernel driver's.
const SW_ID: u8 = 0x0D;
const FEATURE_RPM: u16 = 0x807A;
/// Levels the strip takes: 0 (dark) to 10 (all lit).
pub const MAX_LEVEL: u8 = 10;
const REPLY_TIMEOUT: Duration = Duration::from_millis(250);

/// An open rev-light strip.
pub struct RevLights {
    command: HANDLE,
    reply: HANDLE,
    reply_len: usize,
    event: HANDLE,
    feature: u8,
}

// The handles are plain kernel handles, used from one thread at a time.
unsafe impl Send for RevLights {}

/// One HID interface of the wheel: its path and top-level usage.
struct Interface {
    path: Vec<u16>,
    usage_page: u16,
    usage: u16,
    input_len: usize,
}

fn interfaces(vid: u16, pid: u16) -> Vec<Interface> {
    let mut found = Vec::new();
    unsafe {
        let guid: GUID = HidD_GetHidGuid();
        let Ok(set) = SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return found;
        };
        for index in 0.. {
            let mut data = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut data).is_err() {
                break;
            }
            // The detail struct is variable length: a u32 size and the path's UTF-16.
            let mut needed = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(set, &data, None, 0, Some(&mut needed), None);
            // A failed size query (say, the device went away) leaves `needed` unset.
            if (needed as usize) < size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() {
                continue;
            }
            let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &data, Some(detail), needed, None, None)
                .is_err()
            {
                continue;
            }
            let start = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut path: Vec<u16> = (0..)
                .map(|i| *start.add(i))
                .take_while(|&c| c != 0)
                .collect();
            path.push(0);
            if let Some(i) = describe(&path, vid, pid) {
                found.push(i);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    found
}

/// The interface's IDs and usage, opened without read or write access (allowed while
/// another program holds the device).
fn describe(path: &[u16], vid: u16, pid: u16) -> Option<Interface> {
    unsafe {
        let handle = CreateFileW(
            PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()?;
        let mut attributes = HIDD_ATTRIBUTES {
            Size: size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        let mut result = None;
        if HidD_GetAttributes(handle, &mut attributes)
            && attributes.VendorID == vid
            && attributes.ProductID == pid
        {
            let mut data = PHIDP_PREPARSED_DATA::default();
            if HidD_GetPreparsedData(handle, &mut data) {
                let mut caps = HIDP_CAPS::default();
                if HidP_GetCaps(data, &mut caps).is_ok() {
                    result = Some(Interface {
                        path: path.to_vec(),
                        usage_page: caps.UsagePage,
                        usage: caps.Usage,
                        input_len: caps.InputReportByteLength as usize,
                    });
                }
                let _ = HidD_FreePreparsedData(data);
            }
        }
        let _ = CloseHandle(handle);
        result
    }
}

fn open(path: &[u16], overlapped: bool) -> Result<HANDLE> {
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            if overlapped {
                FILE_FLAG_OVERLAPPED
            } else {
                FILE_FLAGS_AND_ATTRIBUTES(0)
            },
            None,
        )
    }
}

fn error(text: &str) -> windows::core::Error {
    windows::core::Error::new(windows::Win32::Foundation::E_FAIL, text)
}

impl RevLights {
    /// Finds the wheel's command and reply collections, looks up the rev-light feature and
    /// starts the rev display if it's off.
    pub fn open() -> Result<Self> {
        let all = interfaces(VID, PID);
        let find = |usage| {
            all.iter()
                .find(|i| i.usage_page == USAGE_PAGE && i.usage == usage)
                .ok_or_else(|| error("G923 (Xbox) HID++ collection not found"))
        };
        let (command, reply) = (find(USAGE_COMMAND)?, find(USAGE_REPLY)?);
        // Built one handle at a time so an early return drops (closes) what's open so far.
        let mut lights = RevLights {
            command: open(&command.path, false)?,
            reply: HANDLE::default(),
            reply_len: reply.input_len.max(LONG_LEN),
            event: HANDLE::default(),
            feature: 0,
        };
        lights.reply = open(&reply.path, true)?;
        lights.event = unsafe { CreateEventW(None, true, false, PCWSTR::null())? };
        // Root feature (index 0), fn0 getFeature(0x807A): the reply's first param is its index.
        let [hi, lo] = FEATURE_RPM.to_be_bytes();
        let index = lights.request(0, 0, &[hi, lo])?[0];
        if index == 0 {
            return Err(error("wheel has no rev-light feature (0x807A)"));
        }
        lights.feature = index;
        // fn2: the effect shown; 0 (none) refuses levels, so start the rev display (fn3, 2).
        if lights.request(index, 2, &[])?[0] == 0 {
            lights.send(index, 3, &[0x02])?;
        }
        lights.set(0)?;
        Ok(lights)
    }

    /// The feature's index in this wheel's feature table (varies by firmware).
    pub fn feature_index(&self) -> u8 {
        self.feature
    }

    /// Light `level` of `MAX_LEVEL` steps.
    pub fn set(&mut self, level: u8) -> Result<()> {
        let level = level.min(MAX_LEVEL);
        self.send(self.feature, 2, &[])?;
        self.send(self.feature, 6, &[0x00, 0x01, 0x00, MAX_LEVEL, 0x00, level])
    }

    fn send(&self, feature: u8, function: u8, params: &[u8]) -> Result<()> {
        let mut report = [0u8; LONG_LEN];
        report[..4].copy_from_slice(&[REPORT_LONG, DEVICE, feature, function << 4 | SW_ID]);
        report[4..4 + params.len()].copy_from_slice(params);
        let mut written = 0;
        unsafe { WriteFile(self.command, Some(&report), Some(&mut written), None) }
    }

    /// Sends a command and waits for its reply (matched by feature, function and our
    /// software ID); returns the reply's params. A HID++ error reply is an error.
    fn request(&self, feature: u8, function: u8, params: &[u8]) -> Result<Vec<u8>> {
        self.send(feature, function, params)?;
        let function_byte = function << 4 | SW_ID;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            let Some(buf) = self.read(left)? else { break };
            if buf.len() < 5 || buf[1] != DEVICE {
                continue;
            }
            // Error: `FF <feature> <function byte> <code>` after the device index.
            if buf[2] == 0xFF && buf[3] == feature && buf[4] == function_byte {
                return Err(error(&format!(
                    "HID++ error {:#04X} from feature {feature:#04X} fn{function}",
                    buf.get(5).copied().unwrap_or(0)
                )));
            }
            if buf[2] == feature && buf[3] == function_byte {
                return Ok(buf[4..].to_vec());
            }
        }
        Err(error("no reply from the wheel"))
    }

    /// One input report from the reply collection, or `None` on timeout.
    fn read(&self, timeout: Duration) -> Result<Option<Vec<u8>>> {
        let mut buf = vec![0u8; self.reply_len];
        let mut overlapped = OVERLAPPED {
            hEvent: self.event,
            ..Default::default()
        };
        unsafe {
            let _ = ReadFile(self.reply, Some(&mut buf), None, Some(&mut overlapped));
            if WaitForSingleObject(self.event, timeout.as_millis() as u32) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.reply, Some(&overlapped));
                let mut n = 0;
                let _ = GetOverlappedResult(self.reply, &overlapped, &mut n, true);
                return Ok(None);
            }
            let mut n = 0;
            GetOverlappedResult(self.reply, &overlapped, &mut n, false)?;
            buf.truncate(n as usize);
        }
        Ok(Some(buf))
    }
}

impl Drop for RevLights {
    fn drop(&mut self) {
        // Feature 0 is the root: `open` failed before finding 0x807A, so nothing was lit.
        if self.feature != 0 {
            let _ = self.set(0);
        }
        for handle in [self.command, self.reply, self.event] {
            if !handle.is_invalid() {
                unsafe {
                    let _ = CloseHandle(handle);
                }
            }
        }
    }
}

/// Rev-light level for an RPM fraction (0 at idle, 1 at max): dark below `start`, filling to
/// `MAX_LEVEL` at `full`; from `full` up the caller blinks it.
pub fn level(rpm_fraction: f32, start: f32, full: f32) -> u8 {
    let t = ((rpm_fraction - start) / (full - start)).clamp(0.0, 1.0);
    if rpm_fraction < start || t.is_nan() {
        0
    } else {
        (1.0 + t * (MAX_LEVEL - 1) as f32).round() as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_fills_between_start_and_full() {
        assert_eq!(level(0.5, 0.65, 0.93), 0);
        assert_eq!(level(0.65, 0.65, 0.93), 1);
        assert_eq!(level(0.93, 0.65, 0.93), MAX_LEVEL);
        assert_eq!(level(1.0, 0.65, 0.93), MAX_LEVEL);
        assert_eq!(level(f32::NAN, 0.65, 0.93), 0);
    }
}
