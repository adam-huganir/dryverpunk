//! The plugin's version: the build's full version string, and the parts RED4ext's `SemVer`
//! takes, read from Cargo's version at compile time.

/// The build's version, set by `build.rs`: `0.2.0` for a tagged release, `0.2.0+g1a2b3c4`
/// (`.dirty` with local changes) otherwise. Also in the DLL's file properties.
pub const BUILD_VERSION: &str = env!("DRYVERPUNK_VERSION");

/// Parses a decimal Cargo version component at compile time.
pub const fn parse_version_part(s: &str) -> u32 {
    let bytes = s.as_bytes();
    let mut n = 0u32;
    let mut i = 0;
    while i < bytes.len() {
        n = n * 10 + (bytes[i] - b'0') as u32;
        i += 1;
    }
    n
}

/// The SDK's prerelease type for Cargo's prerelease part (`CARGO_PKG_VERSION_PRE`, such as
/// "alpha.0"): 0 none, 1 alpha, 2 beta, 3 rc; anything else counts as alpha.
pub const fn prerelease_type(pre: &str) -> u32 {
    let b = pre.as_bytes();
    if b.is_empty() {
        0
    } else if b.len() >= 4 && b[0] == b'b' && b[1] == b'e' && b[2] == b't' && b[3] == b'a' {
        2
    } else if b.len() >= 2 && b[0] == b'r' && b[1] == b'c' {
        3
    } else {
        1
    }
}

/// The number after the last dot of the prerelease part ("alpha.0" -> 0), or 0.
pub const fn prerelease_number(pre: &str) -> u32 {
    let b = pre.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    let mut n = 0u32;
    while i < b.len() {
        n = n * 10 + (b[i] - b'0') as u32;
        i += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prerelease_parts() {
        assert_eq!((prerelease_type(""), prerelease_number("")), (0, 0));
        assert_eq!(
            (prerelease_type("alpha.0"), prerelease_number("alpha.0")),
            (1, 0)
        );
        assert_eq!(
            (prerelease_type("beta.2"), prerelease_number("beta.2")),
            (2, 2)
        );
        assert_eq!(
            (prerelease_type("rc.11"), prerelease_number("rc.11")),
            (3, 11)
        );
    }
}
