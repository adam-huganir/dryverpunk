//! The small JSON writers the `.drvp` schema and metadata chunks use (no serde in the core
//! crate).

use std::fmt::Write as _;

/// `input` as a quoted JSON string.
pub fn str(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn opt_str(v: Option<&str>) -> String {
    v.map_or_else(|| "null".into(), str)
}

pub fn opt_usize(v: Option<usize>) -> String {
    v.map_or_else(|| "null".into(), |n| n.to_string())
}

/// A number, or `null` when it isn't finite.
pub fn f32(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".into()
    }
}

/// A number, or `null` when it isn't finite.
pub fn f64(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".into()
    }
}

pub fn opt_f32(v: Option<f32>) -> String {
    v.map_or_else(|| "null".into(), f32)
}

pub fn f32_slice(values: &[f32]) -> String {
    let mut out = String::from("[");
    for (i, &v) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&f32(v));
    }
    out.push(']');
    out
}

pub fn str_slice<S: AsRef<str>>(values: &[S]) -> String {
    let mut out = String::from("[");
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&str(v.as_ref()));
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn escapes_strings() {
        assert_eq!(super::str("a\"b\\c\n\u{1}"), "\"a\\\"b\\\\c\\n\\u0001\"");
        assert_eq!(super::f32(f32::NAN), "null");
        assert_eq!(super::str_slice(&["x", "y"]), "[\"x\",\"y\"]");
    }
}
