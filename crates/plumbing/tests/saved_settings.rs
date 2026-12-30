//! Migrating settings in Mod Settings' file.

use std::fs;
use std::path::{Path, PathBuf};

use dryverpunk_plumbing::saved_settings::{
    Change, Error, Location, Migration, Outcome, SavedSettings,
};

const CURRENT: &[Location] = &[
    Location {
        section: "MainPage",
        name: "gain",
    },
    Location {
        section: "MainPage",
        name: "lights",
    },
    Location {
        section: "AdvancedPage",
        name: "bind",
    },
    Location {
        section: "AdvancedPage",
        name: "range_deg",
    },
];

const MIGRATIONS: &[Migration] = &[
    Migration::renamed("lamps", "test_lights"),
    Migration::renamed("test_lights", "lights"),
    Migration::converted("range_turns", "range_deg", |turns| {
        let turns: f32 = turns.parse().ok()?;
        Some(format!("{:.1}", turns * 360.0))
    }),
];

/// A folder of its own, deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("saved_settings_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("user.ini")
    }

    fn save(&self, contents: &str) {
        fs::write(self.file(), contents).unwrap();
    }

    fn saved(&self) -> String {
        fs::read_to_string(self.file()).unwrap()
    }

    fn file_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn migrate_to(version: &str, file: &Path) -> Result<Outcome, Error> {
    SavedSettings {
        mod_name: "MyMod",
        version: version.parse().unwrap(),
        sections: &["MainPage", "AdvancedPage"],
        current: CURRENT,
        migrations: MIGRATIONS,
    }
    .migrate(file)
}

/// The file after migrating to 2.0.0, without the version section at its end.
fn migrated(name: &str, contents: &str) -> (String, Vec<Change>) {
    let folder = Folder::new(name);
    folder.save(contents);
    let changes = match migrate_to("2.0.0", &folder.file()).unwrap() {
        Outcome::Migrated { changes, .. } => changes,
        Outcome::UpToDate => Vec::new(),
        outcome => panic!("{outcome:?}"),
    };
    let saved = folder.saved();
    let settings = saved
        .strip_suffix("[MyMod]\nsettings_version = 2.0.0\n")
        .unwrap_or_else(|| panic!("no version in {saved}"));
    (settings.into(), changes)
}

#[test]
fn a_removed_setting_is_deleted() {
    let (saved, changes) = migrated("removed", "[MainPage]\ngain = 0.5\nold = 1\n\n");
    assert_eq!(saved, "[MainPage]\ngain = 0.5\n\n");
    assert_eq!(changes, [Change::Deleted("old".into())]);
}

#[test]
fn a_renamed_setting_keeps_its_value() {
    for old_name in ["lamps", "test_lights", "Test_Lights"] {
        let (saved, changes) = migrated("renamed", &format!("[MainPage]\n{old_name} = true\n\n"));
        assert_eq!(saved, "[MainPage]\nlights = true\n\n");
        let renamed = Change::Renamed {
            from: old_name.into(),
            to: "lights",
        };
        assert_eq!(changes, [renamed]);
    }
}

#[test]
fn a_value_can_be_converted_or_dropped() {
    let (saved, _) = migrated("converted", "[AdvancedPage]\nrange_turns = 2.5\n\n");
    assert_eq!(saved, "[AdvancedPage]\nrange_deg = 900.0\n\n");
    let (saved, changes) = migrated("dropped", "[AdvancedPage]\nrange_turns = many\n\n");
    assert_eq!(saved, "[AdvancedPage]\n\n");
    assert_eq!(changes, [Change::Deleted("range_turns".into())]);
}

#[test]
fn a_setting_moves_to_its_page() {
    let (saved, changes) = migrated(
        "moved",
        "[AdvancedPage]\ngain = 0.5\nbind = \"A\"\n\n[MainPage]\nlights = true\n\n",
    );
    assert_eq!(
        saved,
        "[AdvancedPage]\nbind = \"A\"\n\n[MainPage]\nlights = true\ngain = 0.5\n\n"
    );
    assert_eq!(changes, [Change::MovedToOtherPage("gain")]);

    let (saved, _) = migrated("new page", "[AdvancedPage]\ngain = 0.5\n");
    assert_eq!(saved, "[AdvancedPage]\n\n[MainPage]\ngain = 0.5\n\n");
}

#[test]
fn the_new_name_wins_over_the_old_one() {
    let (saved, changes) = migrated("both", "[MainPage]\ntest_lights = true\nlights = false\n\n");
    assert_eq!(saved, "[MainPage]\nlights = false\n\n");
    assert_eq!(changes, [Change::AlreadySaved("test_lights".into())]);
}

#[test]
fn everything_else_stays_byte_for_byte() {
    let folder = Folder::new("bytes");
    let other_mod = b"; a comment\r\n[OtherMod]\r\nlamps = \xE9\xFF ; note\r\n\told = 1\r\n\r\n";
    let ours = b"[mainpage]\r\nGAIN=0.5\r\n";
    let removed = b"old = first\r\n\r\n  second = line\r\n";
    let after = b"\r\n[Last]\r\nold : 2";
    fs::write(
        folder.file(),
        [&other_mod[..], ours, removed, after].concat(),
    )
    .unwrap();
    migrate_to("2.0.0", &folder.file()).unwrap();
    let version = b"\r\n\r\n[MyMod]\r\nsettings_version = 2.0.0\r\n";
    assert_eq!(
        fs::read(folder.file()).unwrap(),
        [&other_mod[..], ours, after, version].concat()
    );
}

#[test]
fn a_value_over_two_lines_moves_whole() {
    let (saved, _) = migrated(
        "two lines",
        "[MainPage]\nbind = one\n  two\n\n[AdvancedPage]\n",
    );
    assert_eq!(saved, "[MainPage]\n\n[AdvancedPage]\nbind = one\n  two\n\n");
}

#[test]
fn the_backup_has_the_version_that_saved_the_file() {
    let folder = Folder::new("backup");
    let old = "[MainPage]\nold = 1\n";
    folder.save(old);
    migrate_to("2.0.0", &folder.file()).unwrap();
    let first = "user.ini.mymod.before-v2.0.0.bak";
    assert_eq!(folder.file_names(), ["user.ini", first]);
    assert_eq!(fs::read_to_string(folder.0.join(first)).unwrap(), old);

    // Never over an earlier backup.
    for backup in ["user.ini.mymod.v2.0.0.bak", "user.ini.mymod.v2.0.0.2.bak"] {
        let older = folder
            .saved()
            .replace("[MainPage]\n", "[MainPage]\nold = 2\n");
        folder.save(&older);
        let Outcome::Migrated { backup: path, .. } = migrate_to("2.0.0", &folder.file()).unwrap()
        else {
            panic!("nothing migrated");
        };
        assert_eq!(path, folder.0.join(backup));
        assert_eq!(fs::read_to_string(path).unwrap(), older);
    }
}

#[test]
fn a_new_version_is_saved_without_a_backup() {
    let folder = Folder::new("version");
    folder.save("[MainPage]\ngain = 0.5\n");
    for version in ["2.0.0-alpha.1", "2.0.0", "2.0.0"] {
        let outcome = migrate_to(version, &folder.file()).unwrap();
        assert_eq!(outcome, Outcome::UpToDate);
        assert_eq!(
            folder.saved(),
            format!("[MainPage]\ngain = 0.5\n\n[MyMod]\nsettings_version = {version}\n")
        );
    }
    assert_eq!(folder.file_names(), ["user.ini"]);
}

#[test]
fn a_newer_versions_file_is_left_alone() {
    let folder = Folder::new("newer");
    let newer = "[MainPage]\nfrom_the_future = 1\n\n[MyMod]\nsettings_version = 2.1.0\n";
    folder.save(newer);
    let outcome = migrate_to("2.0.0", &folder.file()).unwrap();
    assert_eq!(
        outcome,
        Outcome::SavedByNewerVersion("2.1.0".parse().unwrap())
    );
    assert_eq!(folder.saved(), newer);
}

#[test]
fn a_file_without_the_mods_settings_is_left_alone() {
    let folder = Folder::new("not ours");
    let outcome = migrate_to("2.0.0", &folder.file()).unwrap();
    assert_eq!(outcome, Outcome::NothingSaved);
    assert_eq!(folder.file_names(), [""; 0]);

    folder.save("[OtherMod]\nold = 1\n");
    let outcome = migrate_to("2.0.0", &folder.file()).unwrap();
    assert_eq!(outcome, Outcome::NothingSaved);
    assert_eq!(folder.saved(), "[OtherMod]\nold = 1\n");
}

#[test]
fn a_file_that_cant_be_written_stays() {
    let folder = Folder::new("read only");
    let old = "[MainPage]\nold = 1\n";
    folder.save(old);
    let set_read_only = |read_only| {
        let mut permissions = fs::metadata(folder.file()).unwrap().permissions();
        permissions.set_readonly(read_only);
        fs::set_permissions(folder.file(), permissions).unwrap();
    };
    set_read_only(true);
    let result = migrate_to("2.0.0", &folder.file());
    let saved = folder.saved();
    set_read_only(false);
    assert!(matches!(result, Err(Error::Write(..))), "{result:?}");
    assert_eq!(saved, old);
    assert!(
        !folder
            .file_names()
            .contains(&"user.ini.new-settings".into())
    );
}
