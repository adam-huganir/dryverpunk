use std::collections::HashMap;

/// The id given once the table is full.
pub const STR_OVERFLOW: u16 = u16::MAX;

/// The file's string table, which row text columns refer to. Id `0` is `""`.
#[derive(Debug, Default)]
pub struct Strings {
    ids: HashMap<String, u16>,
    /// Not yet written to the file.
    pending: Vec<(u16, String)>,
}

impl Strings {
    pub fn id(&mut self, s: &str) -> u16 {
        if s.is_empty() {
            return 0;
        }
        if let Some(&id) = self.ids.get(s) {
            return id;
        }
        let next = self.ids.len() + 1;
        if next >= usize::from(STR_OVERFLOW) {
            return STR_OVERFLOW;
        }
        let id = next as u16;
        self.ids.insert(s.to_owned(), id);
        self.pending.push((id, s.to_owned()));
        id
    }

    pub fn take_pending(&mut self) -> Vec<(u16, String)> {
        std::mem::take(&mut self.pending)
    }
}
