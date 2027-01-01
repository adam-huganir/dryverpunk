//! Brings the settings saved in Mod Settings' file up to this version's names and pages, before
//! Mod Settings reads them. Mod Settings keeps every line it doesn't know, so old ones never go
//! away by themselves.

mod ini;

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use semver::Version;

use ini::{Entry, Ini};

const VERSION_NAME: &str = "settings_version";

/// A setting's name in the file changed. With another meaning it needs another name too, so an
/// old name always means a value from before the change.
pub struct Migration {
    pub from: &'static str,
    pub to: &'static str,
    /// `None` drops the value.
    convert: fn(&str) -> Option<String>,
}

impl Migration {
    pub const fn renamed(from: &'static str, to: &'static str) -> Self {
        Self::converted(from, to, |value| Some(value.into()))
    }

    /// `convert` gets the value as in the file, a text with its quotes.
    pub const fn converted(
        from: &'static str,
        to: &'static str,
        convert: fn(&str) -> Option<String>,
    ) -> Self {
        Self { from, to, convert }
    }
}

/// Where a current setting is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    /// The page's class.
    pub section: &'static str,
    pub name: &'static str,
}

/// One mod's saved settings.
pub struct SavedSettings<'a> {
    /// Its version is saved in a section with this name.
    pub mod_name: &'a str,
    pub version: Version,
    /// Every one of the mod's, current settings in it or not. Others are left alone.
    pub sections: &'a [&'static str],
    pub current: &'a [Location],
    /// Oldest first, so a name can change more than once.
    pub migrations: &'a [Migration],
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// None of the mod's settings are saved yet.
    NothingSaved,
    /// Left alone, so nothing is lost by trying an older version.
    SavedByNewerVersion(Version),
    UpToDate,
    Migrated {
        changes: Vec<Change>,
        backup: PathBuf,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Renamed {
        from: String,
        to: &'static str,
    },
    MovedToOtherPage(&'static str),
    /// Not a setting any more, or its value has no meaning any more.
    Deleted(String),
    /// The setting is already saved where it belongs.
    AlreadySaved(String),
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Renamed { from, to } => write!(f, "{from} is now {to}"),
            Self::MovedToOtherPage(name) => write!(f, "{name} moved to its new page"),
            Self::Deleted(name) => write!(f, "{name} deleted"),
            Self::AlreadySaved(name) => write!(f, "{name} deleted, its new place has a value"),
        }
    }
}

/// The file is as it was.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read {0}: {1}")]
    Read(PathBuf, io::Error),
    #[error("{0} is a link")]
    Link(PathBuf),
    #[error("could not back up to {0}: {1}")]
    Backup(PathBuf, io::Error),
    #[error("could not write {0}: {1}")]
    Write(PathBuf, io::Error),
}

impl SavedSettings<'_> {
    /// Backs the file up before it changes a setting, but not to only update the version.
    pub fn migrate(&self, file: &Path) -> Result<Outcome, Error> {
        let contents = match fs::read(file) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Outcome::NothingSaved);
            }
            Err(error) => return Err(Error::Read(file.into(), error)),
        };
        let mut ini = Ini::parse(&contents);
        if !self.sections.iter().any(|section| ini.has_section(section)) {
            return Ok(Outcome::NothingSaved);
        }
        let saved_version = ini
            .value(self.mod_name, VERSION_NAME)
            .and_then(|version| Version::parse(version).ok());
        if let Some(saved_version) = &saved_version
            && *saved_version > self.version
        {
            return Ok(Outcome::SavedByNewerVersion(saved_version.clone()));
        }

        let changes = self.update_entries(&mut ini);
        if changes.is_empty() && saved_version.as_ref() == Some(&self.version) {
            return Ok(Outcome::UpToDate);
        }
        ini.remove(self.mod_name, VERSION_NAME);
        ini.add(
            self.mod_name,
            Entry {
                name: VERSION_NAME.into(),
                value: self.version.to_string(),
            },
        );

        if file.is_symlink() {
            return Err(Error::Link(file.into()));
        }
        if changes.is_empty() {
            replace(file, &ini.to_bytes())?;
            return Ok(Outcome::UpToDate);
        }
        let backup = self.back_up(file, saved_version.as_ref())?;
        replace(file, &ini.to_bytes())?;
        Ok(Outcome::Migrated { changes, backup })
    }

    fn update_entries(&self, ini: &mut Ini) -> Vec<Change> {
        let mut changes = Vec::new();
        for section in self.sections {
            let entries: Vec<Entry> = ini.entries(section).cloned().collect();
            for entry in entries {
                let Some((location, value)) = self.current_place(&entry) else {
                    ini.remove(section, &entry.name);
                    changes.push(Change::Deleted(entry.name));
                    continue;
                };
                let same_name = entry.name.eq_ignore_ascii_case(location.name);
                if same_name && location.section == *section {
                    continue;
                }
                ini.remove(section, &entry.name);
                if ini.value(location.section, location.name).is_some() {
                    changes.push(Change::AlreadySaved(entry.name));
                    continue;
                }
                ini.add(
                    location.section,
                    Entry {
                        name: location.name.into(),
                        value,
                    },
                );
                changes.push(if same_name {
                    Change::MovedToOtherPage(location.name)
                } else {
                    Change::Renamed {
                        from: entry.name,
                        to: location.name,
                    }
                });
            }
        }
        changes
    }

    /// Where a saved value belongs now, and what it is there. `None` when nowhere.
    fn current_place(&self, saved: &Entry) -> Option<(Location, String)> {
        let mut entry = saved.clone();
        for migration in self.migrations {
            if entry.name.eq_ignore_ascii_case(migration.from) {
                entry = Entry {
                    name: migration.to.into(),
                    value: (migration.convert)(&entry.value)?,
                };
            }
        }
        self.current
            .iter()
            .find(|location| location.name.eq_ignore_ascii_case(&entry.name))
            .map(|location| (*location, entry.value))
    }

    /// Next to the file, named for the version that saved it. Never over another backup.
    fn back_up(&self, file: &Path, saved_version: Option<&Version>) -> Result<PathBuf, Error> {
        let version = match saved_version {
            Some(version) => format!("v{version}"),
            None => format!("before-v{}", self.version),
        };
        let mod_name = self.mod_name.to_lowercase();
        let backup = (1..)
            .map(|n| match n {
                1 => format!(".{mod_name}.{version}.bak"),
                n => format!(".{mod_name}.{version}.{n}.bak"),
            })
            .map(|suffix| with_suffix(file, &suffix))
            .find(|path| path.symlink_metadata().is_err())
            .expect("one is free");
        match fs::copy(file, &backup) {
            Ok(_) => Ok(backup),
            Err(error) => Err(Error::Backup(backup, error)),
        }
    }
}

/// As in the file. `None` when it isn't saved or the file can't be read.
pub fn saved_value(file: &Path, location: Location) -> Option<String> {
    let ini = Ini::parse(&fs::read(file).ok()?);
    ini.value(location.section, location.name).map(Into::into)
}

/// In one step, so the file is never half written.
fn replace(file: &Path, contents: &[u8]) -> Result<(), Error> {
    let new_file = with_suffix(file, ".new-settings");
    let result = fs::write(&new_file, contents).and_then(|()| fs::rename(&new_file, file));
    result.map_err(|error| {
        let _ = fs::remove_file(&new_file);
        Error::Write(file.into(), error)
    })
}

fn with_suffix(file: &Path, suffix: &str) -> PathBuf {
    let mut path = OsString::from(file);
    path.push(suffix);
    path.into()
}
