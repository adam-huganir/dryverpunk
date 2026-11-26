//! Wheel buttons as game keys (testing aid): the accept button holds Space, the game's
//! default handbrake. Keys go through `SendInput` as hardware scan codes, so the game sees
//! them like real key presses and its own key bindings apply. A key has to be held for the
//! game to see it; a press and release in the same tick was missed (2026-11-25).
//!
//! Only while the game window is focused and the player is driving; the key is released as
//! soon as either stops, or when the plugin unloads.

use std::mem::size_of;

use dryverpunk_core::wheel::State;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, VIRTUAL_KEY,
};

/// G923 accept button (0-based, as `task probe` prints it; user-mapped 2026-11-25). The
/// paddles are 4 (up) and 5 (down), unused for now.
const HANDBRAKE_BUTTON: usize = 22;

/// Space, as a scan code.
const SPACE: u16 = 0x39;

fn send(scan: u16, down: bool) {
    let mut flags = KEYEVENTF_SCANCODE;
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: scan,
                dwFlags: KEYBD_EVENT_FLAGS(flags.0),
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

/// Whether we hold the handbrake key.
#[derive(Default)]
pub struct WheelKeys {
    handbrake: bool,
}

impl WheelKeys {
    /// Hold the handbrake key while the button is held and `active` (the game is focused
    /// and the player drives).
    pub fn update(&mut self, state: Option<&State>, active: bool) {
        let handbrake = active && state.is_some_and(|s| s.buttons[HANDBRAKE_BUTTON]);
        if handbrake != self.handbrake {
            send(SPACE, handbrake);
            self.handbrake = handbrake;
        }
    }

    /// Release the key if we hold it (plugin shutting down).
    pub fn release(&mut self) {
        self.update(None, false);
    }

    pub fn handbrake(&self) -> bool {
        self.handbrake
    }
}
