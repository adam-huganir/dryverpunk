//! `dryverpunk-overlay`: renders the force feedback overlay from a recording, as video for an
//! editor (ProRes 4444 with alpha, or PNGs) or burned onto gameplay footage with ffmpeg.

mod draw;
mod encode;
mod input;
mod raster;
mod recording;
mod timeline;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;

use crate::draw::{Moment, PANEL_H, Widget};
use crate::encode::{Encoder, Output};
use crate::raster::{Rasterizer, straight_rgba};
use crate::timeline::Timeline;

/// Render the force feedback overlay from a recording.
///
/// Examples:
///   dryverpunk-overlay drive.drvp --still 53.7 -o look.png
///   dryverpunk-overlay drive.drvp -o overlay.mov
///   dryverpunk-overlay drive.drvp -o overlay.mov --split
///   dryverpunk-overlay drive.drvp --burn gameplay.mp4 --offset 12.5 -o with-overlay.mp4
///   dryverpunk-overlay drive.drvp --burn gameplay.mp4 --sync 3.2 -o with-overlay.mp4
#[derive(Parser)]
#[command(verbatim_doc_comment)]
struct Args {
    /// The recording: `.drvp` (the plugin's recording) or `.json` (the overlay's own format).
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
    /// What to draw: both widgets on one panel, or the dial or the chart alone.
    #[arg(long, value_enum, default_value_t = Widget::Panel)]
    widget: Widget,
    /// Write the dial and the chart as two files, `<out>-dial` and `<out>-chart`, in one pass.
    #[arg(long, conflicts_with_all = ["widget", "burn"])]
    split: bool,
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
    // Each widget to draw and the file it goes to.
    let targets: Vec<(Widget, PathBuf)> = if args.split {
        [Widget::Dial, Widget::Chart]
            .into_iter()
            .map(|w| (w, with_suffix(&args.out, w.name())))
            .collect()
    } else {
        vec![(args.widget, args.out.clone())]
    };

    if let Some(t) = args.still {
        let frame = timeline.at(t, 1.0 / args.fps).ok_or_else(|| {
            format!(
                "{t} s is outside the recording ({:.3}–{:.3} s)",
                timeline.start(),
                timeline.end()
            )
        })?;
        let moment = Moment {
            timeline: &timeline,
            frame: &frame,
            t,
        };
        for (widget, out) in &targets {
            let raster = Rasterizer::new(
                widget.width(),
                PANEL_H,
                args.scale.unwrap_or(1.0),
                args.fonts.as_deref(),
            );
            raster
                .render(&draw::frame_svg(*widget, &moment))?
                .save_png(out)
                .map_err(|e| format!("{}: {e}", out.display()))?;
            eprintln!("wrote {}", out.display());
        }
        return Ok(());
    }

    // Video frame n shows recording time `start + n / fps`.
    let (outputs, fps, start, count, scale) = if let Some(footage) = &args.burn {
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
            vec![output],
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
        let outputs = targets
            .iter()
            .map(|(_, out)| editor_output(out))
            .collect::<Result<_, _>>()?;
        (
            outputs,
            args.fps,
            from,
            ((to - from) * args.fps).floor() as u64 + 1,
            args.scale.unwrap_or(1.0),
        )
    };

    // One rasterizer, encoder and blank frame per widget.
    let mut streams = Vec::with_capacity(targets.len());
    for ((widget, _), output) in targets.iter().zip(&outputs) {
        let raster = Rasterizer::new(widget.width(), PANEL_H, scale, args.fonts.as_deref());
        let encoder = Encoder::start(output, raster.width, raster.height, fps)?;
        let blank = straight_rgba(&raster.blank());
        streams.push((*widget, raster, encoder, blank));
    }
    let began = Instant::now();
    let mut reported = Instant::now();
    for n in 0..count {
        let t = start + n as f64 / fps;
        let frame = timeline.at(t, 1.0 / fps);
        for (widget, raster, encoder, blank) in &mut streams {
            match &frame {
                Some(frame) => {
                    let svg = draw::frame_svg(
                        *widget,
                        &Moment {
                            timeline: &timeline,
                            frame,
                            t,
                        },
                    );
                    encoder.write(&straight_rgba(&raster.render(&svg)?))?;
                }
                None => encoder.write(blank)?,
            }
        }
        if reported.elapsed().as_secs() >= 2 {
            reported = Instant::now();
            eprintln!("{}/{count} frames", n + 1);
        }
    }
    for (_, _, encoder, _) in streams {
        encoder.finish()?;
    }
    if args.burn.is_some() {
        eprintln!("wrote {}", args.out.display());
    } else {
        for (_, out) in &targets {
            eprintln!("wrote {}", out.display());
        }
    }
    eprintln!("{count} frames in {:.1} s", began.elapsed().as_secs_f64());
    Ok(())
}

/// A `.mov` or a PNG pattern, for a video editor.
fn editor_output(out: &Path) -> Result<Output, String> {
    if out.to_string_lossy().contains('%') {
        Ok(Output::PngSequence(out.to_owned()))
    } else if out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mov"))
    {
        Ok(Output::Mov(out.to_owned()))
    } else {
        Err(format!(
            "{}: write a .mov, or a PNG pattern such as frames/%05d.png",
            out.display()
        ))
    }
}

/// `path` with `-suffix` after its file name's stem: `overlay.mov` → `overlay-dial.mov`,
/// `frames/%05d.png` → `frames/%05d-dial.png`.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let name = match path.extension() {
        Some(ext) => format!("{stem}-{suffix}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{suffix}"),
    };
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_names_put_the_widget_after_the_stem() {
        assert_eq!(
            with_suffix(Path::new("out/overlay.mov"), "dial"),
            Path::new("out/overlay-dial.mov")
        );
        assert_eq!(
            with_suffix(Path::new("frames/%05d.png"), "chart"),
            Path::new("frames/%05d-chart.png")
        );
    }
}
