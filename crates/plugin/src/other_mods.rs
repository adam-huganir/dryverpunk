//! Other driving mods, recognised by the names of the TweakDB records a car uses.

struct OtherMod {
    name: &'static str,
    record_prefixes: &'static [&'static str],
}

const OTHER_MODS: &[OtherMod] = &[OtherMod {
    name: "Authentic Shift",
    record_prefixes: &["AuthenticShift.", "AuthenticShiftShared."],
}];

/// A record the car uses: `kind` is what it is to the car ("drive model").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarRecord<'a> {
    pub kind: &'a str,
    pub name: &'a str,
}

impl<'a> CarRecord<'a> {
    /// From `kind=name`.
    pub fn from_line(line: &'a str) -> Option<Self> {
        let (kind, name) = line.split_once('=')?;
        Some(Self { kind, name })
    }
}

/// Each known mod with records among the car's, and which ones.
pub fn mods_in<'a>(records: &[CarRecord<'a>]) -> Vec<(&'static str, Vec<CarRecord<'a>>)> {
    OTHER_MODS
        .iter()
        .filter_map(|other| {
            let is_theirs = |record: &CarRecord| {
                let mut prefixes = other.record_prefixes.iter();
                prefixes.any(|prefix| record.name.starts_with(prefix))
            };
            let theirs: Vec<_> = records.iter().copied().filter(is_theirs).collect();
            (!theirs.is_empty()).then_some((other.name, theirs))
        })
        .collect()
}

/// The log's lines, one per mod. `values`: what was read from the car's records.
pub fn log_lines(car: &str, records: &str, values: &str) -> Vec<String> {
    let records: Vec<_> = records.lines().filter_map(CarRecord::from_line).collect();
    mods_in(&records)
        .into_iter()
        .map(|(name, theirs)| {
            let theirs: Vec<_> = theirs
                .iter()
                .map(|record| format!("{} {}", record.kind, record.name))
                .collect();
            format!(
                "other mod: {name} on {car}: {}, {values}",
                theirs.join(", ")
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AVENGER: &str = "Vehicle.v_sport2_quadra_type66_avenger_player";
    const TUNED: &str = "AuthenticShiftShared.2078211515_1205939886_vehDriveModelData_tuned";

    #[test]
    fn a_known_mods_records_are_logged_with_the_cars_values() {
        let records = format!("vehicle={AVENGER}\ndrive model={TUNED}\nengine=Vehicle.Engine");
        assert_eq!(
            log_lines(AVENGER, &records, "uphill assist 0.5"),
            [format!(
                "other mod: Authentic Shift on {AVENGER}: drive model {TUNED}, uphill assist 0.5"
            )]
        );
    }

    #[test]
    fn a_car_without_a_known_mods_records_logs_nothing() {
        let records = format!("vehicle={AVENGER}\ndrive model=Vehicle.my_AuthenticShift.copy\n?");
        assert!(log_lines(AVENGER, &records, "uphill assist 0.5").is_empty());
        assert!(log_lines("", "", "").is_empty());
    }
}
