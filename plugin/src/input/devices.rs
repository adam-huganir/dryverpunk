//! The game controllers binds read besides the wheel (`bind.rs`): separate pedals, a handbrake
//! lever, a shifter or a button box, each opened non-exclusively (`InputDevice`, so SimHub and
//! others can still read it) once a bind names it by its VID and PID, and closed once no bind
//! does. While a bind's row listens, every attached controller is opened too, so whichever one
//! the player presses can be taken. A device the wheel thread may take
//! (`DeviceInfo::wheel_candidate`) is never opened here.
//!
//! Listing the controllers (DirectInput's `EnumDevices`) can take seconds with some USB devices
//! attached, so the devices are found, opened and read on a thread of their own, and the game
//! tick only takes their latest states ([`Devices::update`]). A missing device is looked for
//! again every few seconds, with one listing for all of them.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::Dryverpunk;
use crate::log::{error, info, warn};
use dryverpunk_core::directinput::{DeviceInfo, InputDevice, list_devices};
use dryverpunk_core::input::State;
use red4ext_rs::{PluginOps, SdkEnv};
use windows::Win32::Foundation::HWND;

use super::bind::DeviceId;
use super::latch::Latch;

/// How often a missing device is looked for.
const SEARCH_EVERY: Duration = Duration::from_secs(5);
/// How often the open devices are read: a few times a game frame.
const POLL_EVERY: Duration = Duration::from_millis(4);
/// How often the thread checks for work with no device open.
const IDLE_EVERY: Duration = Duration::from_millis(50);
/// How long [`stop`] waits for the thread to close its devices.
const STOP_WAIT: Duration = Duration::from_millis(500);

/// What the game tick asks for, and what the thread read.
#[derive(Default)]
struct Shared {
    wanted: Vec<DeviceId>,
    listening: bool,
    wheel: Option<DeviceId>,
    states: Vec<(DeviceId, State)>,
    /// Each open device's buttons read down since the game tick last took the states.
    latched: Vec<(DeviceId, Latch)>,
    /// The open devices, and while listening the listed ones.
    infos: Vec<DeviceInfo>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
/// The thread should keep running.
static RUN: AtomicBool = AtomicBool::new(false);
/// The thread is running (it clears this once its devices are closed).
static ALIVE: AtomicBool = AtomicBool::new(false);

fn with_shared<T>(f: impl FnOnce(&mut Shared) -> T) -> T {
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    f(shared.get_or_insert_with(Shared::default))
}

/// The game tick's side: what it asked for and the latest states the thread read.
#[derive(Default)]
pub struct Devices {
    states: Vec<(DeviceId, State)>,
    infos: Vec<DeviceInfo>,
}

impl Devices {
    /// Ask for the devices in `wanted` (and with `listening`, every attached controller) that
    /// aren't the wheel, and take the states read since the last tick. Starts the thread once
    /// the game's window is known.
    pub fn update(
        &mut self,
        window: Option<HWND>,
        wanted: &[DeviceId],
        listening: bool,
        wheel: Option<DeviceId>,
    ) {
        if let Some(window) = window
            && (listening || !wanted.is_empty())
        {
            start(window);
        }
        with_shared(|s| {
            s.wanted.clear();
            s.wanted.extend_from_slice(wanted);
            s.listening = listening;
            s.wheel = wheel;
            self.states.clone_from(&s.states);
            // A brief pulse between two ticks still counts (`latch.rs`).
            for (id, state) in &mut self.states {
                if let Some((_, latch)) = s.latched.iter_mut().find(|(l, _)| l == id) {
                    latch.take(state);
                }
            }
            self.infos.clone_from(&s.infos);
        });
    }

    /// The devices read, with their states.
    pub fn states(&self) -> &[(DeviceId, State)] {
        &self.states
    }

    fn info(&self, id: DeviceId) -> Option<&DeviceInfo> {
        self.infos.iter().find(|d| DeviceId::of(d) == id)
    }

    /// A device's name, if it's open or was listed.
    pub fn name(&self, id: DeviceId) -> Option<String> {
        self.info(id).map(|d| d.name.clone())
    }

    /// The devices `wanted` names that are open, for recordings.
    pub fn infos(&self, wanted: &[DeviceId]) -> Vec<&DeviceInfo> {
        wanted
            .iter()
            .filter(|id| self.states.iter().any(|(d, _)| d == *id))
            .filter_map(|&id| self.info(id))
            .collect()
    }

    /// One line for the overlay: each device `wanted` names, found or not.
    pub fn text(&self, wanted: &[DeviceId]) -> String {
        if wanted.is_empty() {
            return "none".into();
        }
        wanted
            .iter()
            .map(|&id| match self.name(id) {
                Some(name) if self.states.iter().any(|(d, _)| *d == id) => format!("{name} ({id})"),
                _ => format!("{id} searching"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Start the thread for the game's `window`, unless it's running.
fn start(window: HWND) {
    if ALIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    RUN.store(true, Ordering::SeqCst);
    // HWND isn't Send; the handle is only a number.
    let handle = window.0 as isize;
    let spawned = thread::Builder::new()
        .name("dryverpunk devices".into())
        .spawn(move || {
            run(HWND(handle as *mut _));
            ALIVE.store(false, Ordering::SeqCst);
        });
    if let Err(e) = spawned {
        ALIVE.store(false, Ordering::SeqCst);
        error!(Dryverpunk::env(), "could not start the devices thread: {e}");
    }
}

/// Stop the thread and wait (up to [`STOP_WAIT`]) for it to close its devices.
pub fn stop() {
    RUN.store(false, Ordering::SeqCst);
    let deadline = Instant::now() + STOP_WAIT;
    while ALIVE.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Log every attached game controller with its VID and PID.
fn log_controllers(env: &SdkEnv, devices: &[DeviceInfo]) {
    for d in devices {
        info!(
            env,
            "game controller: {} ({:04X}:{:04X}), type 0x{:02X}{}",
            d.name,
            d.vid,
            d.pid,
            d.dev_type,
            if d.force_feedback {
                ", force feedback"
            } else {
                ""
            }
        );
    }
}

fn run(window: HWND) {
    let env = Dryverpunk::env();
    let mut open: Vec<(DeviceId, InputDevice)> = Vec::new();
    // While listening: the controllers attached when it started.
    let mut listed: Option<Vec<DeviceInfo>> = None;
    let mut last_search: Option<Instant> = None;
    // Logged once each per load: the controller list, and each device that won't open.
    let mut logged_list = false;
    let mut failed: Vec<DeviceId> = Vec::new();

    while RUN.load(Ordering::SeqCst) {
        let (wanted, listening, wheel) = with_shared(|s| (s.wanted.clone(), s.listening, s.wheel));
        let mut search = None;
        if !listening {
            listed = None;
        } else if listed.is_none() {
            let found = list_devices().unwrap_or_default();
            last_search = Some(Instant::now());
            listed = Some(found.clone());
            search = Some(found);
        }
        let mut want: Vec<DeviceId> = Vec::new();
        let listed_ids = listed.iter().flatten().map(DeviceId::of);
        for id in wanted.iter().copied().chain(listed_ids) {
            if Some(id) != wheel && !want.contains(&id) {
                want.push(id);
            }
        }
        open.retain(|(id, _)| want.contains(id));
        let missing: Vec<DeviceId> = want
            .iter()
            .copied()
            .filter(|id| !open.iter().any(|(o, _)| o == id))
            .collect();
        if !missing.is_empty()
            && search.is_none()
            && last_search.is_none_or(|t| t.elapsed() >= SEARCH_EVERY)
        {
            last_search = Some(Instant::now());
            search = Some(list_devices().unwrap_or_default());
        }
        if let Some(found) = &search {
            if !logged_list {
                logged_list = true;
                log_controllers(env, found);
            }
            for id in &missing {
                // The wheel is the device thread's alone (`device/mod.rs`), even before it's
                // open: its binds read the wheel's state.
                let Some(info) = found
                    .iter()
                    .find(|d| DeviceId::of(d) == *id && !d.wheel_candidate())
                else {
                    continue;
                };
                match InputDevice::open(window, info) {
                    Ok(device) => {
                        info!(env, "opened controller {} ({id})", info.name);
                        failed.retain(|f| f != id);
                        open.push((*id, device));
                    }
                    Err(e) if !failed.contains(id) => {
                        failed.push(*id);
                        warn!(env, "could not open controller {} ({id}): {e}", info.name);
                    }
                    Err(_) => {}
                }
            }
        }
        let mut states = Vec::with_capacity(open.len());
        open.retain_mut(|(id, device)| match device.poll() {
            Ok(state) => {
                states.push((*id, state));
                true
            }
            Err(e) => {
                warn!(
                    env,
                    "controller {id} poll failed: {e}; looking for it again"
                );
                false
            }
        });
        let mut infos: Vec<DeviceInfo> = open.iter().map(|(_, d)| d.info().clone()).collect();
        for d in listed.iter().flatten() {
            if !infos.iter().any(|i| DeviceId::of(i) == DeviceId::of(d)) {
                infos.push(d.clone());
            }
        }
        let busy = !open.is_empty();
        with_shared(|s| {
            s.latched
                .retain(|(id, _)| states.iter().any(|(d, _)| d == id));
            for (id, state) in &states {
                match s.latched.iter_mut().find(|(l, _)| l == id) {
                    Some((_, latch)) => latch.add(state),
                    None => {
                        let mut latch = Latch::default();
                        latch.add(state);
                        s.latched.push((*id, latch));
                    }
                }
            }
            s.states = states;
            s.infos = infos;
        });
        thread::sleep(if busy { POLL_EVERY } else { IDLE_EVERY });
    }
}
