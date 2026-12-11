# Scratch: FFB video overlay

Things the overlay would need from the plugin or the recordings. A running list; nothing here is done yet.

Mock-up canvas: https://claude.ai/artifact/8ozppueFGqR1srbTJtTTyR (artboards "Overlay on a 1080p gameplay frame" and
"Compact overlay"). Data so far: `telemetry-20261207-205336.csv`, recorded on another branch.

## Data to add to the telemetry CSV

- [ ] Every vibration's requested level, each frame (`ffb::Output::cue_levels`, already in `.drvp` v2 but not the
  CSV). Front buzz, rear rumble and wheelspin are missing entirely: the CSV only shows them while they're the cue
  playing.
- [ ] Every vibration's frequency, each frame. Today only the playing cue's Hz is recorded, so the overlay carries the
  last seen value forward (road, engine, shift) or assumes one (thump 10 Hz).
- [ ] Once vibrations mix: each one's level as actually played, after any headroom scaling, and the vibration gain
  applied. Needed to show vibrations squeezed out by the constant force. Until then the Compact artboard's ring guesses:
  the requested levels add linearly and are scaled down together to fit `1 − |ffb out|`. Swap the guess for the real
  column, and check that the plugin's mixing works that way at all.
- [ ] A sync marker for lining the overlay up with video (a key press or a flash the recorder writes as a row flag).
- [ ] Optionally the delivered force at the device rate (250–1000/s): the CSV is per game frame, so slew-limit
  smoothing and soft-lock hits between frames don't show.

## Oddities seen in the 20:53 recording

- [ ] Cue numbers 10 and 12 appear; the current `ffb::Cue` stops at 9 (Engine).
- [ ] `ffb engine` is 0 on frames where the engine cue (9) is playing.
- [ ] `ffb clipped` is set on frames where `ffb out` is only about −80%.
- [ ] Gear shows N (`plugin gear` −1) at speed, for example 71 km/h at 40 s.
