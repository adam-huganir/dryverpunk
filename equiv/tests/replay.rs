//! Recording replay: real drives in `equiv/recordings/` fed through old and new. Each module's
//! replay check joins this file once its rewrite exists; until then it only checks that every
//! recording in the folder parses, so a bad file shows up before it's relied on.

#[test]
fn every_recording_parses_whole() {
    for (path, file) in equiv::recordings::all() {
        assert!(file.complete, "{} was cut short", path.display());
        assert!(
            !file.schemas.is_empty(),
            "{} has no streams",
            path.display()
        );
    }
}
