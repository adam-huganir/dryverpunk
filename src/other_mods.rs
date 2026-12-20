//! Other driving mods that change what Dryverpunk works with, found from the records the
//! player's car uses (its vehicle, drive model, engine and drive helper records), not from file
//! names: a mod that adds its own copies of the records names them with its own prefix. The
//! plugin logs each one found and warns the player once a session (docs/using/other-mods.md).

/// A mod Dryverpunk knows, and what of it overlaps with Dryverpunk.
#[derive(Debug, PartialEq, Eq)]
pub struct OtherMod {
    pub name: &'static str,
    /// Record name prefixes that are the mod's own.
    prefixes: &'static [&'static str],
    /// What overlaps, for the warning and the log.
    pub overlap: &'static str,
}

/// The mods known so far.
pub const KNOWN: &[OtherMod] = &[OtherMod {
    name: "Authentic Shift",
    prefixes: &["AuthenticShift.", "AuthenticShiftShared."],
    // Its tuned drive models carry the game's uphill assist at 0.5 up to 20 degrees (G29,
    // 2026-12-18). What else of it overlaps (gears, engine) is still to be listed.
    overlap: "its own drive model, which has the game's uphill assist",
}];

/// The known mods whose records are among `records`, each once, in [`KNOWN`]'s order.
pub fn detect<'a>(records: impl IntoIterator<Item = &'a str>) -> Vec<&'static OtherMod> {
    let records: Vec<&str> = records.into_iter().map(str::trim).collect();
    KNOWN
        .iter()
        .filter(|m| {
            records
                .iter()
                .any(|r| m.prefixes.iter().any(|p| r.starts_with(p)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentic_shift_is_found_from_its_drive_model_records() {
        let found = detect([
            "Vehicle.v_sport2_quadra_type66_avenger_player",
            "AuthenticShiftShared.2078211515_1205939886_vehDriveModelData_tuned",
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Authentic Shift");
        assert_eq!(
            detect([" AuthenticShift.karahan_amg_gt63_vehDriveModelData_tuned"]).len(),
            1
        );
    }

    #[test]
    fn the_games_own_records_find_nothing() {
        assert!(
            detect([
                "Vehicle.v_sport2_quadra_type66_avenger_player",
                "DriveModel.Avenger"
            ])
            .is_empty()
        );
        assert!(detect([""]).is_empty());
        // A record that only mentions the name isn't the mod's.
        assert!(detect(["Vehicle.my_AuthenticShift_copy"]).is_empty());
    }
}
