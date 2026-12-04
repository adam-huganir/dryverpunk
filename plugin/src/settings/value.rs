//! Setting values as text: parsing and clamping what the Mod Settings page sends, and writing a
//! value back.

use super::{Def, Kind};

/// A parsed value.
pub(super) enum Value {
    Float(f32),
    Int(i32),
    Bool(bool),
    Text(String),
}

impl Value {
    pub(super) fn text(&self) -> String {
        match self {
            Value::Float(v) => format!("{v}"),
            Value::Int(v) => v.to_string(),
            Value::Bool(v) => String::from(if *v { "1" } else { "0" }),
            Value::Text(s) => s.clone(),
        }
    }

    pub(super) fn into_value<T: FromValue>(self) -> T {
        T::from_value(self)
    }
}

impl From<f32> for Value {
    fn from(v: f32) -> Self {
        Value::Float(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<&String> for Value {
    fn from(v: &String) -> Self {
        Value::Text(v.clone())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Text(v)
    }
}

pub(super) trait FromValue {
    fn from_value(v: Value) -> Self;
}
impl FromValue for f32 {
    fn from_value(v: Value) -> Self {
        match v {
            Value::Float(f) => f,
            Value::Int(i) => i as f32,
            Value::Bool(b) => b as i32 as f32,
            Value::Text(_) => 0.0,
        }
    }
}
impl FromValue for i32 {
    fn from_value(v: Value) -> Self {
        match v {
            Value::Int(i) => i,
            Value::Float(f) => f.round() as i32,
            Value::Bool(b) => b as i32,
            Value::Text(_) => 0,
        }
    }
}
impl FromValue for bool {
    fn from_value(v: Value) -> Self {
        match v {
            Value::Bool(b) => b,
            Value::Int(i) => i != 0,
            Value::Float(f) => f != 0.0,
            Value::Text(s) => !s.is_empty(),
        }
    }
}
impl FromValue for String {
    fn from_value(v: Value) -> Self {
        v.text()
    }
}

/// Parse `text` for a setting and clamp it to the setting's range. A decimal comma (from a
/// locale) reads as a point; a choice accepts its index or its name.
pub(super) fn parse(def: &Def, text: &str) -> Option<Value> {
    if let Kind::Text { max_length } = def.kind {
        let cleaned: String = text
            .trim()
            .chars()
            .filter(|&c| c != '\r' && c != '\n')
            .take(max_length as usize)
            .collect();
        return Some(Value::Text(cleaned));
    }
    let text = text.trim().replace(',', ".");
    let number = || text.parse::<f32>().ok().filter(|v| v.is_finite());
    Some(match def.kind {
        Kind::Float { min, max } => Value::Float(number()?.clamp(min, max)),
        Kind::Int { min, max } => Value::Int((number()?.round() as i32).clamp(min, max)),
        Kind::Bool => Value::Bool(match text.as_str() {
            "1" | "true" => true,
            "0" | "false" => false,
            _ => return None,
        }),
        Kind::Choice(names) => {
            let index = match names.iter().position(|n| *n == text) {
                Some(i) => i as i32,
                None => number()?.round() as i32,
            };
            Value::Int(index.clamp(0, names.len() as i32 - 1))
        }
        // EInputKey values past 254 (pad, touch, mouse axes) aren't keyboard keys: none.
        Kind::Key => Value::Int(
            Some(number()?.round() as i32)
                .filter(|k| (1..=254).contains(k))
                .unwrap_or(0),
        ),
        Kind::Text { .. } => unreachable!(),
    })
}
