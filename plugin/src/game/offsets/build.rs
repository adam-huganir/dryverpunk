//! The game builds Dryverpunk knows, and which one is running.
//!
//! What differs between builds lives here, in one [`Build`] per build: so far the code
//! addresses of the steering taper, the gear-change sound and the engine tick. The offsets in `offsets` hold on every known build; one moves into
//! [`Build`] when a build changes it (docs/internals/memory-layout.md).
//!
//! The running build is picked by the exe's numeric file version, read once. An exe that
//! matches no entry gets no build-specific code paths.

use std::sync::OnceLock;

/// One game build.
pub struct Build {
    /// How the docs and the log name it, such as `2.51`.
    pub name: &'static str,
    /// `Cyberpunk2077.exe`'s numeric file version (`VS_FIXEDFILEINFO`).
    pub exe_version: &'static str,
    /// Whether the plugin is allowed to start on this build (`false` while offsets are still
    /// unverified in game).
    pub enabled: bool,
    pub steer_taper: SteerTaperCode,
    pub shift_sound: ShiftSoundCode,
    /// The engine tick, `(engine, dt: f32)`: its RVA and its first bytes (`clutch_hook.rs`).
    pub engine_tick: (usize, &'static [u8]),
    /// The engine's torque, the same way; it runs just before.
    pub torque_tick: (usize, &'static [u8]),
}

/// Where the game's code for the gear-change sound is (`shift_sound.rs`,
/// docs/internals/memory-layout.md#gear-change-sound).
pub struct ShiftSoundCode {
    /// Instruction byte witnesses, `(RVA, bytes)`: all must match before anything is called.
    pub sites: &'static [(usize, &'static [u8])],
    /// Sends one of the car's sound parameters: `(audio, parameter, value: f32, 0)`.
    pub set_param: usize,
    /// Posts a sound event: `(&audio.emitter, name, event, name)`.
    pub post: usize,
    /// Starts the exhaust's gear-change effect: `(effects)`.
    pub exhaust: usize,
    /// An instruction that addresses the emitter name the game posts with, RIP-relative: the
    /// RVAs of its 32-bit displacement and of the instruction after it.
    pub name_rel: (usize, usize),
}

/// The game's change-up sound on 2.50 (its change-down one on 2.51, where the other is
/// inlined): witnesses the gear field and the parameter, and addresses the emitter name.
const GEAR_SOUND_2_50: usize = 0x14CCB1C;
const GEAR_SOUND_2_51: usize = 0x264CAB0;

/// Where the steering taper's game code is (`steer_taper.rs`,
/// docs/internals/memory-layout.md#steering-speed-taper-code).
pub struct SteerTaperCode {
    /// Instruction byte witnesses, `(RVA, bytes)`: all must match before anything is called.
    pub sites: &'static [(usize, &'static [u8])],
    /// The curve value function, `(entry, x) -> value`.
    pub curve_value: usize,
    /// An instruction that addresses the curve key table RIP-relative: the RVAs of its 32-bit
    /// displacement and of the instruction after it.
    pub keys_rel: (usize, usize),
}

const CURVE_EVAL_2_50: usize = 0x61FB14;
const CURVE_KEYS_2_51: usize = 0x26C6534;

/// Every known build. 2.50's steering taper code is from CyberpunkVR Port's
/// `VehicleSteerCurve.cpp` (MIT; docs/references/credits.md). On 2.51 the curve wrapper is
/// inlined into the turn update, which addresses the key table itself.
pub const BUILDS: [Build; 2] = [
    Build {
        name: "2.50",
        exe_version: "3.0.88.46235",
        enabled: true,
        steer_taper: SteerTaperCode {
            sites: &[
                (0x61F5A1, &[0x48, 0x8B, 0x93, 0x08, 0x01, 0x00, 0x00]),
                (0x61F5AF, &[0x48, 0x8B, 0xBA, 0xF0, 0x05, 0x00, 0x00]),
                (
                    0x61F5F6,
                    &[0xF3, 0x44, 0x0F, 0x10, 0x9F, 0xCC, 0x00, 0x00, 0x00],
                ),
                (0x61F709, &[0x48, 0x8B, 0x43, 0x60]),
                (0x61F71E, &[0x80, 0xBB, 0x5C, 0x0C, 0x00, 0x00, 0x00]),
                (0x61F965, &[0xF3, 0x0F, 0x10, 0xA3, 0x50, 0x0C, 0x00, 0x00]),
                (
                    CURVE_EVAL_2_50,
                    &[0x48, 0x83, 0xEC, 0x28, 0x41, 0x8B, 0xD0, 0x48, 0x8D, 0x05],
                ),
                (
                    0x62008C,
                    &[
                        0x40, 0x55, 0x48, 0x8B, 0xEC, 0x48, 0x83, 0xEC, 0x50, 0x0F, 0xB6, 0x51,
                        0x38,
                    ],
                ),
                (0x6E3964, &[0x48, 0x8B, 0x91, 0xE0, 0x02, 0x00, 0x00]),
            ],
            curve_value: 0x62008C,
            keys_rel: (CURVE_EVAL_2_50 + 10, CURVE_EVAL_2_50 + 14),
        },
        shift_sound: ShiftSoundCode {
            sites: &[
                (
                    0x622228,
                    &[
                        0x48, 0x83, 0xEC, 0x38, 0x44, 0x8B, 0xC2, 0x4C, 0x8B, 0xD1, 0x8A, 0x91,
                        0x1A, 0x04, 0x00, 0x00,
                    ],
                ),
                (
                    0x9E8CA0,
                    &[
                        0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x48, 0x89,
                        0x7C, 0x24, 0x18, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x20,
                    ],
                ),
                (
                    GEAR_SOUND_2_50,
                    &[
                        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x66, 0x0F, 0x6E, 0xD2, 0x45, 0x33,
                        0xC9, 0x89, 0x91, 0xA4, 0x04, 0x00, 0x00, 0x48, 0x8B, 0xD9, 0x0F, 0x5B,
                        0xD2, 0x41, 0x8D, 0x51, 0x23,
                    ],
                ),
                (GEAR_SOUND_2_50 + 34, &[0x4C, 0x8B, 0x05]),
                (0x81DE67, &[0x48, 0x8B, 0x89, 0x08, 0x06, 0x00, 0x00]),
                (0x9E8C71, &[0x48, 0x8D, 0x88, 0x28, 0x02, 0x00, 0x00]),
                (0x9E8C87, &[0x49, 0x8D, 0x89, 0x98, 0x01, 0x00, 0x00]),
                (0x81DC52, &[0x48, 0x8B, 0x89, 0xF8, 0x05, 0x00, 0x00, 0xE8]),
                (
                    0x12E5D78,
                    &[
                        0x48, 0x89, 0x5C, 0x24, 0x10, 0x55, 0x48, 0x8D, 0x6C, 0x24, 0xA9, 0x48,
                        0x81, 0xEC, 0x90, 0x00, 0x00, 0x00, 0xF3, 0x0F, 0x10, 0x05, 0x9E, 0x3F,
                        0x4D, 0x02, 0x33, 0xC0, 0x21, 0x45, 0x23,
                    ],
                ),
            ],
            set_param: 0x622228,
            post: 0x9E8CA0,
            exhaust: 0x12E5D78,
            name_rel: (GEAR_SOUND_2_50 + 37, GEAR_SOUND_2_50 + 41),
        },
        engine_tick: (
            0x6E01E8,
            &[
                0x48, 0x89, 0x5C, 0x24, 0x10, 0x57, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x8B, 0xD9, 0x0F,
                0x29, 0x74, 0x24, 0x30, 0x48, 0x8B, 0x09, 0x48, 0x8D, 0x54, 0x24, 0x20, 0x0F, 0x28,
                0xF1, 0xE8, 0x4A, 0x37, 0x00, 0x00,
            ],
        ),
        torque_tick: (
            0x6E35A8,
            &[
                0x48, 0x8B, 0xC4, 0x48, 0x89, 0x58, 0x10, 0x57, 0x48, 0x81, 0xEC, 0x80, 0x00, 0x00,
                0x00, 0x0F, 0x29, 0x70, 0xE8, 0x48, 0x8D, 0x50, 0x98, 0x0F, 0x29, 0x78, 0xD8, 0x48,
                0x8B, 0xD9, 0x48, 0x8B, 0x09, 0x0F, 0x28, 0xF1, 0x44, 0x0F, 0x29, 0x40, 0xC8, 0x44,
                0x0F, 0x29, 0x48, 0xB8, 0x44, 0x0F, 0x29, 0x50, 0xA8,
            ],
        ),
    },
    Build {
        name: "2.51",
        exe_version: "3.0.88.65183",
        enabled: false,
        steer_taper: SteerTaperCode {
            sites: &[
                (0x26C64F4, &[0x48, 0x8B, 0x8F, 0x08, 0x01, 0x00, 0x00]),
                (0x26C641C, &[0x48, 0x8B, 0xB0, 0xF0, 0x05, 0x00, 0x00]),
                (
                    0x26C6495,
                    &[0xF3, 0x44, 0x0F, 0x10, 0x96, 0xCC, 0x00, 0x00, 0x00],
                ),
                (0x26C6491, &[0x48, 0x8B, 0x4F, 0x60]),
                (0x26C6676, &[0x80, 0xBF, 0x5C, 0x0C, 0x00, 0x00, 0x00]),
                (0x26C6A6A, &[0xF3, 0x0F, 0x10, 0x97, 0x50, 0x0C, 0x00, 0x00]),
                (CURVE_KEYS_2_51, &[0x48, 0x8B, 0x0D]),
                (
                    0xE17710,
                    &[
                        0x40, 0x57, 0x48, 0x83, 0xEC, 0x50, 0x0F, 0xB6, 0x51, 0x38, 0x85, 0xD2,
                    ],
                ),
                (0x262304F, &[0x48, 0x8B, 0x99, 0xE0, 0x02, 0x00, 0x00]),
            ],
            curve_value: 0xE17710,
            keys_rel: (CURVE_KEYS_2_51 + 3, CURVE_KEYS_2_51 + 7),
        },
        shift_sound: ShiftSoundCode {
            sites: &[
                (
                    0x264C010,
                    &[
                        0x48, 0x83, 0xEC, 0x38, 0x80, 0xB9, 0x1A, 0x04, 0x00, 0x00, 0x00, 0x4D,
                        0x8B, 0xD1,
                    ],
                ),
                (
                    0xA028D0,
                    &[
                        0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x48, 0x89,
                        0x7C, 0x24, 0x18, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x20,
                    ],
                ),
                (
                    GEAR_SOUND_2_51,
                    &[
                        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x66, 0x0F, 0x6E, 0xD2, 0x45, 0x33,
                        0xC9, 0x89, 0x91, 0xA4, 0x04, 0x00, 0x00, 0x48, 0x8B, 0xD9, 0x0F, 0x5B,
                        0xD2, 0x41, 0x8D, 0x51, 0x23,
                    ],
                ),
                (GEAR_SOUND_2_51 + 48, &[0x4C, 0x8B, 0x15]),
                (0x26B85D5, &[0x4C, 0x8B, 0x98, 0x08, 0x06, 0x00, 0x00]),
                (0x26B8A8E, &[0x48, 0x8B, 0x89, 0xF8, 0x05, 0x00, 0x00, 0xE8]),
                (
                    0x26F5FB0,
                    &[
                        0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x48, 0x89,
                        0x7C, 0x24, 0x18, 0x55, 0x48, 0x8D, 0x6C, 0x24, 0xA9, 0x48, 0x81, 0xEC,
                        0xE0, 0x00, 0x00, 0x00, 0xF3, 0x0F, 0x10, 0x05, 0xC0, 0x94,
                    ],
                ),
            ],
            set_param: 0x264C010,
            post: 0xA028D0,
            exhaust: 0x26F5FB0,
            name_rel: (GEAR_SOUND_2_51 + 51, GEAR_SOUND_2_51 + 55),
        },
        engine_tick: (
            0x26B9CB0,
            &[
                0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x57, 0x48, 0x83, 0xEC,
                0x40, 0x48, 0x8B, 0xF9, 0x0F, 0x29, 0x74, 0x24, 0x30, 0x48, 0x8B, 0x09, 0x48, 0x8D,
                0x54, 0x24, 0x20, 0x0F, 0x28, 0xF1, 0xE8, 0x69, 0x93, 0xF6, 0xFF,
            ],
        ),
        torque_tick: (
            0x26B95D0,
            &[
                0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x57, 0x48, 0x81, 0xEC,
                0x80, 0x00, 0x00, 0x00, 0x48, 0x8B, 0xF9, 0x0F, 0x29, 0x74, 0x24, 0x70, 0x48, 0x8B,
                0x09, 0x48, 0x8D, 0x54, 0x24, 0x20, 0x0F, 0x28, 0xF1, 0xE8,
            ],
        ),
    },
];

static RUNNING: OnceLock<Option<String>> = OnceLock::new();

/// The running exe's numeric file version, if it could be read.
pub fn running_exe_version() -> Option<&'static str> {
    RUNNING
        .get_or_init(|| crate::env_scan::read_pe_fixed_version(&std::env::current_exe().ok()?))
        .as_deref()
}

fn find_build(version: Option<&str>) -> Option<&'static Build> {
    let running = version?;
    BUILDS.iter().find(|b| b.exe_version == running)
}

/// The running build, if it's a known and enabled one.
pub fn current() -> Option<&'static Build> {
    find_build(running_exe_version()).filter(|b| b.enabled)
}

/// Every enabled build's name, for messages: `2.50`.
pub fn known_names() -> String {
    BUILDS
        .iter()
        .filter(|b| b.enabled)
        .map(|b| b.name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn check_version(version: Option<&str>) -> Option<String> {
    match find_build(version) {
        Some(b) if b.enabled => None,
        Some(b) => Some(format!(
            "game exe {} ({}) isn't enabled in this Dryverpunk build yet (enabled: {}); plugin not started",
            b.exe_version,
            b.name,
            known_names()
        )),
        None => Some(format!(
            "game exe {} isn't a game version Dryverpunk knows ({}); plugin not started. Check for a Dryverpunk update",
            version.unwrap_or("of unknown version"),
            known_names()
        )),
    }
}

/// One line for the log and the status box when the running exe is unknown or disabled, else
/// `None`. When `Some`, `on_load` logs it, publishes it as the status and returns without
/// installing hooks or registering the tick loop.
pub fn unknown_message() -> Option<String> {
    check_version(running_exe_version())
}

#[cfg(test)]
mod tests {
    use super::{BUILDS, check_version};

    #[test]
    fn builds_have_distinct_names_and_versions() {
        for (i, a) in BUILDS.iter().enumerate() {
            for b in &BUILDS[i + 1..] {
                assert_ne!(a.name, b.name);
                assert_ne!(a.exe_version, b.exe_version);
            }
        }
    }

    /// Each build's called function and key-table instruction are among its byte witnesses,
    /// so neither is used unverified.
    #[test]
    fn steer_taper_witnesses_what_it_calls_and_reads() {
        for build in &BUILDS {
            let code = &build.steer_taper;
            let witnessed = |rva: usize| {
                code.sites
                    .iter()
                    .any(|&(at, bytes)| at <= rva && rva <= at + bytes.len())
            };
            assert!(witnessed(code.curve_value), "{}", build.name);
            let (rel_at, next) = code.keys_rel;
            assert_eq!(next, rel_at + 4, "{}", build.name);
            assert!(witnessed(rel_at), "{}", build.name);
        }
    }

    #[test]
    fn build_gate_allows_enabled_and_blocks_disabled_or_unknown() {
        assert_eq!(check_version(Some("3.0.88.46235")), None);
        let msg_251 = check_version(Some("3.0.88.65183")).expect("2.51 should be gated");
        assert!(msg_251.contains("2.51"));
        assert!(msg_251.contains("not started"));
        let msg_unknown = check_version(Some("9.9.9.9")).expect("unknown should be gated");
        assert!(msg_unknown.contains("9.9.9.9"));
        assert!(check_version(None).is_some());
    }

    /// The same for the gear-change sound's two functions and its name instruction.
    #[test]
    fn shift_sound_witnesses_what_it_calls_and_reads() {
        for build in &BUILDS {
            let code = &build.shift_sound;
            let starts = |rva: usize| code.sites.iter().any(|&(at, _)| at == rva);
            assert!(starts(code.set_param), "{}", build.name);
            assert!(starts(code.post), "{}", build.name);
            let (rel_at, next) = code.name_rel;
            assert_eq!(next, rel_at + 4, "{}", build.name);
            assert!(starts(rel_at - 3), "{}", build.name);
        }
    }
}
