//! Migrates the settings Mod Settings has saved, before it reads them. A setting removed from
//! `schema.rs` or moved to the other page needs nothing here.

use std::path::Path;
use std::sync::Mutex;

use dryverpunk_plumbing::paths;
use dryverpunk_plumbing::saved_settings::{Error, Location, Migration, Outcome, SavedSettings};
use red4ext_rs::SdkEnv;
use semver::Version;

use super::{Page, SCHEMA};
use crate::log::{info, warn};

/// By field name, as in Mod Settings' file. Oldest first.
const MIGRATIONS: &[Migration] = &[Migration::renamed("rev_lights_experimental", "rev_lights")];

static WARNING: Mutex<String> = Mutex::new(String::new());

/// Once, when the plugin loads.
pub fn run(env: &SdkEnv) {
    match migrate(&paths::mod_settings_ini()) {
        Ok(Outcome::NothingSaved | Outcome::UpToDate) => {}
        Ok(Outcome::SavedByNewerVersion(version)) => warn!(
            env,
            "the saved settings are from a newer version, {version}: not changed"
        ),
        Ok(Outcome::Migrated { changes, backup }) => {
            for change in changes {
                info!(env, "saved settings: {change}");
            }
            info!(env, "saved settings backed up to {}", backup.display());
        }
        Err(error) => {
            warn!(env, "saved settings not updated: {error}");
            *WARNING.lock().unwrap_or_else(|e| e.into_inner()) =
                "Dryverpunk could not update your saved settings, so some may be back at their \
                 defaults. The RED4ext log says why."
                    .into();
        }
    }
}

/// For the player, empty when all went well.
pub fn warning() -> String {
    WARNING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn migrate(file: &Path) -> Result<Outcome, Error> {
    let current: Vec<Location> = SCHEMA
        .iter()
        .map(|setting| Location {
            section: setting.page.class_name(),
            name: setting.field,
        })
        .collect();
    SavedSettings {
        mod_name: "Dryverpunk",
        version: Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo checks it"),
        sections: &Page::ALL.map(Page::class_name),
        current: &current,
        migrations: MIGRATIONS,
    }
    .migrate(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_names_lead_to_a_current_setting() {
        let is_current = |name: &str| SCHEMA.iter().any(|setting| setting.field == name);
        for (i, migration) in MIGRATIONS.iter().enumerate() {
            assert!(!is_current(migration.from), "{} is current", migration.from);
            let renamed_again = MIGRATIONS[i + 1..].iter().any(|m| m.from == migration.to);
            assert!(
                is_current(migration.to) || renamed_again,
                "{} isn't a setting",
                migration.to
            );
        }
    }
}
