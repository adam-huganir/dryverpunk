//! The mixer window's strips (CET, debug builds only). They last until the game closes.

use std::fmt::Write;
use std::ops::RangeInclusive;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use dryverpunk_core::ffb::{LEADS, Leads, Shaper, Sound, WaveShape};
use red4ext_rs::types::RedString;

/// Of the wave tracks. The wheel resonates above it.
const PITCH_RANGE_HZ: RangeInclusive<f32> = 1.0..=60.0;

/// By their names in the window.
const SHAPES: [(&str, WaveShape); 3] = [
    ("Sin", WaveShape::Sine),
    ("Sqr", WaveShape::Square),
    ("Saw", WaveShape::Saw),
];

static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Mutex::default);

#[derive(Clone, Copy)]
struct Desk {
    /// In track order.
    strips: [Strip; Sound::ALL.len()],
    leads: Leads,
    master_peak: f32,
}

#[derive(Clone, Copy)]
struct Strip {
    sound: Sound,
    volume: f32,
    /// `None` where it can't be set.
    hz: Option<f32>,
    /// `None` for a steady force.
    shape: Option<WaveShape>,
    muted: bool,
    solo: bool,
    /// Before the master gain.
    peak: f32,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            strips: Sound::ALL.map(Strip::from),
            leads: LEADS,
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
            shape: sound.shape(),
            muted: false,
            solo: false,
            peak: 0.0,
        }
    }
}

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shape_name(shape: Option<WaveShape>) -> &'static str {
    SHAPES
        .into_iter()
        .find(|&(_, named)| Some(named) == shape)
        .map_or("", |(name, _)| name)
}

/// On the device thread: plays the strips as set, and reads their meters.
pub fn follow(shaper: &mut Shaper) {
    let mut desk = desk();
    for strip in &mut desk.strips {
        if let Some(hz) = strip.hz {
            shaper.set_hz(strip.sound, hz);
        }
        if let Some(shape) = strip.shape {
            shaper.set_shape(strip.sound, shape);
        }
        let channel = shaper.channel_mut(strip.sound);
        channel.track.volume = strip.volume;
        channel.muted = strip.muted;
        channel.solo = strip.solo;
        strip.peak = channel.level().peak;
    }
    shaper.set_leads(desk.leads);
    desk.master_peak = shaper.master().peak;
}

/// How many tracks can lead.
fn most_leads() -> usize {
    Sound::ALL
        .into_iter()
        .filter(|sound| sound.steps_back())
        .count()
}

/// `Dryverpunk_Mixer() -> String`: a line with the master's peak, the most tracks that can lead,
/// how many do by default and now, and the volume of the rest by default and now; then a line per track: name, default
/// volume, volume, default pitch, pitch, default wave, wave (empty where they can't be set), muted,
/// solo and peak, separated by tabs. Empty in a release build.
pub fn mixer() -> String {
    if !cfg!(debug_assertions) {
        return String::new();
    }
    let desk = *desk();
    let hz_text = |hz: Option<f32>| hz.map_or_else(String::new, |hz| format!("{hz:.2}"));
    let mut text = format!(
        "{:.3}\t{}\t{}\t{}\t{:.3}\t{:.3}",
        desk.master_peak,
        most_leads(),
        LEADS.count,
        desk.leads.count,
        LEADS.rest,
        desk.leads.rest,
    );
    for strip in desk.strips {
        let track = strip.sound.track();
        let _ = write!(
            text,
            "\n{}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}",
            track.name,
            track.volume,
            strip.volume,
            hz_text(strip.sound.fixed_hz()),
            hz_text(strip.hz),
            shape_name(strip.sound.shape()),
            shape_name(strip.shape),
            u8::from(strip.muted),
            u8::from(strip.solo),
            strip.peak,
        ); // a String can't fail
    }
    text
}

/// `Dryverpunk_SetMixerStrip(track: Int32, volume: Float, hz: Float, shape: String, muted: Bool,
/// solo: Bool)`: `track` counts from 0, in the order of `Dryverpunk_Mixer`. `hz` and `shape` are
/// ignored where they can't be set.
pub fn set_mixer_strip(
    track: i32,
    volume: f32,
    hz: f32,
    shape: RedString,
    muted: bool,
    solo: bool,
) {
    set_strip(track, volume, hz, &shape.to_string(), muted, solo);
}

fn set_strip(track: i32, volume: f32, hz: f32, shape: &str, muted: bool, solo: bool) {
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
        let chosen = SHAPES.into_iter().find(|&(name, _)| name == shape);
        if let (Some(shape), Some((_, chosen))) = (&mut strip.shape, chosen) {
            *shape = chosen;
        }
        strip.muted = muted;
        strip.solo = solo;
    }
}

/// `Dryverpunk_SetMixerLeads(count: Int32, rest: Float)`: how many vibrations play in full, and
/// the volume of the others, 0 to 1.
pub fn set_mixer_leads(count: i32, rest: f32) {
    if let Ok(count) = usize::try_from(count)
        && rest.is_finite()
    {
        desk().leads = Leads {
            count: count.clamp(1, most_leads()),
            rest: rest.clamp(0.0, 1.0),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_set_in_the_window_reaches_its_track() {
        set_strip(Sound::Stall as i32, 0.3, 9.0, "Sqr", true, false);
        set_strip(Sound::Road as i32, 7.0, 9.0, "Triangle", false, true);
        set_strip(Sound::Jolt as i32, f32::NAN, 9.0, "", true, true);
        set_strip(-1, 0.5, 9.0, "", true, true);
        set_strip(99, 0.5, 9.0, "", true, true);

        set_mixer_leads(99, 0.5);
        set_mixer_leads(-1, 0.2);

        let mut shaper = Shaper::new();
        follow(&mut shaper);
        let mut strip = |sound| {
            let channel = shaper.channel_mut(sound);
            (channel.track.volume, channel.muted, channel.solo)
        };
        assert_eq!(strip(Sound::Stall), (0.3, true, false));
        assert_eq!(strip(Sound::Road), (1.0, false, true));
        let untouched = (Sound::Jolt.track().volume, false, false);
        assert_eq!(strip(Sound::Jolt), untouched);

        let text = mixer();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "0.000\t8\t3\t8\t0.300\t0.500");
        assert_eq!(lines.len(), 1 + Sound::ALL.len());
        let volume = Sound::Stall.track().volume;
        let hz = Sound::Stall.fixed_hz().unwrap();
        assert_eq!(
            lines[1 + Sound::Stall as usize],
            format!("Stall\t{volume:.4}\t0.3000\t{hz:.2}\t9.00\tSaw\tSqr\t1\t0\t0.000")
        );
        let volume = Sound::Road.track().volume;
        assert_eq!(
            lines[1 + Sound::Road as usize],
            format!("Road\t{volume:.4}\t1.0000\t\t\tSqr\tSqr\t0\t1\t0.000")
        );
        let signal = format!("{:?}", shaper.channel_mut(Sound::Stall).track.signal);
        assert!(signal.contains("Square, hz: 9.0"), "{signal}");
    }
}
