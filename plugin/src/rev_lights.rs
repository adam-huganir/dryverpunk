//! Rev lights (docs/hardware/g923.md#rev-lights): the G923 (Xbox) LEDs follow the engine RPM.
//! The tick only stores the wanted level; a thread owns the HID handles and does the writes,
//! so a slow or stuck write can't stall the game. Writes are paced (`MIN_GAP`) because the
//! wheel's HID++ command processor also serves the force feedback, and a level is re-sent
//! every `KEEPALIVE` since an unrefreshed level eventually reverts. With the setting off the
//! thread darkens the strip once, closes the device and stays quiet until it's back on.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Once;
use std::thread;
use std::time::{Duration, Instant};

use dryverpunk_core::leds::{self, RevLights, MAX_LEVEL};
use red4ext_rs::log::{info, warn};

use crate::Dryverpunk;
use red4ext_rs::PluginOps;

/// RPM fraction (0 idle, 1 max) where the first light comes on, and where all are lit; at
/// and over the second they blink. 0.93 is the limiter shudder's start (ffb.rs).
const START: f32 = 0.6;
const FULL: f32 = 0.93;
/// The wanted level: 0..=MAX_LEVEL, or `BLINK`.
const BLINK: u8 = u8::MAX;
static WANTED: AtomicU8 = AtomicU8::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
const MIN_GAP: Duration = Duration::from_millis(50);
const KEEPALIVE: Duration = Duration::from_secs(1);
const BLINK_HALF: Duration = Duration::from_millis(100);
const RETRY: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(10);

static START_THREAD: Once = Once::new();

/// Called every tick: `rpm_fraction` while driving with the engine running, `None` for dark.
/// With the setting off the lights go dark and the device is released (or never opened).
pub fn update(enabled: bool, rpm_fraction: Option<f32>) {
    let wanted = match rpm_fraction {
        Some(r) if enabled && r >= FULL => BLINK,
        Some(r) if enabled => leds::level(r, START, FULL),
        _ => 0,
    };
    WANTED.store(wanted, Ordering::Relaxed);
    ENABLED.store(enabled, Ordering::Relaxed);
    if enabled {
        START_THREAD.call_once(|| {
            thread::spawn(run);
        });
    }
}

/// Dark and released, at shutdown (the thread does it within a few ms if it gets the chance).
pub fn off() {
    WANTED.store(0, Ordering::Relaxed);
    ENABLED.store(false, Ordering::Relaxed);
}

fn run() {
    let mut lights: Option<RevLights> = None;
    let mut last_try: Option<Instant> = None;
    let mut warned = false;
    let mut sent: Option<(u8, Instant)> = None;
    let started = Instant::now();
    loop {
        thread::sleep(POLL);
        if !ENABLED.load(Ordering::Relaxed) {
            // Dropping sends a last 0 and closes the handles, leaving the wheel to G HUB.
            lights = None;
            sent = None;
            continue;
        }
        let wanted = WANTED.load(Ordering::Relaxed);
        if lights.is_none() {
            // Nothing to show: don't open the device yet.
            if wanted == 0 && sent.is_none() {
                continue;
            }
            if last_try.is_some_and(|t| t.elapsed() < RETRY) {
                continue;
            }
            last_try = Some(Instant::now());
            match RevLights::open() {
                Ok(l) => {
                    info!(
                        Dryverpunk::env(),
                        "rev lights opened (HID++ 0x807A at index {:#04X})",
                        l.feature_index()
                    );
                    lights = Some(l);
                    sent = None;
                    warned = false;
                }
                Err(e) => {
                    if !warned {
                        warn!(Dryverpunk::env(), "rev lights unavailable: {e}");
                        warned = true;
                    }
                    continue;
                }
            }
        }
        let level = if wanted == BLINK {
            let half = (started.elapsed().as_millis() / BLINK_HALF.as_millis()) % 2;
            if half == 0 {
                MAX_LEVEL
            } else {
                0
            }
        } else {
            wanted
        };
        let due = match sent {
            None => true,
            Some((last, at)) => {
                at.elapsed() >= MIN_GAP && (last != level || at.elapsed() >= KEEPALIVE)
            }
        };
        if !due {
            continue;
        }
        if let Some(l) = lights.as_mut() {
            match l.set(level) {
                Ok(()) => sent = Some((level, Instant::now())),
                Err(e) => {
                    warn!(Dryverpunk::env(), "rev lights write failed, reopening: {e}");
                    lights = None;
                    sent = None;
                }
            }
        }
    }
}
