---
type: Architecture
title: Input mappings
description: Virtual pad buttons, Vehicle binds, tap/hold/double-tap gestures, and G923 button map.
tags: [input, buttons, xinput, g923, gestures]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-30
---

# Input paths

- **Virtual Xbox pad (`pad.*`):** Primary path (`crates/plugin/src/input/xinput.rs`, `pad_buttons.rs`). Detours `XInputGetState` and ORs bound buttons onto controller 0 so the game's own context-sensitive bindings (driving, menus, dialogue) work. Disabled by `input.pad_buttons` (handbrake still passes).
- **Direct Vehicle binds (`vehicle.*`):** Calls game vehicle methods directly from `redscript/dryverpunk/vehicle_actions.reds` while driving and out of menus. Unset by default to avoid doubling `pad.*` actions (e.g. horn on X).
- **Engine / memory writes:** Used for steering/pedals (`UpdateVehicleCameraInput`) and gears (`Transmission`).

# Vehicle binds (`vehicle.*`)

| Bind(s) | Game call / behavior |
| --- | --- |
| `engine`, `horn` | `TurnEngineOn`, `ToggleHorn` (held). |
| `headlights`, `high_beams`, `flash` | `CycleHeadLightMode` / `SetHeadLightMode(HighBeams)` (held flash restores previous mode). |
| `blinker_left`, `blinker_right`, `hazards` | `ToggleLights` flashed by a 0.35 s `DelaySystem` timer. Blinkers auto-cancel via wheel angle (`vehicle.blinker_cancel*`); hazards never cancel. |
| `interior_light`, `utility_light` | `ToggleLights(Interior / Utility)`. |
| `radio`, `radio_next`, `radio_volume_up/down` | `ToggleRadioReceiver`, `NextRadioReceiverStation`, `/audio/volume` `CarRadioVolume` step. |
| `door`, `doors`, `window`, `windows`, `hood`, `trunk` | `OpenDoor`/`CloseDoor` and `ToggleVehicleWindow` on fixed seat/hood/trunk slots (skips bikes; avoids `GetVehicleRecord`/`GetSeats` crash). |
| `spoiler`, `crystal_dome`, `police_lights`, `siren` | `AnimFeature_PartData` (`m_hasSpoiler`), `ToggleCrystalDome` (`IsArmoredVehicle`), `ToggleLightsAndSirens` (`m_useAuxiliary`). |
| `crystal_coat`, `crystal_coat_toggle` | Queues `QuickSlotButtonHoldStartEvent` (picker) or `SwitchVehicleVisualCustomizationStateEvent`. |

**With Enhanced Vehicle System (EVS):** EVS overrides engine/power state, doors, and `CycleLights` hold timing; leave `vehicle.engine` and door binds unset if using EVS.

# Gestures

Action rows (`controls.*`, `vehicle.*`, `pad.*`, `debug.record`/`mark`) support multi-action bindings (`crates/binds/src/gesture.rs`):

- **Plain:** Fires immediately while held if no `Hold:`/`Double:` shares the input (preserving game holds like B-to-exit); otherwise fires a 100 ms tap pulse on release.
- **`Hold:`** (`controls.hold_ms`, 400 ms): Active from hold threshold until release; suppresses tap.
- **`Double:`** (`controls.double_tap_ms`, 250 ms): Fires on second press within window. Single tap uses tap-dance timing (waits out window unless another bound input is pressed first).
- **`Mod + ...`:** Active for presses started while `controls.modifier` is held (modifier itself still taps on release if unused).

# G923 default button map (0-based)

| Button | Default mapping |
| --- | --- |
| 0 A / 1 B / 2 X / 3 Y | Pad A (handbrake), B (hold: exit), X (horn), Y (weapon) |
| 4 / 5 Paddles | Manual gears or PRND (`gearbox.shift_mode`), else Pad RB / LB |
| 6 Menu / 7 View / 8 RSB / 9 LSB | Pad Start (hub/map), Back (pause), RS (reverse cam), LS (autodrive) |
| 10 Xbox / 18 `+` | Pad RB (radio; disable Windows Game Bar shortcut if it intercepts) |
| 11 / 12–17 Shifter | Reverse / Gears 1–6 (or handbrake gate if `handbrake.gate` set) |
| 19 `−` | Pad LB (aim) |
| 20 / 21 Dial CW/CCW | Unassigned (brief pulses are latched) |
| 22 Dial press | `controls.engine_start` (ignition; hold 0.7 s to shut off) |
| POV Hat 0 (D-pad) | Pad D-pad (L: lights/siren — remapped to Radio in VR; R: cam; U: heal; D: phone) |

While driving, a button bound to cruise control, a toggle, Record or Mark isn't also its pad button; a `Hold:` or `Double:` bind leaves the tap to the pad.

Other Logitech wheels map equivalent positions (e.g. G29: shifter R is 18, dial press 23, `+`/`−` 19/20, PS 24).
