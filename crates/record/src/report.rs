//! Bug reports: the newest recording and log in their folders, and a zip of them
//! (`dryverpunk-report-<unix>.zip`).

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// The newest file in `dir` whose name starts with `prefix` and ends with `suffix`.
pub fn newest(dir: &Path, prefix: &str, suffix: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(prefix) && name.ends_with(suffix)
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path)
}

/// Zip `files` into `dryverpunk-report-<unix>.zip` in `out_dir`. A recording still open goes
/// in as written so far (it reads up to its last whole chunk).
pub fn make(files: &[PathBuf], out_dir: &Path) -> Result<PathBuf, String> {
    let files = files
        .iter()
        .map(|path| read(path))
        .collect::<Result<Vec<_>, _>>()?;
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = out_dir.join(format!("dryverpunk-report-{unix}.zip"));
    let zip = bundle(&files).map_err(|e| format!("couldn't build the zip: {e}"))?;
    fs::write(&path, zip).map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
    Ok(path)
}

/// `.drvp` is already compressed, so it's stored.
fn bundle(files: &[(String, Vec<u8>)]) -> zip::result::ZipResult<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        let method = if name.ends_with(".drvp") {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(method),
        )?;
        zip.write_all(data)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// A file's name and contents.
fn read(path: &Path) -> Result<(String, Vec<u8>), String> {
    let name = path
        .file_name()
        .map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
    let data = fs::read(path).map_err(|e| format!("couldn't read {name}: {e}"))?;
    Ok((name, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_picks_the_latest_match() {
        let dir =
            std::env::temp_dir().join(format!("dryverpunk-report-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("telemetry-1.drvp");
        let new = dir.join("telemetry-2.drvp");
        fs::write(&old, b"a").unwrap();
        fs::write(dir.join("notes.txt"), b"x").unwrap();
        fs::write(&new, b"b").unwrap();
        let earlier = SystemTime::now() - std::time::Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(earlier)
            .unwrap();
        assert_eq!(newest(&dir, "telemetry-", ".drvp"), Some(new));
        assert_eq!(newest(&dir, "memscan-", ".bin"), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bundle_reads_back() {
        let log = "a log line\n".repeat(200).into_bytes();
        let files = [
            ("plugin.log".to_owned(), log.clone()),
            ("telemetry-1.drvp".to_owned(), vec![7; 64]),
        ];
        let mut zip = zip::ZipArchive::new(Cursor::new(bundle(&files).unwrap())).unwrap();
        for (name, data) in &files {
            let mut file = zip.by_name(name).unwrap();
            let mut read = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut read).unwrap();
            assert_eq!(&read, data);
        }
        assert_eq!(
            zip.by_name("telemetry-1.drvp").unwrap().compression(),
            CompressionMethod::Stored
        );
    }
}
