---
type: Hardware Reference
title: Wheels and hardware
description: Wheel profiles, G923 setup & rev lights, overrides, separate pedals, and external handbrakes.
tags: [hardware, wheels, g923, handbrake, directinput]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-05
---

# Supported profiles

Profiles live in `crates/core/src/profile/` (one file per vendor). `Wheel::open` matches a profile by VID:PID, or falls back to the first DirectInput FFB device of type `DRIVING` (`0x16`) or `1STPERSON` (`0x18`, used by Moza). Unmeasured profiles are tagged `(unverified)` in logs and UI.

| Profile | VID:PID | Verified | Key differences |
| --- | --- | --- | --- |
| **Logitech G923 (Xbox/PC)** | `046D:C26E` | Yes | 900°, force sign `-1`, min force `0.04`, soft-lock ramp `10°`, X/Y/Rz/slider 0, shifter R=11 1–6=12–17, paddles 4/5, rev lights via driver escape. |
| **Logitech G29 / G923 PS** | `046D:C24F`, `C260`, `C266` | G29 yes | Shifter 1–6=12–17, R=18; dial press 23; `+`/`−` 19/20; PS=24. |
| **Logitech G920** | `046D:C262` | No | Like G923 Xbox without `+`/`−` or dial. |
| **Logitech G25 / G27** | `046D:C299`, `C29B` | No | Clutch on slider 1; bind shifter manually. |
| **Logitech fallback** | Any other `046D` | No | Uses G923 values. |
| **Moza bases** | `346E`: R3–R25 V1/V2 PIDs | No (player reports on R12/R21) | Force sign `+1`, min force `0`, soft-lock ramp `20°`, throttle Z, brake Rz, paddles 12/13; match Pit House rotation via `wheel.rotation_deg`. |
| **Generic** | Any other FFB wheel | No | 900°, force sign `+1`, min force `0`, soft-lock ramp `20°`, X/Y/Rz/slider 0. |

To add a new wheel profile, see [Adding hardware support](../contributing/hardware.md) and [Wheel references](../references/wheels.md).

# Logitech G923 notes

- **G HUB:** Operating range 900°, sensitivity 50 (linear), centering spring off, allow game settings on.
- **FFB quirks:** ~2–2.5 Nm gear drive with a center weak zone (compensated by profile `min_force = 0.04`); soft lock can be overpowered by hand. DirectInput periodic effects ignore X direction and start left at phase 0° / right at phase 180°, and changing one while it plays starts its wave over, so vibrations are sent as constant force. TrueForce is out of scope.
- **Rev lights (`wheel.rev_lights`):** Sent via DirectInput `Escape` cmd 0 (`Wheel::play_leds`, requires G HUB) at 60%–93% of each gear's `maxEngineRPM`, blinking above redline. (Raw HID++ 0x807A broke FFB and was removed.)
- **Vibrations over 60 Hz:** The wheel resonates at about 75 to 85 Hz, then drops off suddenly: held by hand, at 75 Hz with 0.15 force and at 89 Hz with 0.4. Keep effects under 60 Hz ([FFB mixer](../design/ffb/mixer.md)).

# Overrides, separate pedals & handbrakes

- **Overrides:** Every profile axis, button, rotation (`wheel.rotation_deg`), force sign (`wheel.invert_force`), and `wheel.min_force` can be overridden on **Dryverpunk: Advanced → Custom wheel overrides**. `wheel.clutch_as_brake` shares the clutch as brake.
- **Separate USB pedals & shifters:** Bind `wheel.throttle`/`brake`/`clutch`, `wheel.shifter_reverse`/`first_gear` (6–7 gears via `wheel.shifter_gears`), or `controls.seq_up`/`seq_down` directly on any USB controller. Extra devices open non-exclusively on a background thread.
- **External USB handbrake:** Bind `handbrake.lever` (axis or button) and threshold `handbrake.on_at` (0.3, hysteresis 0.1). Acts as pad A while driving out of menus. **Auto-detected when unset:** PXN-HB (`11FF:A701`, Z axis, on at 0.45).
