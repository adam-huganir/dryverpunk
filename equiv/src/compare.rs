//! Comparing old and new outputs. Exact by default: the rewrite must give the same bits.
//! Use [`close`] only where reordered float arithmetic justifies it, and say why at the call.

use std::fmt::Debug;

/// Whether two values print the same with `{:?}`. Rust prints floats with the shortest text
/// that reads back to the same bits, so for structs of floats, integers, enums and options
/// this is a bit-exact comparison, and it needs no `PartialEq` on the old types.
pub fn same_debug<A: Debug, B: Debug>(old: &A, new: &B) -> Result<(), String> {
    let (a, b) = (format!("{old:#?}"), format!("{new:#?}"));
    if a == b {
        return Ok(());
    }
    // Report the first line that differs: whole structs are long.
    let line = a
        .lines()
        .zip(b.lines())
        .enumerate()
        .find(|(_, (x, y))| x != y)
        .map_or_else(
            || "(one is longer)".to_owned(),
            |(i, (x, y))| format!("line {}: old `{}`, new `{}`", i + 1, x.trim(), y.trim()),
        );
    Err(format!(
        "outputs differ at {line}\n--- old\n{a}\n--- new\n{b}"
    ))
}

/// Assert [`same_debug`], with `context` (the input, the tick) in the failure message.
#[track_caller]
pub fn assert_same<A: Debug, B: Debug>(old: &A, new: &B, context: impl Debug) {
    if let Err(diff) = same_debug(old, new) {
        panic!("{diff}\n--- context\n{context:#?}");
    }
}

/// Whether two floats agree to `ulps` units in the last place (NaN equals NaN, and +0 equals
/// -0). For a result whose arithmetic the rewrite reordered on purpose.
pub fn close(old: f32, new: f32, ulps: u32) -> bool {
    if old.is_nan() || new.is_nan() {
        return old.is_nan() && new.is_nan();
    }
    if old == new {
        return true;
    }
    if old.is_sign_positive() != new.is_sign_positive() {
        return false;
    }
    old.to_bits().abs_diff(new.to_bits()) <= ulps
}

/// Assert byte-identical output, reporting the first differing offset.
#[track_caller]
pub fn assert_same_bytes(old: &[u8], new: &[u8], what: &str) {
    if old == new {
        return;
    }
    let at = old.iter().zip(new).position(|(a, b)| a != b);
    match at {
        Some(i) => panic!(
            "{what}: bytes differ at offset {i}: old {:#04x}, new {:#04x} (lengths {} and {})",
            old[i],
            new[i],
            old.len(),
            new.len()
        ),
        None => panic!(
            "{what}: lengths differ: old {}, new {}",
            old.len(),
            new.len()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_comparison_is_bit_exact() {
        assert!(same_debug(&0.1f32, &0.1f32).is_ok());
        assert!(same_debug(&0.1f32, &f32::from_bits(0.1f32.to_bits() + 1)).is_err());
        assert!(same_debug(&Some(1.5f32), &Some(1.5f32)).is_ok());
    }

    #[test]
    fn close_counts_ulps() {
        let x = 1.0f32;
        let next = f32::from_bits(x.to_bits() + 1);
        assert!(!close(x, next, 0));
        assert!(close(x, next, 1));
        assert!(close(0.0, -0.0, 0));
        assert!(close(f32::NAN, f32::NAN, 0));
        assert!(!close(1.0, -1.0, 4));
    }
}
