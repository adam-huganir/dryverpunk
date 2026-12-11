//! `dryverpunk-overlay`: renders the force feedback overlay from a recording, as video for an
//! editor (ProRes 4444 with alpha, or PNGs) or burned onto gameplay footage with ffmpeg.

mod draw;
mod encode;
mod input;
mod raster;
mod recording;
mod timeline;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;

use crate::draw::{Layout, Moment, PANEL_H};
use crate::encode::{Encoder, Output};
use crate::raster::{Rasterizer, straight_rgba};
use crate::timeline::Timeline;

/// Render the force feedback overlay from a recording.
///
/// Examples:
///   dryverpunk-overlay drive.csv --still 53.7 -o look.png
///   dryverpunk-overlay drive.csv -o overlay.mov
///   dryverpunk-overlay drive.drvp --burn gameplay.mp4 --offset 12.5 -o with-overlay.mp4
///   dryverpunk-overlay drive.drvp --burn gameplay.mp4 --sync 3.2 -o with-overlay.mp4
#[derive(Parser)]
#[command(verbatim_doc_comment)]
struct Args {
    /// The recording: `.drvp` (the plugin's recording), `.json` (the overlay's own format) or
    /// `.csv` (the CET mod's telemetry CSV).
    input: PathBuf,
    /// Where to write: a `.mov` (ProRes 4444 with alpha), a PNG pattern such as `frames/%05d.png`,
    /// a `.png` with `--still`, or the finished video with `--burn`.
    #[arg(short, long)]
    out: PathBuf,
    /// Footage to draw the overlay onto. Its frame rate and length set the render.
    #[arg(long)]
    burn: Option<PathBuf>,
    /// Render one frame, at this recording time in seconds, to a PNG.
    #[arg(long, allow_hyphen_values = true)]
    still: Option<f64>,
    /// Recording time, seconds, at the start of the footage (with `--burn`). Negative when the
    /// recording starts after the footage.
    #[arg(
        long,
        default_value_t = 0.0,
        allow_hyphen_values = true,
        conflicts_with = "sync"
    )]
    offset: f64,
    /// Footage time, seconds, at which the mark key was pressed (with `--burn`): lines that
    /// press up with the recording's mark, which sets `--offset`.
    #[arg(long)]
    sync: Option<f64>,
    /// Which mark `--sync` means, counting from 1.
    #[arg(long, default_value_t = 1, requires = "sync")]
    mark: usize,
    /// Frames per second, without `--burn`.
    #[arg(long, default_value_t = 60.0)]
    fps: f64,
    /// Render from this recording time, seconds (without `--burn`).
    #[arg(long)]
    from: Option<f64>,
    /// Render up to this recording time, seconds (without `--burn`).
    #[arg(long)]
    to: Option<f64>,
    /// Size: 1 is the panel for 1080p footage. With `--burn` it defaults to the footage's height
    /// over 1080.
    #[arg(long)]
    scale: Option<f32>,
    /// Leave out the strip chart: the dial alone.
    #[arg(long)]
    no_strip: bool,
    /// A folder of extra fonts (TTF or OTF) to draw with, such as Chakra Petch.
    #[arg(long)]
    fonts: Option<PathBuf>,
    /// Burned-in video quality, x264 CRF (lower is better and bigger).
    #[arg(long, default_value_t = 18)]
    crf: u8,
    /// Distance from the footage's bottom-left corner, pixels at 1080p (with `--burn`).
    #[arg(long, default_value_t = 40.0)]
    margin: f32,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    let timeline = Timeline::new(input::load(&args.input)?);
    let layout = Layout {
        strip: !args.no_strip,
    };
    let marks = &timeline.recording.meta.marks;
    eprintln!(
        "{}: {} frames, {:.1} s, {} impacts, {} gear changes, marks at [{}] s",
        timeline.recording.meta.source,
        timeline.recording.frames.len(),
        timeline.end() - timeline.start(),
        timeline.hits.len(),
        timeline.shifts.len(),
        marks
            .iter()
            .map(|t| format!("{t:.3}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // Recording time at the footage's first frame.
    let offset = match args.sync {
        Some(at) => {
            let mark = args
                .mark
                .checked_sub(1)
                .and_then(|i| marks.get(i))
                .ok_or_else(|| {
                    format!(
                        "--sync: the recording has {} mark(s), no mark {}",
                        marks.len(),
                        args.mark
                    )
                })?;
            mark - at
        }
        None => args.offset,
    };

    if let Some(t) = args.still {
        let raster = Rasterizer::new(
            layout.width(),
            PANEL_H,
            args.scale.unwrap_or(1.0),
            args.fonts.as_deref(),
        );
        let frame = timeline.at(t, 1.0 / args.fps).ok_or_else(|| {
            format!(
                "{t} s is outside the recording ({:.1}–{:.1} s)",
                timeline.start(),
                timeline.end()
            )
        })?;
        let pixmap = raster.render(&draw::frame_svg(
            layout,
            &Moment {
                timeline: &timeline,
                frame: &frame,
                t,
            },
        ))?;
        pixmap
            .save_png(&args.out)
            .map_err(|e| format!("{}: {e}", args.out.display()))?;
        eprintln!("wrote {}", args.out.display());
        return Ok(());
    }

    // Video frame n shows recording time `start + n / fps`.
    let (output, fps, start, count, scale) = if let Some(footage) = &args.burn {
        let info = encode::probe(footage)?;
        let scale = args.scale.unwrap_or(info.height as f32 / 1080.0);
        let margin = (args.margin * scale).round() as u32;
        let panel_h = (PANEL_H * scale).ceil() as u32;
        let output = Output::Burn {
            footage: footage.clone(),
            out: args.out.clone(),
            x: margin,
            y: info.height.saturating_sub(panel_h + margin),
            crf: args.crf,
        };
        eprintln!(
            "{}: {}x{}, {:.3} fps, {:.1} s",
            footage.display(),
            info.width,
            info.height,
            info.fps,
            info.duration
        );
        (
            output,
            info.fps,
            offset,
            (info.duration * info.fps).round() as u64,
            scale,
        )
    } else {
        let from = args.from.unwrap_or(timeline.start());
        let to = args.to.unwrap_or(timeline.end());
        if to <= from {
            return Err(format!("nothing to render from {from} s to {to} s"));
        }
        let out = &args.out;
        let output = if out.to_string_lossy().contains('%') {
            Output::PngSequence(out.clone())
        } else if out
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mov"))
        {
            Output::Mov(out.clone())
        } else {
            return Err(format!(
                "{}: write a .mov, or a PNG pattern such as frames/%05d.png",
                out.display()
            ));
        };
        (
            output,
            args.fps,
            from,
            ((to - from) * args.fps).floor() as u64 + 1,
            args.scale.unwrap_or(1.0),
        )
    };

    let raster = Rasterizer::new(layout.width(), PANEL_H, scale, args.fonts.as_deref());
    let mut encoder = Encoder::start(&output, raster.width, raster.height, fps)?;
    let blank = straight_rgba(&raster.blank());
    let began = Instant::now();
    let mut reported = Instant::now();
    for n in 0..count {
        let t = start + n as f64 / fps;
        match timeline.at(t, 1.0 / fps) {
            Some(frame) => {
                let svg = draw::frame_svg(
                    layout,
                    &Moment {
                        timeline: &timeline,
                        frame: &frame,
                        t,
                    },
                );
                encoder.write(&straight_rgba(&raster.render(&svg)?))?;
            }
            None => encoder.write(&blank)?,
        }
        if reported.elapsed().as_secs() >= 2 {
            reported = Instant::now();
            eprintln!("{}/{count} frames", n + 1);
        }
    }
    encoder.finish()?;
    eprintln!(
        "wrote {} ({count} frames in {:.1} s)",
        args.out.display(),
        began.elapsed().as_secs_f64()
    );
    Ok(())
}
