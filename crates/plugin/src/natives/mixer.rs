//! The mixer window's strips (CET, debug builds only). They last until the game closes.

use std::fmt::Write;
use std::ops::RangeInclusive;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use dryverpunk_core::ffb::{Shaper, Sound};

/// Of the wave tracks. The wheel resonates above it.
const PITCH_RANGE_HZ: RangeInclusive<f32> = 1.0..=60.0;

static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Mutex::default);

#[derive(Clone, Copy)]
struct Desk {
    /// In track order.
    strips: [Strip; Sound::ALL.len()],
    master_peak: f32,
}

#[derive(Clone, Copy)]
struct Strip {
    sound: Sound,
    volume: f32,
    /// `None` where it can't be set.
    hz: Option<f32>,
    muted: bool,
    solo: bool,
    /// Before the master gain.
    peak: f32,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            strips: Sound::ALL.map(Strip::from),
            master_peak: 0.0,
        }
    }
}

impl From<Sound> for Strip {
    fn from(sound: Sound) -> Self {
        Self {
            sound,
            volume: sound.track().volume,
            hz: sound.fixed_hz(),
            muted: false,
            solo: false,
            peak: 0.0,
        }
    }
}

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// On the device thread: plays the strips as set, and reads their meters.
pub fn follow(shaper: &mut Shaper) {
    let mut desk = desk();
    for strip in &mut desk.strips {
        if let Some(hz) = strip.hz {
            shaper.set_hz(strip.sound, hz);
        }
        let channel = shaper.channel_mut(strip.sound);
        channel.track.volume = strip.volume;
        channel.muted = strip.muted;
        channel.solo = strip.solo;
        strip.peak = channel.level().peak;
    }
    desk.master_peak = shaper.master().peak;
}

/// `Dryverpunk_Mixer() -> String`: the master's peak, then a line per track: name, default
/// volume, volume, default pitch, pitch (both empty where it can't be set), muted, solo and peak,
/// separated by tabs. Empty in a release build.
pub fn mixer() -> String {
    if !cfg!(debug_assertions) {
        return String::new();
    }
    let desk = *desk();
    let hz_text = |hz: Option<f32>| hz.map_or_else(String::new, |hz| format!("{hz:.2}"));
    let mut text = format!("{:.3}", desk.master_peak);
    for strip in desk.strips {
        let track = strip.sound.track();
        let _ = write!(
            text,
            "\n{}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{:.3}",
            track.name,
            track.volume,
            strip.volume,
            hz_text(strip.sound.fixed_hz()),
            hz_text(strip.hz),
            u8::from(strip.muted),
            u8::from(strip.solo),
            strip.peak,
        ); // a String can't fail
    }
    text
}

/// `Dryverpunk_SetMixerStrip(track: Int32, volume: Float, hz: Float, muted: Bool, solo: Bool)`:
/// `track` counts from 0, in the order of `Dryverpunk_Mixer`. `hz` is ignored where it can't be
/// set.
pub fn set_mixer_strip(track: i32, volume: f32, hz: f32, muted: bool, solo: bool) {
    let mut desk = desk();
    let strip = usize::try_from(track)
        .ok()
        .and_then(|track| desk.strips.get_mut(track));
    if let Some(strip) = strip
        && volume.is_finite()
        && hz.is_finite()
    {
        strip.volume = volume.clamp(0.0, 1.0);
        strip.hz = strip
            .hz
            .map(|_| hz.clamp(*PITCH_RANGE_HZ.start(), *PITCH_RANGE_HZ.end()));
        strip.muted = muted;
        strip.solo = solo;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_set_in_the_window_reaches_its_track() {
        set_mixer_strip(Sound::Limiter as i32, 0.3, 9.0, true, false);
        set_mixer_strip(Sound::Road as i32, 7.0, 9.0, false, true);
        set_mixer_strip(Sound::Jolt as i32, f32::NAN, 9.0, true, true);
        set_mixer_strip(-1, 0.5, 9.0, true, true);
        set_mixer_strip(99, 0.5, 9.0, true, true);

        let mut shaper = Shaper::new();
        follow(&mut shaper);
        let mut strip = |sound| {
            let channel = shaper.channel_mut(sound);
            (channel.track.volume, channel.muted, channel.solo)
        };
        assert_eq!(strip(Sound::Limiter), (0.3, true, false));
        assert_eq!(strip(Sound::Road), (1.0, false, true));
        let untouched = (Sound::Jolt.track().volume, false, false);
        assert_eq!(strip(Sound::Jolt), untouched);

        let text = mixer();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 1 + Sound::ALL.len());
        let volume = Sound::Limiter.track().volume;
        let hz = Sound::Limiter.fixed_hz().unwrap();
        assert_eq!(
            lines[1 + Sound::Limiter as usize],
            format!("Rev limiter\t{volume:.4}\t0.3000\t{hz:.2}\t9.00\t1\t0\t0.000")
        );
        let volume = Sound::Road.track().volume;
        assert_eq!(
            lines[1 + Sound::Road as usize],
            format!("Road\t{volume:.4}\t1.0000\t\t\t0\t1\t0.000")
        );
        let signal = format!("{:?}", shaper.channel_mut(Sound::Limiter).track.signal);
        assert!(signal.contains("hz: 9.0"), "{signal}");
    }
}
