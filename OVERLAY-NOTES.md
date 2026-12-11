# Scratch: FFB video overlay

Things the overlay needs from the plugin and the recordings. A running list; nothing here is done yet.

Mock-up canvas: https://claude.ai/artifact/8ozppueFGqR1srbTJtTTyR (artboards "Overlay on a 1080p gameplay frame" and
"Compact overlay"). Data so far: `telemetry-20261207-205336.csv`, recorded on another branch.

The first version is for gameplay footage only: an offline renderer, nothing in game. Its input is the `.drvp`
capture, and anything the overlay needs that `.drvp` doesn't record gets added to `.drvp` (it should record everything
anyway).

## To add to the `.drvp` record

Already there (`DumpFrame`, `Sample`): every cue's requested level (`ffb_cues`), the force parts (aligning, impact, soft
lock, centering, speed damper), spring, damper, friction, gate, fade, clipped, shaped force, the playing vibration's
strength and Hz, rim angle (`steer_deg`), speed, RPM, gear, and the steering range in the header.

- [ ] The playing cue's id (`ffb::Cue`). Only its strength and Hz are recorded, so the overlay can't tell which cue it
  is.
- [ ] Every cue's frequency, each frame, not just the playing one's.
- [ ] The requested total before clipping (`Output::requested` plus the device-stage parts), so the overlay can show how
  far past ±100% a clip went.
- [ ] Every force part the model has, including the ones on other branches (counter-steer, pull, heave, torque steer):
  the overlay groups them, so it needs each one.
- [ ] Once vibrations mix: each one's level as actually played, after any headroom scaling, and the vibration gain
  applied. Until then the Compact artboard's ring guesses: the requested levels add linearly and are scaled down
  together to fit `1 − |force|`. Swap the guess for the real values, and check the mixing works that way at all.
- [ ] A sync event for lining the overlay up with video (a key press, written as a flag on that frame).
- [ ] Optionally the delivered force at the device rate (250–1000/s), as its own stream: the record is per game frame,
  so slew-limit smoothing and soft-lock hits between frames don't show.
- [ ] Optionally the car's full lock and whether it's a bike or on autodrive, so the overlay can mark those.

## Offline renderer

- [ ] A CLI (Rust, in the repo, `task overlay`) that reads a `.drvp` with the crate's own decoder, draws the overlay as
  SVG each video frame, rasterizes it with resvg and pipes it to ffmpeg.
- [ ] Output for DaVinci Resolve: ProRes 4444 `.mov` with alpha, or a PNG sequence, at panel size, not full frame.
- [ ] Output burned onto footage: `--burn gameplay.mp4` through ffmpeg's overlay filter, audio copied.
- [ ] Resample the game-frame records to the video's frame rate: interpolate continuous values, hold gear and cue, keep
  impact peaks.
- [ ] Sync: `--offset` first; the `.drvp` sync event later.
- [ ] A scale option for 4K footage.
- [ ] Fonts bundled for rendering (Chakra Petch, Inter: OFL) and listed in `docs/references/credits.md`.

## Oddities seen in the 20:53 CSV (check whether `.drvp` shows them too)

- [ ] Cue numbers 10 and 12 appear; the current `ffb::Cue` stops at 9 (Engine).
- [ ] `ffb engine` is 0 on frames where the engine cue (9) is playing.
- [ ] `ffb clipped` is set on frames where `ffb out` is only about −80%.
- [ ] Gear shows N (`plugin gear` −1) at speed, for example 71 km/h at 40 s.
