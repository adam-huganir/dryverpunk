//! The car's own gear-change sound for the manual gearbox (setting `gearbox.shift_sound`).
//!
//! The game plays it from its own gear change request, which the manual gearbox doesn't go
//! through (it writes the gears itself), so manual shifts were silent. This does what that
//! request does for the sound: store the gear in the car's audio object, send it as the sound
//! parameter, and post the car's own change-up or change-down event. From one gear to another the
//! request also starts the exhaust's effect (`veh_on_gear_change` on `exhaust_gear`), so this
//! does too, once that object names this car as its own.
//!
//! The game's functions are called only once the running build's instruction bytes match
//! (`game::offsets::build`). The event goes into the sound emitter's queue, which the game
//! guards with its own lock, and the effect into the car entity's, the same way. Layout: docs/internals/memory-layout.md#gear-change-sound.

use std::sync::OnceLock;

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::shift_sound::ShiftCue;
use dryverpunk_input::gearbox::shifter::Step;
use red4ext_rs::PluginOps;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use super::mem::{ptr_at, read, u8_at, u32_at, u64_at, write};
use super::offsets::{
    AUDIO_EMITTER, AUDIO_GEAR, AUDIO_PARAM_ID, AUDIO_PARAM_OWNER, AUDIO_SET, AUDIO_SET_PICK,
    AUDIO_SET_PICKED, PARAM_GEAR, SET_GEAR_DOWN, SET_GEAR_UP, VEH_AUDIO, VEH_EFFECTS, build,
};
use crate::Dryverpunk;
use crate::log::{info, warn};

type SetParamFn = unsafe extern "system" fn(usize, u32, f32, usize);
type PostFn = unsafe extern "system" fn(usize, u64, u64, u64);
type ExhaustFn = unsafe extern "system" fn(usize);

struct SoundApi {
    set_param: SetParamFn,
    post: PostFn,
    exhaust: ExhaustFn,
    /// Where the emitter name the game posts with is.
    name_at: usize,
}

static SOUND_API: OnceLock<Option<SoundApi>> = OnceLock::new();

fn sound_api() -> Option<&'static SoundApi> {
    SOUND_API
        .get_or_init(|| {
            let exe = unsafe { GetModuleHandleW(None) }.ok()?.0 as usize;
            let build = build::current().filter(|_| exe != 0)?;
            let code = &build.shift_sound;
            for &(rva, want) in code.sites {
                let mut have = vec![0u8; want.len()];
                if !read(exe + rva, &mut have) || have != want {
                    warn!(
                        Dryverpunk::env(),
                        "gear-change sound check failed at +{rva:#X} on game {}; manual shifts stay silent",
                        build.name
                    );
                    return None;
                }
            }
            let (rel_at, next) = code.name_rel;
            let rel = u32_at(exe + rel_at)?.cast_signed();
            info!(
                Dryverpunk::env(),
                "gear-change sound: game code matches {}", build.name
            );
            // SAFETY: the functions' first instructions were just verified byte for byte.
            Some(unsafe {
                SoundApi {
                    set_param: std::mem::transmute::<usize, SetParamFn>(exe + code.set_param),
                    post: std::mem::transmute::<usize, PostFn>(exe + code.post),
                    exhaust: std::mem::transmute::<usize, ExhaustFn>(exe + code.exhaust),
                    name_at: (exe + next).wrapping_add_signed(rel as isize),
                }
            })
        })
        .as_ref()
}

/// Play `vehicle`'s own sound for a gear going in (game thread). What it did, for the log.
pub fn play(vehicle: usize, cue: ShiftCue) -> &'static str {
    let Some(api) = sound_api() else {
        return "not available on this game build";
    };
    // Everything the game's functions follow is checked first: they don't check it themselves.
    let Some(audio) = ptr_at(vehicle + VEH_AUDIO) else {
        return "no audio object";
    };
    let emitter = audio + AUDIO_EMITTER;
    if ptr_at(emitter).is_none() {
        return "no sound emitter";
    }
    // The game looks the sound object up by this id (0: none) and skips one it doesn't know,
    // so only the object that holds the id has to be there.
    if ptr_at(audio + AUDIO_PARAM_OWNER)
        .and_then(|owner| u64_at(owner + AUDIO_PARAM_ID))
        .is_none()
    {
        return "no sound object id";
    }
    if !u32_at(audio + AUDIO_GEAR)
        .map(u32::cast_signed)
        .is_some_and(|gear| (-1..=16).contains(&gear))
    {
        return "unexpected gear in the audio object";
    }
    let set_at = match u8_at(audio + AUDIO_SET_PICK) {
        Some(0) => AUDIO_SET,
        Some(_) => AUDIO_SET_PICKED,
        None => return "no sound set choice",
    };
    let Some(set) = ptr_at(audio + set_at) else {
        return "the car has no sound set";
    };
    let event_at = match cue.direction {
        Step::Up => SET_GEAR_UP,
        Step::Down => SET_GEAR_DOWN,
    };
    let event = u64_at(set + event_at).unwrap_or(0);
    let Some(name) = u64_at(api.name_at) else {
        return "no emitter name";
    };
    // The sound's own numbers: reverse is -1.
    let gear = match cue.gear {
        Gear::Reverse => -1,
        Gear::Neutral | Gear::Forward(_) => cue.gear.into_game_int(),
    };
    if !write(audio + AUDIO_GEAR, &gear.to_le_bytes()) {
        return "write failed";
    }
    let effects = ptr_at(vehicle + VEH_EFFECTS)
        .filter(|&effects| cue.with_exhaust && ptr_at(effects) == Some(vehicle));
    // SAFETY: the functions are the game's own (verified in `sound_api`), called as its gear
    // change request calls them, on the mounted car's audio and effect objects checked above.
    unsafe {
        (api.set_param)(audio, PARAM_GEAR, gear as f32, 0);
        if event != 0 {
            (api.post)(emitter, name, event, name);
        }
        if let Some(effects) = effects {
            (api.exhaust)(effects);
        }
    }
    match (event, effects) {
        (0, _) => "the car has no such sound",
        (_, Some(_)) => "played, with the exhaust",
        (_, None) if cue.with_exhaust => "played, no exhaust (the effects object isn't this car's)",
        (_, None) => "played",
    }
}
