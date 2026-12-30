//! An ini file as Mod Settings reads it. What isn't changed is written back byte for byte.

pub struct Ini {
    /// The first is what comes before any section.
    sections: Vec<Section>,
    newline: &'static str,
}

#[derive(Default)]
struct Section {
    name: String,
    lines: Vec<Line>,
}

struct Line {
    /// With its line ending, and the lines that continue its value.
    raw: Vec<u8>,
    /// `None` for a header, a comment or a blank line.
    entry: Option<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// Quotes and escapes as in the file.
    pub value: String,
}

impl Ini {
    pub fn parse(contents: &[u8]) -> Self {
        let mut sections = vec![Section::default()];
        for raw in contents.split_inclusive(|byte| *byte == b'\n') {
            let text = String::from_utf8_lossy(raw);
            let text = text.trim_start_matches('\u{feff}');
            let trimmed = text.trim();
            let is_comment = trimmed.starts_with([';', '#']);
            let is_indented = text.starts_with([' ', '\t']);
            let section = sections.last_mut().expect("starts with one");

            if is_indented
                && !is_comment
                && !trimmed.is_empty()
                && section.continue_last_value(raw, trimmed)
            {
                continue;
            }
            let line = Line {
                raw: raw.into(),
                entry: if is_comment { None } else { entry_in(trimmed) },
            };
            match section_name_in(trimmed) {
                Some(name) => sections.push(Section {
                    name: name.into(),
                    lines: vec![Line {
                        entry: None,
                        ..line
                    }],
                }),
                None => section.lines.push(line),
            }
        }
        let has_crlf = contents.windows(2).any(|pair| pair == b"\r\n");
        Self {
            sections,
            newline: if has_crlf { "\r\n" } else { "\n" },
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.sections
            .iter()
            .flat_map(|section| &section.lines)
            .flat_map(|line| &line.raw)
            .copied()
            .collect()
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.sections.iter().any(|s| s.is_named(section))
    }

    pub fn entries(&self, section: &str) -> impl Iterator<Item = &Entry> {
        self.sections
            .iter()
            .filter(move |s| s.is_named(section))
            .flat_map(|s| &s.lines)
            .filter_map(|line| line.entry.as_ref())
    }

    pub fn value(&self, section: &str, name: &str) -> Option<&str> {
        self.entries(section)
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
            .map(|entry| entry.value.as_str())
    }

    pub fn remove(&mut self, section: &str, name: &str) {
        for section in self.sections.iter_mut().filter(|s| s.is_named(section)) {
            section.lines.retain(|line| {
                !line
                    .entry
                    .as_ref()
                    .is_some_and(|entry| entry.name.eq_ignore_ascii_case(name))
            });
        }
    }

    /// After the section's last entry. Adds the section when it's missing.
    pub fn add(&mut self, section: &str, entry: Entry) {
        let newline = self.newline;
        self.end_last_line();
        if !self.has_section(section) {
            self.add_section(section);
        }
        let line = Line {
            // An indented line continues the value.
            raw: format!(
                "{} = {}{newline}",
                entry.name,
                entry.value.replace('\n', &format!("{newline}  "))
            )
            .into(),
            entry: Some(entry),
        };
        let section = self
            .sections
            .iter_mut()
            .find(|s| s.is_named(section))
            .expect("added above");
        let after_last_entry = section
            .lines
            .iter()
            .rposition(|line| line.entry.is_some())
            .map_or(1, |last| last + 1);
        section.lines.insert(after_last_entry, line);
    }

    fn add_section(&mut self, name: &str) {
        let newline = self.newline;
        let ends_with_blank_line = self
            .sections
            .iter()
            .flat_map(|section| &section.lines)
            .next_back()
            .is_none_or(|line| line.raw.trim_ascii().is_empty());
        let separator = if ends_with_blank_line { "" } else { newline };
        self.sections.push(Section {
            name: name.into(),
            lines: vec![Line {
                raw: format!("{separator}[{name}]{newline}").into(),
                entry: None,
            }],
        });
    }

    fn end_last_line(&mut self) {
        let last_line = self
            .sections
            .iter_mut()
            .flat_map(|section| &mut section.lines)
            .next_back();
        if let Some(line) = last_line
            && !line.raw.ends_with(b"\n")
        {
            line.raw.extend(self.newline.bytes());
        }
    }
}

impl Section {
    /// As Mod Settings compares names.
    fn is_named(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// False without an entry to continue. Comments and blank lines between join the entry.
    fn continue_last_value(&mut self, raw: &[u8], text: &str) -> bool {
        let Some(last_entry) = self.lines.iter().rposition(|line| line.entry.is_some()) else {
            return false;
        };
        let between: Vec<u8> = self
            .lines
            .drain(last_entry + 1..)
            .flat_map(|line| line.raw)
            .collect();
        let line = &mut self.lines[last_entry];
        line.raw.extend(between);
        line.raw.extend(raw);
        if let Some(entry) = &mut line.entry {
            entry.value.push('\n');
            entry.value.push_str(without_comment(text));
        }
        true
    }
}

fn section_name_in(line: &str) -> Option<&str> {
    line.strip_prefix('[')?
        .split_once(']')
        .map(|(name, _)| name)
}

fn entry_in(line: &str) -> Option<Entry> {
    let (name, value) = line.split_once(['=', ':'])?;
    Some(Entry {
        name: name.trim_end().into(),
        value: without_comment(value.trim_start()).into(),
    })
}

/// A comment in a line starts with a `;` after a space.
fn without_comment(value: &str) -> &str {
    let comment = value
        .char_indices()
        .zip(value.chars().skip(1))
        .find(|((_, before), char)| before.is_whitespace() && *char == ';');
    match comment {
        Some(((start, _), _)) => value[..start].trim_end(),
        None => value,
    }
}
