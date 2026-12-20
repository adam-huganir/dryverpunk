//! Writing frames through ffmpeg (which must be on the PATH): a ProRes 4444 `.mov` with alpha or a
//! PNG sequence for video editors, or the overlay burned onto footage.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

pub enum Output {
    /// ProRes 4444 with alpha.
    Mov(PathBuf),
    /// An image2 pattern such as `frames/%05d.png`.
    PngSequence(PathBuf),
    /// The footage with the overlay drawn on it.
    Burn {
        footage: PathBuf,
        out: PathBuf,
        x: u32,
        y: u32,
        crf: u8,
    },
}

pub struct Encoder {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl Encoder {
    pub fn start(output: &Output, width: u32, height: u32, fps: f64) -> Result<Self, String> {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
        if let Output::Burn { footage, .. } = output {
            cmd.arg("-i").arg(footage);
        }
        cmd.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
            .arg(format!("{width}x{height}"))
            .arg("-framerate")
            .arg(format!("{fps}"))
            .args(["-i", "-"]);
        match output {
            Output::Mov(path) => {
                cmd.args([
                    "-c:v",
                    "prores_ks",
                    "-profile:v",
                    "4444",
                    "-pix_fmt",
                    "yuva444p10le",
                    "-vendor",
                    "apl0",
                ])
                .arg(path);
            }
            Output::PngSequence(pattern) => {
                cmd.args(["-c:v", "png", "-pix_fmt", "rgba", "-f", "image2"])
                    .arg(pattern);
            }
            Output::Burn { out, x, y, crf, .. } => {
                cmd.arg("-filter_complex")
                    .arg(format!(
                        "[0:v][1:v]overlay=x={x}:y={y}:eof_action=pass:format=auto[v]"
                    ))
                    .args([
                        "-map", "[v]", "-map", "0:a?", "-c:a", "copy", "-c:v", "libx264",
                        "-preset", "medium",
                    ])
                    .args(["-crf", &crf.to_string(), "-pix_fmt", "yuv420p"])
                    .arg(out);
            }
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("can't run ffmpeg: {e}"))?;
        let stdin = child.stdin.take();
        Ok(Encoder { child, stdin })
    }

    pub fn write(&mut self, rgba: &[u8]) -> Result<(), String> {
        let stdin = self.stdin.as_mut().ok_or("ffmpeg's input is closed")?;
        stdin
            .write_all(rgba)
            .map_err(|e| format!("ffmpeg stopped taking frames: {e}"))
    }

    pub fn finish(mut self) -> Result<(), String> {
        drop(self.stdin.take());
        let status = self.child.wait().map_err(|e| format!("ffmpeg: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("ffmpeg failed ({status})"))
        }
    }
}

/// What the overlay needs to know about footage.
pub struct Footage {
    pub fps: f64,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
}

pub fn probe(path: &Path) -> Result<Footage, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .arg("stream=r_frame_rate,width,height:format=duration")
        .args(["-of", "json"])
        .arg(path)
        .output()
        .map_err(|e| format!("can't run ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffprobe: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("ffprobe output: {e}"))?;
    let stream = &json["streams"][0];
    let rate = stream["r_frame_rate"].as_str().unwrap_or("");
    let fps = match rate.split_once('/') {
        Some((n, d)) => n.parse::<f64>().unwrap_or(0.0) / d.parse::<f64>().unwrap_or(1.0),
        None => rate.parse().unwrap_or(0.0),
    };
    let duration = json["format"]["duration"]
        .as_str()
        .and_then(|d| d.parse().ok())
        .unwrap_or(0.0);
    let dim = |k: &str| stream[k].as_u64().unwrap_or(0) as u32;
    if !(fps > 0.0 && duration > 0.0) {
        return Err(format!("{}: no video frame rate or length", path.display()));
    }
    Ok(Footage {
        fps,
        duration,
        width: dim("width"),
        height: dim("height"),
    })
}
