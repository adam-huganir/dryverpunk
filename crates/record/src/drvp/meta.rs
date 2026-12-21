//! The meta chunk: a section per owner.

use serde::Serialize;
use serde_json::Value;

use super::Sink;
use super::json::Pairs;

/// The file's metadata, built a section at a time and written once.
pub struct Meta<'a> {
    sink: &'a Sink,
    sections: Vec<(&'static str, Value)>,
}

impl<'a> Meta<'a> {
    pub fn new(sink: &'a Sink) -> Self {
        Self {
            sink,
            sections: Vec::new(),
        }
    }

    /// Add `name`'s section; one that doesn't serialize is `null`.
    pub fn section(&mut self, name: &'static str, value: &impl Serialize) -> &mut Self {
        let value = serde_json::to_value(value).unwrap_or(Value::Null);
        self.sections.push((name, value));
        self
    }

    pub fn write(self) {
        self.sink.meta(&Pairs(&self.sections));
    }
}
