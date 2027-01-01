//! Runs the sequencer and the wheel on their own thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dryverpunk_mixer::Force;
use windows::Win32::Foundation::HWND;

use crate::board::{Board, Rim};
use crate::rig::{Rig, RigError};
use crate::sequencer::Sequencer;

pub const TICK: Duration = Duration::from_millis(2);
/// A longer gap between ticks counts as this.
const LONGEST_TICK: Duration = Duration::from_millis(20);
/// Everything stops when the window hasn't drawn for this long.
const WINDOW_TIMEOUT: Duration = Duration::from_millis(500);

pub struct Player {
    shared: Arc<Mutex<Shared>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

pub struct Shared {
    pub sequencer: Sequencer,
    pub wheel_on: bool,
    /// Of the mixer's force, what the wheel gets.
    pub wheel_strength: f32,
    pub status: WheelStatus,
    pub window_drawn: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WheelStatus {
    Off,
    On { name: String },
    Stopped { reason: String },
}

impl Player {
    /// `window` is a top-level window of this process, as a number.
    pub fn start(board: Board, window: isize, wheel_strength: f32) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            sequencer: Sequencer::new(board),
            wheel_on: false,
            wheel_strength,
            status: WheelStatus::Off,
            window_drawn: Instant::now(),
        }));
        let running = Arc::new(AtomicBool::new(true));
        let thread = thread::spawn({
            let (shared, running) = (Arc::clone(&shared), Arc::clone(&running));
            move || run(&shared, &running, HWND(window as *mut _))
        });
        Self {
            shared,
            running,
            thread: Some(thread),
        }
    }

    pub fn shared(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join(); // it panicked: the wheel is released already
        }
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(shared: &Mutex<Shared>, running: &AtomicBool, window: HWND) {
    let mut rig: Option<Rig> = None;
    let mut last_tick = Instant::now();
    let mut next_tick = Instant::now();
    while running.load(Ordering::SeqCst) {
        let wheel_on = lock(shared).wheel_on;
        if !wheel_on {
            rig = None;
        } else if rig.is_none() {
            // Without the lock: opening takes a while.
            let opened = Rig::open(window);
            let mut shared = lock(shared);
            shared.sequencer.stop();
            match opened {
                Ok(opened) => {
                    shared.status = WheelStatus::On {
                        name: opened.name().to_owned(),
                    };
                    rig = Some(opened);
                }
                Err(error) => shared.stop_wheel(&error),
            }
            last_tick = Instant::now();
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).min(LONGEST_TICK);
        last_tick = now;
        let (force, rim) = lock(shared).tick(now, dt);
        if let Some(Err(error)) = rig.as_mut().map(|rig| rig.play(force, rim)) {
            let mut shared = lock(shared);
            shared.sequencer.stop();
            shared.stop_wheel(&error);
        }
        next_tick += TICK;
        match next_tick.checked_duration_since(Instant::now()) {
            Some(early) => thread::sleep(early),
            None => next_tick = Instant::now(), // late: don't catch up
        }
    }
}

impl Shared {
    /// The force for the wheel, `None` while nothing plays.
    fn tick(&mut self, now: Instant, dt: Duration) -> (Option<Force>, Rim) {
        if now.saturating_duration_since(self.window_drawn) > WINDOW_TIMEOUT {
            self.sequencer.stop();
        }
        let force = self.sequencer.tick(dt) * self.wheel_strength;
        let playing = !self.sequencer.is_silent();
        (playing.then_some(force), self.sequencer.board().rim)
    }

    fn stop_wheel(&mut self, error: &RigError) {
        self.wheel_on = false;
        self.status = WheelStatus::Stopped {
            reason: error.to_string(),
        };
    }
}
