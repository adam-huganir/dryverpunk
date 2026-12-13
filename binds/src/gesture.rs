//! Bind kinds: what each action's [`Trigger`] reads as held this tick, from its input's
//! presses over time. [`Capture`] does the other side: it reads the kind from the gesture made
//! while a row listens.
//!
//! An input's presses are sorted by layer and kind:
//! - **Layer:** a press is in the modifier's layer when the modifier (the `modifier` passed to [`Gestures::update`]) is
//!   held as it goes down and some `Mod +` trigger uses the input; otherwise it's plain, so
//!   the pedals and buttons with no `Mod +` trigger act as usual while the modifier is held.
//!   Letting go of the modifier during a press doesn't change it.
//! - **Hold** triggers are held from the hold time ([`Timing::hold`]) until release.
//! - **Double** triggers pulse on a second press within the double-tap window
//!   ([`Timing::double_tap`]) of the first press; that press does nothing else.
//! - **Press** triggers are held while the input is, with no delay, unless the input also has
//!   a Hold or Double trigger in its layer, or is the modifier itself. Then they're a tap: a
//!   pulse on a release shorter than the hold time, and for the modifier only if nothing was
//!   pressed in its layer meanwhile.
//! - **With a Double, the single tap waits** as a keyboard's tap dance does: until the window
//!   has passed since the first press, or until another action's input (or the modifier) is
//!   pressed, whichever is first. Only a press counts, and only of an input some action uses,
//!   so a pedal, a shifter gate or a button already held never cuts the wait short. Still down
//!   when the wait ends, with no Hold trigger in its layer, the single tap is held until the
//!   input is released instead of pulsing.
//!
//! A pulse lasts [`TAP_PULSE`], long enough for a game polling once a frame (or XInput) to see
//! it, and for an action to see one press and one release.

use std::time::{Duration, Instant};

use crate::bind::{Bind, Kind, Trigger};

/// How long a tap or a double tap holds its trigger.
pub const TAP_PULSE: Duration = Duration::from_millis(100);

/// The settings' times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// A press held this long is a hold.
    pub hold: Duration,
    /// A second press this soon after the first is a double tap.
    pub double_tap: Duration,
}

/// The triggers of one input in one layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Layer {
    any: bool,
    hold: bool,
    double: bool,
}

/// One press of an input.
#[derive(Clone, Copy, Debug)]
struct Press {
    at: Instant,
    modded: bool,
    /// Past the hold time, with a Hold trigger in its layer.
    held: bool,
    /// The second press of a double tap.
    second: bool,
    /// The wait for a second press ended with this press still down: its Press trigger is held
    /// until release.
    single: bool,
}

/// An input's state.
#[derive(Clone, Debug)]
struct Track {
    input: Bind,
    /// Its triggers, plain and in the modifier's layer.
    layers: [Layer; 2],
    press: Option<Press>,
    /// A tap released while a Double waits for its second press: when it was pressed, and its
    /// layer.
    pending: Option<(Instant, bool)>,
    /// The tap and double-tap pulses: since when, and their layer.
    tap: Option<(Instant, bool)>,
    double: Option<(Instant, bool)>,
}

impl Track {
    fn new(input: Bind) -> Self {
        Track {
            input,
            layers: [Layer::default(); 2],
            press: None,
            pending: None,
            tap: None,
            double: None,
        }
    }

    fn layer(&self, modded: bool) -> Layer {
        self.layers[usize::from(modded)]
    }
}

/// The inputs of every action's trigger, and their presses.
#[derive(Default)]
pub struct Gestures {
    tracks: Vec<Track>,
    modifier: Bind,
    modifier_down: bool,
    /// Something was pressed in the modifier's layer since the modifier went down.
    modifier_used: bool,
    now: Option<Instant>,
}

fn pulsing(pulse: Option<(Instant, bool)>, now: Instant, modded: bool) -> bool {
    pulse.is_some_and(|(at, m)| m == modded && now.saturating_duration_since(at) < TAP_PULSE)
}

impl Gestures {
    /// Advance to `now`: `triggers` are every action's, `modifier` the modifier's input, and
    /// `held` whether an input is down (with any gates of the application's applied).
    pub fn update(
        &mut self,
        triggers: impl IntoIterator<Item = Trigger>,
        modifier: Bind,
        held: impl Fn(Bind) -> bool,
        now: Instant,
        timing: Timing,
    ) {
        self.now = Some(now);
        let mut tracks: Vec<Track> = Vec::new();
        for t in triggers {
            if matches!(t.input, Bind::Unset | Bind::Default) {
                continue;
            }
            let i = match tracks.iter().position(|k| k.input == t.input) {
                Some(i) => i,
                None => {
                    let old = self.tracks.iter().position(|k| k.input == t.input);
                    let mut track =
                        old.map_or_else(|| Track::new(t.input), |i| self.tracks.swap_remove(i));
                    track.layers = [Layer::default(); 2];
                    tracks.push(track);
                    tracks.len() - 1
                }
            };
            let layer = &mut tracks[i].layers[usize::from(t.modded)];
            layer.any = true;
            layer.hold |= t.kind == Kind::Hold;
            layer.double |= t.kind == Kind::Double;
        }
        self.tracks = tracks;
        if self.modifier != modifier {
            self.modifier = modifier;
            self.modifier_down = false;
        }
        let modifier_set = !matches!(modifier, Bind::Unset | Bind::Default);
        let modifier_down = modifier_set && held(modifier);
        let modifier_rose = modifier_down && !self.modifier_down;
        if modifier_rose {
            self.modifier_used = false;
        }
        self.modifier_down = modifier_down;
        // The inputs going down this tick: each ends the other inputs' waits for a double tap.
        let mut rising: Vec<Bind> = self
            .tracks
            .iter()
            .filter(|k| k.press.is_none() && held(k.input))
            .map(|k| k.input)
            .collect();
        if modifier_rose {
            rising.push(modifier);
        }

        for track in &mut self.tracks {
            let is_modifier = modifier_set && track.input == modifier;
            let interrupted = rising.iter().any(|&b| b != track.input);
            // A tap waiting for a second press that didn't come, or that another press ended.
            if let Some((at, modded)) = track.pending
                && (interrupted || now.saturating_duration_since(at) > timing.double_tap)
            {
                track.pending = None;
                track.tap = Some((now, modded));
            }
            let down = held(track.input);
            match (track.press, down) {
                (None, true) => {
                    let modded = modifier_down && !is_modifier && track.layer(true).any;
                    if modded {
                        self.modifier_used = true;
                    }
                    let second = match track.pending {
                        Some((at, m))
                            if m == modded
                                && track.layer(modded).double
                                && now.saturating_duration_since(at) <= timing.double_tap =>
                        {
                            track.pending = None;
                            track.double = Some((now, modded));
                            true
                        }
                        _ => false,
                    };
                    track.press = Some(Press {
                        at: now,
                        modded,
                        held: false,
                        second,
                        single: false,
                    });
                }
                (Some(mut press), true) => {
                    let layer = track.layer(press.modded);
                    let since = now.saturating_duration_since(press.at);
                    if !press.second && layer.hold && since >= timing.hold {
                        press.held = true;
                    }
                    if !press.second
                        && layer.double
                        && !layer.hold
                        && (interrupted || since > timing.double_tap)
                    {
                        press.single = true;
                    }
                    track.press = Some(press);
                }
                (Some(press), false) => {
                    track.press = None;
                    let layer = track.layer(press.modded);
                    let tap = layer.hold || layer.double || (is_modifier && !press.modded);
                    let used = is_modifier && self.modifier_used;
                    if tap && !press.second && !press.held && !press.single && !used {
                        let waiting = now.saturating_duration_since(press.at) <= timing.double_tap;
                        if layer.double && waiting {
                            track.pending = Some((press.at, press.modded));
                        } else {
                            track.tap = Some((now, press.modded));
                        }
                    }
                }
                (None, false) => {}
            }
        }
    }

    /// Whether `trigger` is held this tick.
    pub fn held(&self, trigger: Trigger) -> bool {
        let Some(now) = self.now else {
            return false;
        };
        let Some(track) = self.tracks.iter().find(|k| k.input == trigger.input) else {
            return false;
        };
        let modded = trigger.modded;
        let in_layer = track.press.filter(|p| p.modded == modded);
        match trigger.kind {
            Kind::Hold => in_layer.is_some_and(|p| p.held),
            Kind::Double => pulsing(track.double, now, modded),
            Kind::Press => {
                let layer = track.layer(modded);
                let is_modifier = !modded
                    && !matches!(self.modifier, Bind::Unset | Bind::Default)
                    && track.input == self.modifier;
                if layer.hold || layer.double || is_modifier {
                    pulsing(track.tap, now, modded) || in_layer.is_some_and(|p| p.single)
                } else {
                    in_layer.is_some()
                }
            }
        }
    }
}

/// A row that binds gestures, listening: the input pressed becomes a candidate, and how it's
/// pressed decides the kind. Held past the hold time it's a Hold; pressed again within the
/// double-tap window of the first press it's a Double; released, once that window has passed,
/// it's plain. An input
/// pressed while the modifier is held is in its layer; the modifier pressed and let go alone
/// binds the modifier's own input.
#[derive(Default)]
pub struct Capture {
    candidate: Option<Candidate>,
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    /// As the listener names it (the main device by its IDs).
    input: Bind,
    modded: bool,
    is_modifier: bool,
    down_at: Instant,
    released_at: Option<Instant>,
}

impl Capture {
    /// One tick while a gesture row listens. `pressed` is the input that just went down
    /// ([`crate::Listener::update`]), `local` resolves an input as it's read (the main
    /// device's IDs to [`crate::Source::Primary`]), `held` reads a resolved input, and
    /// `modifier` is the modifier as it's read. Returns the trigger once the gesture is done.
    pub fn update(
        &mut self,
        pressed: Option<Bind>,
        local: impl Fn(Bind) -> Bind,
        held: impl Fn(Bind) -> bool,
        modifier: Bind,
        now: Instant,
        timing: Timing,
    ) -> Option<Trigger> {
        let modifier_set = !matches!(modifier, Bind::Unset | Bind::Default);
        if let Some(input) = pressed {
            if let Some(c) = self.candidate
                && c.input == input
                && c.released_at.is_some()
                && now.saturating_duration_since(c.down_at) <= timing.double_tap
            {
                self.candidate = None;
                return Some(Trigger {
                    input,
                    kind: Kind::Double,
                    modded: c.modded,
                });
            }
            let is_modifier = modifier_set && local(input) == modifier;
            self.candidate = Some(Candidate {
                input,
                modded: !is_modifier && modifier_set && held(modifier),
                is_modifier,
                down_at: now,
                released_at: None,
            });
            return None;
        }
        let mut c = self.candidate?;
        let trigger = |kind| Trigger {
            input: c.input,
            kind,
            modded: c.modded,
        };
        match c.released_at {
            None if held(local(c.input)) => {
                // The modifier is let go before it's anything: it may be the modifier.
                if !c.is_modifier && now.saturating_duration_since(c.down_at) >= timing.hold {
                    self.candidate = None;
                    return Some(trigger(Kind::Hold));
                }
            }
            None => {
                c.released_at = Some(now);
                self.candidate = Some(c);
            }
            Some(_) if now.saturating_duration_since(c.down_at) > timing.double_tap => {
                self.candidate = None;
                return Some(trigger(Kind::Press));
            }
            Some(_) => {}
        }
        None
    }

    /// The row stopped listening.
    pub fn reset(&mut self) {
        self.candidate = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bind::{Input, Source};

    const TIMING: Timing = Timing {
        hold: Duration::from_millis(400),
        double_tap: Duration::from_millis(250),
    };

    fn button(n: usize) -> Bind {
        Bind::Button(Source::Primary, Input::Button(n))
    }

    fn t(input: Bind, kind: Kind, modded: bool) -> Trigger {
        Trigger {
            input,
            kind,
            modded,
        }
    }

    /// Gestures run tick by tick, 10 ms a tick.
    struct Rig {
        g: Gestures,
        start: Instant,
        tick: u32,
        triggers: Vec<Trigger>,
        modifier: Bind,
    }

    impl Rig {
        fn new(triggers: &[Trigger], modifier: Bind) -> Self {
            Rig {
                g: Gestures::default(),
                start: Instant::now(),
                tick: 0,
                triggers: triggers.to_vec(),
                modifier,
            }
        }

        /// `ms` milliseconds with `down` held, 10 ms a tick: the ticks each of `watch` was
        /// held, and whether it went down (once per rising edge).
        fn run(&mut self, down: &[usize], ms: u32, watch: Trigger) -> (u32, u32) {
            let (mut ticks, mut edges, mut was) = (0, 0, false);
            for _ in 0..ms / 10 {
                self.tick += 1;
                let now = self.start + Duration::from_millis(u64::from(self.tick) * 10);
                self.g.update(
                    self.triggers.iter().copied(),
                    self.modifier,
                    |b| down.iter().any(|&n| button(n) == b),
                    now,
                    TIMING,
                );
                let h = self.g.held(watch);
                ticks += u32::from(h);
                edges += u32::from(h && !was);
                was = h;
            }
            (ticks, edges)
        }
    }

    #[test]
    fn a_plain_press_acts_at_once() {
        let x = t(button(2), Kind::Press, false);
        let mut r = Rig::new(&[x], Bind::Unset);
        assert_eq!(r.run(&[2], 50, x), (5, 1));
        assert_eq!(r.run(&[], 50, x), (0, 0));
    }

    #[test]
    fn tap_and_hold_share_an_input() {
        let tap = t(button(10), Kind::Press, false);
        let hold = t(button(10), Kind::Hold, false);
        let mut r = Rig::new(&[tap, hold], Bind::Unset);
        // A short press: nothing while down, one pulse after.
        assert_eq!(r.run(&[10], 100, tap), (0, 0));
        assert_eq!(r.run(&[], 300, tap), (10, 1));
        // A long one: the hold from 400 ms to the release, and no tap.
        assert_eq!(r.run(&[10], 600, hold), (20, 1));
        assert_eq!(r.run(&[], 300, tap), (0, 0));
    }

    #[test]
    fn a_double_tap_waits_out_the_window() {
        let tap = t(button(3), Kind::Press, false);
        let double = t(button(3), Kind::Double, false);
        let mut r = Rig::new(&[tap, double], Bind::Unset);
        // One tap: the pulse once the window has passed since the press.
        r.run(&[3], 50, tap);
        assert_eq!(r.run(&[], 150, tap), (0, 0));
        assert_eq!(r.run(&[], 200, tap), (10, 1));
        // Two quick taps: the double on the second press, and no tap.
        r.run(&[3], 50, tap);
        r.run(&[], 100, tap);
        assert_eq!(r.run(&[3], 50, double), (5, 1));
        assert_eq!(r.run(&[], 400, tap), (0, 0));
        // A second press after the window starts over.
        r.run(&[3], 50, tap);
        r.run(&[], 400, tap);
        assert_eq!(r.run(&[3], 50, double), (0, 0));
    }

    #[test]
    fn another_press_ends_the_wait_but_a_held_input_does_not() {
        let tap = t(button(3), Kind::Press, false);
        let double = t(button(3), Kind::Double, false);
        let other = t(button(4), Kind::Press, false);
        let mut r = Rig::new(&[tap, double, other], Bind::Unset);
        // 4 pressed while 3 waits: 3's tap at once.
        r.run(&[3], 50, tap);
        assert_eq!(r.run(&[], 50, tap), (0, 0));
        assert_eq!(r.run(&[4], 50, tap), (5, 1));
        r.run(&[], 400, tap);
        // 4 held all along: 3 waits out the window.
        r.run(&[4], 50, tap);
        r.run(&[3, 4], 50, tap);
        assert_eq!(r.run(&[4], 150, tap), (0, 0));
        assert_eq!(r.run(&[4], 200, tap), (10, 1));
    }

    #[test]
    fn a_single_tap_still_down_is_held() {
        let tap = t(button(3), Kind::Press, false);
        let double = t(button(3), Kind::Double, false);
        let mut r = Rig::new(&[tap, double], Bind::Unset);
        // Held past the window: the single tap from then until release, and no pulse after.
        assert_eq!(r.run(&[3], 400, tap), (14, 1));
        assert_eq!(r.run(&[], 300, tap), (0, 0));
        // With a Hold beside it, the hold time decides instead.
        let hold = t(button(5), Kind::Hold, false);
        let tap5 = t(button(5), Kind::Press, false);
        let double5 = t(button(5), Kind::Double, false);
        let mut r = Rig::new(&[tap5, double5, hold], Bind::Unset);
        assert_eq!(r.run(&[5], 300, tap5), (0, 0));
        assert_eq!(r.run(&[], 200, tap5), (10, 1));
    }

    #[test]
    fn the_modifier_gives_a_second_layer() {
        let modifier = button(18);
        let plain = t(button(20), Kind::Press, false);
        let modded = t(button(20), Kind::Press, true);
        let own = t(modifier, Kind::Press, false);
        let throttle = t(button(5), Kind::Press, false);
        let mut r = Rig::new(&[plain, modded, own, throttle], modifier);
        // Held modifier: 20 is in its layer, 5 (no Mod + trigger) acts as usual.
        r.run(&[18], 50, own);
        assert_eq!(r.run(&[18, 20], 50, modded), (5, 1));
        assert_eq!(r.run(&[18, 20, 5], 50, throttle), (5, 1));
        // Letting go of the modifier during the press doesn't switch it.
        assert_eq!(r.run(&[20], 50, plain), (0, 0));
        // The modifier was used: no tap of its own.
        assert_eq!(r.run(&[], 200, own), (0, 0));
        // Alone, it taps.
        r.run(&[18], 50, own);
        assert_eq!(r.run(&[], 200, own), (10, 1));
        // And 20 alone is plain again.
        assert_eq!(r.run(&[20], 50, plain), (5, 1));
    }

    #[test]
    fn capture_reads_the_gesture() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let local = |b: Bind| b;
        let modifier = button(18);
        let run = |c: &mut Capture, ms: u64, pressed: Option<Bind>, held: &[usize]| {
            c.update(
                pressed,
                local,
                |b| held.iter().any(|&n| button(n) == b),
                modifier,
                at(ms),
                TIMING,
            )
        };
        // One short press: plain, once the window has passed.
        let mut c = Capture::default();
        assert_eq!(run(&mut c, 0, Some(button(3)), &[3]), None);
        assert_eq!(run(&mut c, 100, None, &[]), None);
        assert_eq!(run(&mut c, 200, None, &[]), None);
        assert_eq!(
            run(&mut c, 300, None, &[]),
            Some(t(button(3), Kind::Press, false))
        );
        // Held: Hold.
        assert_eq!(run(&mut c, 1000, Some(button(3)), &[3]), None);
        assert_eq!(
            run(&mut c, 1400, None, &[3]),
            Some(t(button(3), Kind::Hold, false))
        );
        // Twice: Double.
        run(&mut c, 2000, Some(button(3)), &[3]);
        run(&mut c, 2050, None, &[]);
        assert_eq!(
            run(&mut c, 2150, Some(button(3)), &[3]),
            Some(t(button(3), Kind::Double, false))
        );
        // With the modifier held: its layer.
        let mut c = Capture::default();
        run(&mut c, 0, Some(modifier), &[18]);
        run(&mut c, 50, Some(button(20)), &[18, 20]);
        run(&mut c, 100, None, &[18]);
        assert_eq!(
            run(&mut c, 400, None, &[]),
            Some(t(button(20), Kind::Press, true))
        );
        // The modifier alone, held long: its own input, plain.
        let mut c = Capture::default();
        run(&mut c, 0, Some(modifier), &[18]);
        assert_eq!(run(&mut c, 900, None, &[18]), None);
        run(&mut c, 950, None, &[]);
        assert_eq!(
            run(&mut c, 1300, None, &[]),
            Some(t(modifier, Kind::Press, false))
        );
    }
}
