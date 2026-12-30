//! Effect slot probe (GitHub #41): how many effects can the wheel play at once, and how do
//! the periodic shapes feel? Run with the game closed; the rim buzzes while it runs.
//!
//!     task probe:slots [-- --max N --magnitude M --hold-ms MS]
//!
//! Opens the wheel like the plugin (constant force, spring, damper, friction, a sine and a
//! sawtooth: six effects), lists the effect types the device reports, then keeps adding sine effects
//! (`--magnitude`, default 0.005 of full scale each, so the sum stays small) until the
//! device refuses one or `--max` (default 64) is reached. Each new effect is created,
//! downloaded and started separately, so the step that fails shows; then every added effect
//! is asked whether it is still playing. Holds them all for `--hold-ms` (default 2000) and
//! releases everything. Esc or Ctrl+C stops it.
//!
//! `--steps N` instead adds one sine per `--step-ms` (default 1000): 10 Hz, then 15, 20, ...
//! (`--magnitude` each, default 0.05 here, at most 0.1), to feel whether they add up, then
//! holds and releases.
//!
//! `--seq 'sine@0.5:15hz,saw@10hz'` adds the listed effects the same way, one per `--step-ms`.
//! Each item is `[-]<shape>@[<magnitude>:]<frequency>[hz]`: shapes sine, square, triangle,
//! sawup (or saw), sawdown; a leading `-` starts the wave half a period in (phase 180°), so
//! a single period of `-triangle`, `-sine` or `-square` swings the other way first (a
//! sawtooth only moves its ramp: use sawup and sawdown). The G923 ignores the effect's
//! direction on periodic effects, so −1 there doesn't mirror them. The magnitude is a share of
//! full scale, at most 1, and without one the item plays at `--magnitude` (default 0.05). With `--solo` each plays alone for `--step-ms`,
//! then stops for `--gap-ms` (default 1000). With `--period` each plays a single period (the
//! effect's own duration, one cycle at its frequency) in place of `--step-ms`, and with
//! `--period=0.5` (or `--period 0.5`) that share of a period (half: the first swing only); it
//! is stopped only `--allowance-ms` (default 100) after that, since the wheel starts it a
//! little late and stopping it on time cut short periods (11 Hz and up) before they played.
//!
//! `--no-exit` keeps the wheel once the effects are done, with nothing playing, until Esc or
//! Ctrl+C: handing it back to Windows recenters the rim, which hides how a short effect left
//! it.

mod common;

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use clap::Parser;
use dryverpunk::directinput::Wheel;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::core::{BOOL, GUID, HRESULT, Result};

const INFINITE: u32 = u32::MAX;

/// Effect slot probe: how many effects the wheel plays at once, and how the shapes feel.
#[derive(Parser)]
struct Args {
    /// Most sines to add.
    #[arg(long, default_value_t = 64)]
    max: usize,
    /// Each effect's share of full scale [default: 0.005, or 0.05 with --steps or --seq].
    #[arg(long)]
    magnitude: Option<f32>,
    /// Hold once all are added, ms [default: 2000, or 0 with --seq].
    #[arg(long)]
    hold_ms: Option<u64>,
    /// Add this many sines one per --step-ms: 10 Hz, then 15, 20, ...
    #[arg(long)]
    steps: Option<usize>,
    /// Add the listed effects one per --step-ms, such as 'sine@0.5:15hz,saw@10hz'.
    #[arg(long, allow_hyphen_values = true)]
    seq: Option<String>,
    #[arg(long, default_value_t = 1000)]
    step_ms: u64,
    /// With --seq, play each alone, then stop for --gap-ms.
    #[arg(long)]
    solo: bool,
    #[arg(long, default_value_t = 1000)]
    gap_ms: u64,
    /// With --seq, play each for this many periods (1 without a value) in place of --step-ms.
    #[arg(long, num_args = 0..=1, default_missing_value = "1")]
    period: Option<f32>,
    /// With --period, how long after its periods an effect is stopped, ms.
    #[arg(long, default_value_t = 100)]
    allowance_ms: u64,
    /// Keep the wheel once done, with nothing playing, until Esc or Ctrl+C.
    #[arg(long)]
    no_exit: bool,
}

fn hr_name(hr: HRESULT) -> String {
    let known = [
        (DIERR_DEVICEFULL, "DIERR_DEVICEFULL"),
        (DIERR_EFFECTPLAYING, "DIERR_EFFECTPLAYING"),
        (DIERR_INCOMPLETEEFFECT, "DIERR_INCOMPLETEEFFECT"),
        (DIERR_NOTEXCLUSIVEACQUIRED, "DIERR_NOTEXCLUSIVEACQUIRED"),
        (DIERR_NOTDOWNLOADED, "DIERR_NOTDOWNLOADED"),
        (DIERR_UNSUPPORTED, "DIERR_UNSUPPORTED"),
        (DIERR_INPUTLOST.0, "DIERR_INPUTLOST"),
    ];
    let name = known
        .iter()
        .find(|(code, _)| *code == hr.0)
        .map(|(_, n)| *n)
        .unwrap_or("other");
    format!("{name} (0x{:08X})", hr.0 as u32)
}

unsafe extern "system" fn on_effect(info: *mut DIEFFECTINFOW, list: *mut c_void) -> BOOL {
    unsafe {
        let info = &*info;
        let list = &mut *(list as *mut Vec<(String, u32)>);
        let len = info.tszName.iter().position(|&c| c == 0).unwrap_or(260);
        list.push((
            String::from_utf16_lossy(&info.tszName[..len]),
            info.dwEffType,
        ));
    }
    BOOL(1) // DIENUM_CONTINUE
}

/// Create an infinite sine on X, not yet downloaded or started.
fn create_sine(
    device: &IDirectInputDevice8W,
    magnitude: u32,
    period_us: u32,
) -> Result<IDirectInputEffect> {
    create_periodic(device, &GUID_Sine, magnitude, period_us, INFINITE, 0)
}

/// Create a periodic effect of the shape `guid` on X that plays for `duration_us` (`INFINITE`
/// for no end), not yet downloaded or started, starting `phase` hundredths of a degree into
/// its period (0..36000).
fn create_periodic(
    device: &IDirectInputDevice8W,
    guid: &GUID,
    magnitude: u32,
    period_us: u32,
    duration_us: u32,
    phase: u32,
) -> Result<IDirectInputEffect> {
    let mut sine = DIPERIODIC {
        dwMagnitude: magnitude,
        lOffset: 0,
        dwPhase: phase,
        dwPeriod: period_us,
    };
    let mut axes = [0u32];
    let mut directions = [1i32];
    let mut params = DIEFFECT {
        dwSize: size_of::<DIEFFECT>() as u32,
        dwFlags: DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS,
        dwDuration: duration_us,
        dwGain: DI_FFNOMINALMAX,
        dwTriggerButton: DIEB_NOTRIGGER,
        cAxes: 1,
        rgdwAxes: axes.as_mut_ptr(),
        rglDirection: directions.as_mut_ptr(),
        lpEnvelope: null_mut(),
        cbTypeSpecificParams: size_of::<DIPERIODIC>() as u32,
        lpvTypeSpecificParams: &mut sine as *mut _ as *mut c_void,
        ..Default::default()
    };
    let mut effect = None;
    // CreateEffect also downloads when it can; Download below reports a full device
    // either way.
    unsafe {
        device.CreateEffect(guid, &mut params, &mut effect, None)?;
    }
    Ok(effect.expect("CreateEffect succeeded without an effect"))
}

fn playing(effect: &IDirectInputEffect) -> std::result::Result<bool, HRESULT> {
    let mut status = 0u32;
    unsafe { effect.GetEffectStatus(&mut status) }
        .map(|_| status & DIEGES_PLAYING != 0)
        .map_err(|e| e.code())
}

/// Add a sine every `step`, 10 Hz then 5 Hz higher each, printing as they go.
fn steps(
    wheel: &Wheel,
    count: usize,
    magnitude: f32,
    step: Duration,
    hold: Duration,
) -> Result<()> {
    let device = wheel.device();
    let magnitude_di = (magnitude.clamp(0.0, 0.1) * DI_FFNOMINALMAX as f32) as u32;
    println!(
        "adding {count} sines, one every {} ms, {magnitude} each (sum up to {:.2})",
        step.as_millis(),
        magnitude.clamp(0.0, 0.1) * count as f32
    );
    let start = Instant::now();
    let mut effects = Vec::new();
    for i in 0..count {
        let hz = 10 + 5 * i as u32;
        let effect = create_sine(device, magnitude_di, 1_000_000 / hz)?;
        unsafe {
            effect.Download()?;
            effect.Start(1, 0)?;
        }
        effects.push(effect);
        let list: Vec<String> = (0..=i).map(|j| format!("{}", 10 + 5 * j)).collect();
        println!(
            "{:5.1} s  +{hz} Hz  -> playing: {} Hz",
            start.elapsed().as_secs_f32(),
            list.join(" + ")
        );
        let until = Instant::now() + step;
        while Instant::now() < until {
            if common::quit() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    println!("holding all {} for {} ms", effects.len(), hold.as_millis());
    let until = Instant::now() + hold;
    while Instant::now() < until && !common::quit() {
        std::thread::sleep(Duration::from_millis(10));
    }
    for effect in &effects {
        unsafe {
            let _ = effect.Stop();
            let _ = effect.Unload();
        }
    }
    println!("released");
    Ok(())
}

/// With `--no-exit`, keep the wheel (nothing playing) until Esc or Ctrl+C, so handing it back to
/// Windows, which recenters the rim, waits.
fn hold_until_quit(no_exit: bool) {
    if !no_exit || common::quit() {
        return;
    }
    println!("holding the wheel with nothing playing; Esc releases it");
    while !common::quit() {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The periodic effect named `shape`.
fn shape_guid(shape: &str) -> Option<GUID> {
    Some(match shape {
        "sine" => GUID_Sine,
        "square" => GUID_Square,
        "triangle" => GUID_Triangle,
        "sawup" | "saw" => GUID_SawtoothUp,
        "sawdown" => GUID_SawtoothDown,
        _ => return None,
    })
}

/// One `--seq` item, `[-]<shape>@[<magnitude>:]<frequency>[hz]`: the shape (with its `-` if
/// mirrored), its magnitude (`None` for the `--magnitude` default) and its frequency. `None` if
/// it doesn't parse, the frequency isn't above 0 or the magnitude is outside 0..=1.
fn parse_item(item: &str) -> Option<(&str, Option<f32>, f32)> {
    let (shape, rest) = item.trim().split_once('@')?;
    let (magnitude, hz) = match rest.split_once(':') {
        Some((m, hz)) => (Some(m.trim().parse::<f32>().ok()?), hz),
        None => (None, rest),
    };
    let hz = hz.trim();
    let hz = hz
        .strip_suffix("hz")
        .or_else(|| hz.strip_suffix("Hz"))
        .unwrap_or(hz)
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|hz| *hz > 0.0)?;
    if magnitude.is_some_and(|m| !(0.0..=1.0).contains(&m)) {
        return None;
    }
    Some((shape.trim(), magnitude, hz))
}

/// Add the effects in `seq` (comma-separated [`parse_item`]s) one per `step`, then hold. With
/// `periods` (how many periods, and the allowance) each plays that many periods, and the next
/// comes that long plus the allowance later, in place of `step`.
fn sequence(
    wheel: &Wheel,
    seq: &str,
    magnitude: f32,
    step: Duration,
    hold: Duration,
    solo_gap: Option<Duration>,
    periods: Option<(f32, Duration)>,
) -> Result<()> {
    let device = wheel.device();
    let mut items: Vec<(String, GUID, f32, f32, u32)> = Vec::new();
    for item in seq.split(',') {
        let parsed = parse_item(item).and_then(|(shape, m, hz)| {
            let m = m.unwrap_or(magnitude).clamp(0.0, 1.0);
            // Half a period in: 180 degrees, in hundredths.
            let (name, phase) = match shape.strip_prefix('-') {
                Some(name) => (name, 18_000),
                None => (shape, 0),
            };
            let guid = shape_guid(name)?;
            Some((format!("{shape} {m} at {hz} Hz"), guid, m, hz, phase))
        });
        match parsed {
            Some(p) => items.push(p),
            None => println!("skipped {item:?} (use <shape>@[<magnitude>:]<frequency>[hz])"),
        }
    }
    if items.is_empty() {
        println!("no valid items in --seq {seq:?}");
        return Ok(());
    }
    let start = Instant::now();
    let mut effects = Vec::new();
    let mut names = Vec::new();
    for (name, guid, m, hz, phase) in &items {
        let magnitude_di = (m * DI_FFNOMINALMAX as f32) as u32;
        let period_us = (1_000_000.0 / hz) as u32;
        let duration_us = match periods {
            Some((n, _)) => (period_us as f32 * n).max(1.0) as u32,
            None => INFINITE,
        };
        let effect = create_periodic(device, guid, magnitude_di, period_us, duration_us, *phase)?;
        unsafe {
            effect.Download()?;
            effect.Start(1, 0)?;
        }
        if solo_gap.is_none() {
            names.push(name.clone());
        } else {
            names = vec![name.clone()];
        }
        println!(
            "{:5.1} s  +{name}  -> playing: {}",
            start.elapsed().as_secs_f32(),
            names.join(" + ")
        );
        let step = match periods {
            Some((_, allowance)) => Duration::from_micros(u64::from(duration_us)) + allowance,
            None => step,
        };
        let until = Instant::now() + step;
        while Instant::now() < until {
            if common::quit() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        if let Some(gap) = solo_gap {
            unsafe {
                let _ = effect.Stop();
                let _ = effect.Unload();
            }
            println!("{:5.1} s  off", start.elapsed().as_secs_f32());
            let until = Instant::now() + gap;
            while Instant::now() < until {
                if common::quit() {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        } else {
            effects.push(effect);
        }
    }
    println!("holding for {} ms", hold.as_millis());
    let until = Instant::now() + hold;
    while Instant::now() < until && !common::quit() {
        std::thread::sleep(Duration::from_millis(10));
    }
    for effect in &effects {
        unsafe {
            let _ = effect.Stop();
            let _ = effect.Unload();
        }
    }
    println!("released");
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    common::stop_on_ctrl_c()?;
    let step = Duration::from_millis(args.step_ms);
    if let Some(seq) = &args.seq {
        let magnitude = args.magnitude.unwrap_or(0.05);
        let hold = Duration::from_millis(args.hold_ms.unwrap_or(0));
        let wheel = Wheel::open(common::hidden_window("Dryverpunk slot probe")?)?;
        println!("opened {}; Esc stops", wheel.info().name);
        let solo = args.solo.then(|| Duration::from_millis(args.gap_ms));
        let allowance = Duration::from_millis(args.allowance_ms);
        let periods = args.period.filter(|n| *n > 0.0).map(|n| (n, allowance));
        let result = sequence(&wheel, seq, magnitude, step, hold, solo, periods);
        hold_until_quit(args.no_exit);
        return result;
    }
    if let Some(count) = args.steps {
        let magnitude = args.magnitude.unwrap_or(0.05);
        let hold = Duration::from_millis(args.hold_ms.unwrap_or(2000));
        let wheel = Wheel::open(common::hidden_window("Dryverpunk slot probe")?)?;
        println!("opened {}; Esc stops", wheel.info().name);
        let result = steps(&wheel, count, magnitude, step, hold);
        hold_until_quit(args.no_exit);
        return result;
    }
    let max = args.max;
    let magnitude = args.magnitude.unwrap_or(0.005);
    let hold = Duration::from_millis(args.hold_ms.unwrap_or(2000));
    let magnitude_di = (magnitude.clamp(0.0, 0.05) * DI_FFNOMINALMAX as f32) as u32;

    let wheel = Wheel::open(common::hidden_window("Dryverpunk slot probe")?)?;
    let device = wheel.device();
    println!(
        "opened {} ({:04X}:{:04X}); the plugin's own 6 effects are running; Esc stops",
        wheel.info().name,
        wheel.info().vid,
        wheel.info().pid
    );

    let mut types: Vec<(String, u32)> = Vec::new();
    unsafe {
        device.EnumEffects(
            Some(on_effect),
            &mut types as *mut _ as *mut c_void,
            DIEFT_ALL,
        )?;
    }
    println!("\neffect types the device reports ({}):", types.len());
    for (name, kind) in &types {
        let family = match kind & 0xFF {
            DIEFT_CONSTANTFORCE => "constant",
            DIEFT_RAMPFORCE => "ramp",
            DIEFT_PERIODIC => "periodic",
            DIEFT_CONDITION => "condition",
            DIEFT_CUSTOMFORCE => "custom",
            DIEFT_HARDWARE => "hardware",
            _ => "?",
        };
        println!("  {name:<28} {family}");
    }

    println!(
        "\nadding sines at {magnitude} each (sum at most {:.2})...",
        magnitude.clamp(0.0, 0.05) * max as f32
    );
    let mut effects: Vec<IDirectInputEffect> = Vec::new();
    let mut failure = None;
    for i in 0..max {
        if common::quit() {
            break;
        }
        // Spread the frequencies (20..59 Hz) so they don't all add in phase.
        let period = 1_000_000 / (20 + (i as u32 % 40));
        let effect = match create_sine(device, magnitude_di, period) {
            Ok(e) => e,
            Err(e) => {
                failure = Some(format!("#{} CreateEffect: {}", i + 1, hr_name(e.code())));
                break;
            }
        };
        if let Err(e) = unsafe { effect.Download() } {
            failure = Some(format!("#{} Download: {}", i + 1, hr_name(e.code())));
            break;
        }
        if let Err(e) = unsafe { effect.Start(1, 0) } {
            failure = Some(format!("#{} Start: {}", i + 1, hr_name(e.code())));
            break;
        }
        effects.push(effect);
    }
    let added = effects.len();
    match &failure {
        Some(f) => println!("stopped at added sine {f}"),
        None => println!("no refusal up to --max {max}"),
    }

    std::thread::sleep(Duration::from_millis(200));
    let mut not_playing = Vec::new();
    for (i, effect) in effects.iter().enumerate() {
        match playing(effect) {
            Ok(true) => {}
            Ok(false) => not_playing.push(format!("#{}", i + 1)),
            Err(hr) => not_playing.push(format!("#{} ({})", i + 1, hr_name(hr))),
        }
    }
    let mut state = 0u32;
    let ff_state = unsafe { device.GetForceFeedbackState(&mut state) }
        .map(|_| format!("0x{state:08X}"))
        .unwrap_or_else(|e| hr_name(e.code()));
    println!(
        "\nadded {added} sines on top of the plugin's 6: {} effects total; \
         reported playing: {}/{added}{}",
        added + 6,
        added - not_playing.len(),
        if not_playing.is_empty() {
            String::new()
        } else {
            format!(" (not playing: {})", not_playing.join(", "))
        }
    );
    println!("force-feedback state flags: {ff_state}");

    println!("\nholding {} ms (feel the buzz)...", hold.as_millis());
    let start = Instant::now();
    while start.elapsed() < hold && !common::quit() {
        std::thread::sleep(Duration::from_millis(20));
    }
    for effect in &effects {
        unsafe {
            let _ = effect.Stop();
            let _ = effect.Unload();
        }
    }
    drop(effects);
    hold_until_quit(args.no_exit);
    drop(wheel);
    println!("released");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Args, parse_item};
    use clap::Parser;

    #[test]
    fn seq_takes_a_mirrored_item_and_period_defaults_to_one() {
        let args = Args::parse_from(["ffb_slots", "--seq", "-triangle@0.3:8hz", "--period"]);
        assert_eq!(args.seq.as_deref(), Some("-triangle@0.3:8hz"));
        assert_eq!(args.period, Some(1.0));
        let args = Args::parse_from(["ffb_slots", "--period=0.5", "--seq", "sine@10"]);
        assert_eq!(args.period, Some(0.5));
    }

    #[test]
    fn items_take_an_optional_magnitude_and_hz_suffix() {
        assert_eq!(parse_item("sine@0.5:15hz"), Some(("sine", Some(0.5), 15.0)));
        assert_eq!(parse_item(" saw@10hz"), Some(("saw", None, 10.0)));
        assert_eq!(parse_item("square@40"), Some(("square", None, 40.0)));
        assert_eq!(parse_item("sine@0.2:8 Hz"), Some(("sine", Some(0.2), 8.0)));
        assert_eq!(parse_item("sine@1.5:10"), None);
        assert_eq!(parse_item("sine@0hz"), None);
        assert_eq!(parse_item("sine"), None);
        assert_eq!(parse_item("sine@x:10"), None);
        assert_eq!(
            parse_item("-triangle@0.3:8hz"),
            Some(("-triangle", Some(0.3), 8.0))
        );
    }
}
