//! Buttons pressed between two game ticks. The wheel and the other devices are read a few times
//! a game frame on threads of their own (`device/mod.rs`, `devices.rs`), and some buttons are
//! only brief pulses (the G923's dial turns, one per click), which the latest state alone can
//! miss. A button read down since the last take counts as held at the take.

use dryverpunk_core::input::State;

/// The buttons read down since the last [`Latch::take`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Latch(u128);

impl Latch {
    /// Nothing latched.
    pub const ZERO: Latch = Latch(0);

    /// Note the buttons down in a state just read.
    pub fn add(&mut self, state: &State) {
        for (i, &down) in state.buttons.iter().enumerate() {
            if down {
                self.0 |= 1 << i;
            }
        }
    }

    /// Set every latched button down in `state` (the latest one read), and start again.
    pub fn take(&mut self, state: &mut State) {
        for (i, down) in state.buttons.iter_mut().enumerate() {
            *down |= self.0 & (1 << i) != 0;
        }
        self.0 = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(buttons: &[usize]) -> State {
        let mut state = State {
            axes: [0; 8],
            pov: u32::MAX,
            buttons: [false; 128],
        };
        for &b in buttons {
            state.buttons[b] = true;
        }
        state
    }

    #[test]
    fn a_pulse_between_takes_counts_once() {
        let mut latch = Latch::default();
        // The dial click: down for one read, up again before the game tick.
        latch.add(&with(&[20]));
        latch.add(&with(&[]));
        let mut state = with(&[]);
        latch.take(&mut state);
        assert!(state.buttons[20]);
        // Gone at the next tick.
        let mut state = with(&[]);
        latch.take(&mut state);
        assert!(!state.buttons[20]);
    }

    #[test]
    fn a_held_button_stays_held() {
        let mut latch = Latch::default();
        latch.add(&with(&[127]));
        let mut state = with(&[127]);
        latch.take(&mut state);
        assert!(state.buttons[127]);
        latch.add(&with(&[127]));
        let mut state = with(&[127]);
        latch.take(&mut state);
        assert!(state.buttons[127] && !state.buttons[0]);
    }
}
