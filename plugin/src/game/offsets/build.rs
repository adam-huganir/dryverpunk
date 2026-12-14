//! The game builds Dryverpunk knows, and which one is running.
//!
//! What differs between builds lives here, in one [`Build`] per build: so far the steering
//! taper's code addresses. The offsets in `offsets` hold on every known build; one moves into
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
    pub steer_taper: SteerTaperCode,
}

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
    },
    Build {
        name: "2.51",
        exe_version: "3.0.88.65183",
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
    },
];

static RUNNING: OnceLock<Option<String>> = OnceLock::new();

/// The running exe's numeric file version, if it could be read.
pub fn running_exe_version() -> Option<&'static str> {
    RUNNING
        .get_or_init(|| crate::env_scan::read_pe_fixed_version(&std::env::current_exe().ok()?))
        .as_deref()
}

/// The running build, if it's a known one.
pub fn current() -> Option<&'static Build> {
    let running = running_exe_version()?;
    BUILDS.iter().find(|b| b.exe_version == running)
}

/// Every known build's name, for messages: `2.50, 2.51`.
pub fn known_names() -> String {
    BUILDS.iter().map(|b| b.name).collect::<Vec<_>>().join(", ")
}

/// One line for the log and the status box when the running exe is no known build, else
/// `None`. On an unknown build the input hook isn't installed (RED4ext ends the game if an
/// address hash is missing from its library) and no vehicle is tracked, so nothing reads or
/// writes the car's memory; the rest of the mod (settings, devices, the HUD) still runs.
pub fn unknown_message() -> Option<String> {
    current().is_none().then(|| {
        format!(
            "game exe {} isn't a game version Dryverpunk knows ({}): driving is off. Check for a Dryverpunk update",
            running_exe_version().unwrap_or("of unknown version"),
            known_names()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::BUILDS;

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
}
