//! The numbers and names in the recordings.

use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::stall::StallCause;

#[test]
fn each_code_is_its_names_place() {
    for (cause, name) in [
        (None, "none"),
        (Some(StallCause::Speed), "speed"),
        (Some(StallCause::StoppedInGear), "stopped_in_gear"),
        (Some(StallCause::Clutch), "clutch"),
        (Some(StallCause::WrongWay), "wrong_way"),
        (Some(StallCause::NoClutch), "no_clutch"),
        (Some(StallCause::SwitchedOff), "switched_off"),
    ] {
        assert_eq!(
            StallCause::NAMES[usize::from(StallCause::code(cause))],
            name
        );
    }
    for (refused, name) in [
        (None, "none"),
        (Some(Refused::OverRev), "over_rev"),
        (Some(Refused::NoClutch), "no_clutch"),
        (Some(Refused::RollingForward), "rolling_forward"),
    ] {
        assert_eq!(Refused::NAMES[usize::from(Refused::code(refused))], name);
    }
    assert_eq!(EngineState::Running.name(), "running");
}
