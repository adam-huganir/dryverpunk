---
type: Reference
title: Settings
description: Mod Settings pages, bind syntax, saved settings migrations, and how to add a setting.
tags: [settings, config, plugin, mod-settings]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# How it works

Settings live on two [Mod Settings](../references/credits.md) pages in the game menu: **Dryverpunk** (`DryverpunkSettings`) and **Dryverpunk: Advanced** (`DryverpunkAdvancedSettings`), saved in `red4ext/plugins/mod_settings/user.ini`. Sub-settings stay hidden until their parent toggle is on (`ModSettings.dependency`).

- **Single source of truth:** `crates/plugin/src/settings/schema.rs` generates the Rust `Settings` struct and (via `task settings:reds`) `redscript/dryverpunk/settings.reds`. `task check` verifies it is current.
- **Sync:** Each service pushes `key=value` lines to `Dryverpunk_SetNativeSettings` on init, save load, and change. Debug builds default `debug.enabled` and `debug.telemetry_dump` to `on`; release builds default both to `off`.
- **Saved settings migrations:** On load (`crates/plugin/src/settings/migrations.rs`), the plugin backs up `user.ini` (`user.ini.dryverpunk.v<ver>.bak`), applies renames, moves keys between pages, and deletes removed keys. Never downgrades a file written by a newer version (`[Dryverpunk] settings_version`).
- **Adding a setting:** Add to `settings!` in `schema.rs`, read via `settings::get()`, run `task settings:reds`, and document below. Add renames to `migrations.rs`.

# Binds

Inputs are bound as text (`crates/binds/`, `redscript/dryverpunk/bind_rows.reds`): click a row and press a button, POV direction, key, or move an axis ≥25%. Delete unsets the listening row, so Delete itself can't be bound this way; middle-click resets to default (`Profile` or `Unset`). Non-wheel devices open non-exclusively on a background thread by VID:PID (rescanned every 5 s); brief pulses (e.g. G923 dial) are latched between ticks.

- `Profile (Click to bind)` / `Unset (Click to bind)`
- `D-input: <name> (<VID>:<PID>) button <n>` or `POV up|right|down|left`
- `Axis: <name> (<VID>:<PID>) <axis>+|-` (direction stored; no invert toggle needed)
- `Key: <key>` (requires game window focus)
- Action modifiers: `Hold: ...`, `Double: ...`, `Mod + ...` ([Input mappings](input-mappings.md#gestures))

# Dryverpunk page

| Group | Key | Default | Meaning |
| --- | --- | --- | --- |
| General | `general.enabled` | on | Master switch for input, FFB, gearbox, HUD, rev lights, VR, UDP telemetry, car physics and steering changes. Off, the wheel isn't opened. Restart the game after changing it: car changes and hooks are made at game start. |
| Driving | `ffb.enabled` | on | Enables FFB (steering/pedals still work without it). Off and on again clears the kill switch ([Safety](../design/ffb/safety.md)). |
| Driving | `ffb.gain` | 0.8 | Master FFB gain: everything the wheel does, also the soft-lock wall and its own spring, damper and friction. |
| Driving | `steer.range_deg` | 540 | Lock-to-lock wheel degrees for full steering lock and soft-lock placement. |
| Driving | `wheel.rev_lights` | off | Logitech rev LEDs via driver escape (requires G HUB). |
| Transmission | `gearbox.manual` | off | Manual gearbox (H-shifter/paddles) blocking automatic per vehicle via hook. |
| Transmission | `gearbox.prnd` | on | PRND automatic (P/R/N/D via paddles or shifter; brake never reverses; manual wins if both on). |
| Transmission | `gearbox.shift_mode` | `both` | `shifter`, `paddles`, or `both` (for manual and PRND). |
| Transmission | `gearbox.strict_clutch` | off | Disables H-shifter clutch assists (auto-clutch, rev-match assists); paddles stay dual-clutch. |
| Transmission | `gearbox.hill_start` | off | Holds car up to 2 s on ≥3% uphill after releasing brake until clutch bites. |
| Transmission | `gearbox.throttle_start` | off | Allows throttle to restart a stalled engine (always active if no start bind is set). |
| Transmission | `handbrake.park` | on | Hold handbrake button 1 s while stopped (<0.5 m/s) to latch parking brake; tap or drive off to release. With a wheel it is also on in a standing car you get into and where autodrive arrives (PRND goes to P instead, whatever this is set to). |
| Transmission | `handbrake.gate` | Unset | Bind an H-shifter gate as a handbrake (switches `shift_mode` to `paddles` while set). |
| Car physics | `physics.air_drag` | off | Scales air drag (`+0xC90`) from vehicle bounding box + applies rolling resistance in gear. |
| Car physics | `physics.uphill_assist` | on | The game's push up slopes of up to 20°, about 40% of the slope's pull. Off sets every drive helper's `slopeCompensationFactor` to 0 at game start, for traffic too (restart the game after changing it). |
| HUD | `hud.wheel` | on | Show driving HUD stack (top row: wheel, indicators, gear). |
| HUD | `hud.scale` | 0.75 | HUD scale (0.5–2.0, flat and VR dash). |
| HUD | `hud.tach`, `hud.pedals`, `hud.cue` | on / off / on | Toggle tachometer bars, pedal meters, and FFB cue text. |
| Wheel prefs | `wheel.clutch_as_brake` | off | Clutch pedal also brakes (`max(brake, clutch)`); hides clutch from manual gearbox. |
| Wheel prefs | `input.pad_buttons` | on | Send `pad.*` binds as Xbox controller 0 buttons (handbrake always works). |
| Wheel prefs | `input.game_rumble` | off | Pass game XInput rumble to controller 0 (off avoids G923 torque spikes). |
| Controls | `controls.ffb_toggle`, `gearbox_toggle`, `hud_toggle`, `strict_clutch_toggle` | Unset | Toggle FFB (as `Pause` always does), manual gearbox, HUD, or strict clutch. |
| Controls | `controls.handbrake`, `upshift`, `downshift`, `seq_up`, `seq_down`, `engine_start` | Profile / Unset | Handbrake, paddles, sequential shifter, and ignition/starter (hold 0.7 s to shut off). |
| Controls | `controls.cruise`, `cruise_faster`, `cruise_slower` | Unset | Cruise control, throttle only, in the speedometer's unit but at the true speed. Hold 0.5 s to set (from 30 km/h), tap to switch off or resume; faster/slower steps 1, or 5 every 0.5 s held, up to the car's top speed. Brake, clutch, handbrake, neutral, a stall or a crash cancels it; a menu pauses it; another car forgets the speed. The HUD shows `SET 50` under the gear and says why it switched off. |
| Controls | `controls.modifier`, `hold_ms`, `double_tap_ms` | Unset / 400 / 250 | Shift-layer modifier bind and gesture windows (ms). |
| Vehicle | `vehicle.engine`, `horn`, `headlights`, `high_beams`, `flash`, `blinker_left`, `blinker_right`, `hazards`, `interior_light`, `utility_light`, `radio`, `radio_next`, `radio_volume_up`, `radio_volume_down`, `door`, `doors`, `window`, `windows`, `hood`, `trunk`, `spoiler`, `crystal_dome`, `crystal_coat`, `crystal_coat_toggle`, `police_lights`, `siren` | Unset | Direct redscript car controls (active while driving, out of menus). |
| Vehicle | `vehicle.blinker_cancel`, `blinker_cancel_deg`, `blinker_center_deg` | on / 90° / 20° | Auto-cancel blinkers after turning past cancel angle and returning within center angle. |
| Game actions | `pad.a`, `b`, `x`, `y`, `rb`, `lb`, `ls`, `rs`, `menu`, `view`, `dpad_left`, `dpad_right`, `dpad_up`, `dpad_down` | Profile | Virtual Xbox controller 0 button binds. |
| VR | `vr.enabled`, `match_cabin_lock`, `hide_hud`, `hud_dash` | on / off / off / on | CyberpunkVR Port integration, 325° cabin lock match, hide HUD, 3D dash HUD. |
| VR | `vr.hud_right`, `hud_up`, `hud_forward` | 0.0 m | Fine position offsets for the 3D VR dash HUD. |
| Telemetry | `telemetry.enabled`, `protocol`, `target`, `rate_hz` | off / `forza_dash` / `127.0.0.1:5300` / 60 | Forza Data Out UDP (`forza_dash` 311 B or `forza_horizon` 324 B, 10–120 Hz). |

# Dryverpunk: Advanced page

| Group | Key | Default | Meaning |
| --- | --- | --- | --- |
| FFB tuning | `ffb.tire_peak_deg`, `tire_fade_deg` | 12° / 22° | Front slip angle where aligning weight begins fading to its 30% floor. |
| FFB tuning | `ffb.mass_weight` | 0.5 | Exponent for $`(m/1500)^p`$ steering weight (clamped 0.7–1.4; 0 = off; skipped on bikes). |
| FFB tuning | `ffb.centering`, `centering_damper` | 1 / 1 | High-speed (>10 m/s) centering pull and stabilizing damper. |
| FFB tuning | `ffb.engine_buzz`, `shift_kick`, `parking_weight` | 1 / 1 / 1 | Engine RPM buzz, shift kick, and standstill friction/damper weight. |
| FFB tuning | `ffb.soft_lock` | 1 | Soft-lock wall strength (0–1, times `ffb.gain`; lower on DD bases). |
| FFB tuning | `ffb.device_rate` | `normal_500` | Device thread rate: `low_250`, `normal_500`, or `high_1000` Hz. |
| Steering & gearbox | `steer.curve`, `steer.linear_lock` | 1.0 / on | Steering exponent (`scaled^(1/curve)`); `linear_lock` keeps full lock at speed. |
| Steering & gearbox | `gearbox.clutch_bite`, `prnd_creep` | 0.5 / 0.25 | Clutch disengage point; PRND idle creep throttle (fades to 0 at 1.5 m/s). |
| Steering & gearbox | `gearbox.rev_match`, `rev_match_ms`, `free_rev`, `clutch_pull` | on / 150 / off / on | Rev matching, post-shift throttle cut window (ms), clutch-in free rev, and engine pull-up. |
| Steering & gearbox | `gearbox.over_rev_guard`, `clutch_to_shift`, `clutch_slip`, `shift_sound`, `free_roll` | off / off / off / on / on | Over-rev refusal, require clutch on H-shifter, torque-limited slipping clutch, shift audio, neutral free-roll (0.012 g rolling resistance). |
| FFB effects | `ffb.fx.*` (`aligning`, `soft_lock`, `impact`, `spring`, `damper`, `friction`, `front_buzz`, `rear_rumble`, `wheelspin`, `thump`, `road`, `stall`, `engine`, `shift`, `limiter`, `centering`, `brake`, `flat_tire`) | on | Per-effect enable toggles (`ffb::Category`). |
| Wheel overrides | `wheel.rotation_deg`, `invert_force`, `custom_min_force`, `min_force` | 0 / off / off / 0 | Override driver rotation, force sign, and deadband min-force lift (Logitech profile default 0.04, others 0). |
| Wheel overrides | `wheel.steer`, `throttle`, `brake`, `clutch`, `shifter_reverse`, `shifter_first_gear`, `shifter_gears` | Profile / 6 | Axis and H-shifter gate overrides (supports separate USB devices and 6–7 forward gears). |
| Handbrake | `handbrake.lever`, `handbrake.on_at` | Unset / 0.3 | Standalone USB handbrake lever bind and trigger threshold (releases 0.1 lower). |
| VR overrides | `vr.allow_unfocused`, `vr.suppress_hand_steering` | on / on | Keep wheel/FFB active via OpenXR heartbeat when desktop mirror unfocused; suppress VR road curve & hold center. |
| Debug | `debug.enabled`, `telemetry_dump`, `record`, `mark` | off (on in debug) / `Key: F6` / Unset | CET debug window, automatic `.drvp` v3 recording per drive, manual record toggle, and event marker that flashes its number on screen. |
