---
type: Task
title: "Task 4: XInput steering linearity"
description: Is XInput steering linear, or does the game smooth and limit it?
tags: [task, input, steering, xinput]
status: stable
task_result: pass
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Is steering through XInput linear? This task decides between input injection Option A (hook `XInputGetState`) and Option B (write the vehicle's steering input directly). See [Architecture](../design/architecture.md#components) and the top item in [Risks](../design/risks.md).

# Pass

Sweep the stick from -1 to +1 in 0.05 steps at several speeds. The car's steering angle follows the input, with no visible smoothing and no speed-dependent limit.

# If it fails

Find where the vehicle stores its steering input and write it directly (Option B).

# Method

[Task 5](05-vehicle-telemetry.md) found no script getter for the road-wheel steer angle. So the test compares the injected stick (`wheel steer` in the telemetry CSV; it's linear in the wheel position) with the car's response: yaw rate, lateral g and `AreFrontWheelsCentered`. In steady cornering, yaw rate ≈ v · δ / wheelbase. So at a fixed speed, yaw rate should scale linearly with the stick if steering is 1:1. A lag between the stick and the yaw rate shows smoothing, and a yaw-rate ceiling that drops with speed shows a speed-dependent limit.

# The game's steering pipeline

NativeDB shows the steering smoothing and speed limit as TweakDB flats on each car's `vehicleDriveModelData`: `turnUpdateInput*` (input rate limiting), `turnUpdate*Speed*` (speed-dependent lock and rate), `wheelTurnMaxAdd/SubPerSecond` (road-wheel slew), and `maxWheelTurnDeg` (lock). See [NativeDB vehicle findings](../references/game-api/nativedb.md#steering-pipeline-tweakdb-vehicledrivemodeldata). The telemetry explorer shows them per car. The plan was to try overriding these flats before Option B. In the end both were needed: Option B for the deadzone and delay, and the flats for the smoothing and speed limit (see Result).

# Option A implementation

`crates/plugin/src/input/xinput.rs`, built 2026-11-24:

- **Hook:** game 2.50 imports only `XInputGetState`, from `XINPUT9_1_0.dll` (dumpbin). The plugin detours it in `on_load` through RED4ext's hooking (`hooks!` + `SdkEnv::attach_hook`). It falls back to `xinput1_4.dll` or `xinput1_3.dll` if that module isn't loaded.
- **Controller 0:** wheel → left stick X (linear over the full wheel range, 900° in G HUB), throttle pedal → right trigger, brake pedal → left trigger.
  - A real pad's other inputs pass through, and each trigger takes the higher of pad and pedal.
  - With no real pad, controller 0 reports as connected while injection is active.
  - The packet number is bumped whenever the injected values change.
- **Thread safety:** the game loop publishes values through atomics, so the detour never locks.
- **Active:** while the wheel is open and readable. Injection turns off when the `Running` state exits or the plugin unloads.
- **Pedal safety:** each pedal counts as released until its axis has reported once. Before the first device report every axis reads 0, which would decode as half pressed.
- **Pedal axes:** throttle = Y, brake = Rz, clutch = slider 0. Throttle and brake are confirmed by driving (analog values in game); the clutch isn't used yet and is still assumed.
- **Overlay:** the `xinput:` line shows whether the hook is on, whether injection is active, the number of calls for controller 0, whether a real pad is present, and the raw injected values.
- **Conflicts:** none on this install. There's no ViGEm or x360ce, and no other XInput proxy DLL in `bin/x64`.

# Result

**Pass** (2026-11-25). XInput isn't linear: the game applies a 0.24 stick deadzone and its drive model smooths and speed-limits steering. The input design is:

- **Option B, direct injection** (`crates/plugin/src/game/input_hook.rs`): TurnX, throttle and brake are written into the vehicle each tick, with no deadzone and within a frame.
- **Drive-model steering pass-through for every car**, set from CET `onInit` (`cet/dryverpunk/startup_tweaks.lua`): input change speeds 100, wheel slew 2000°/s, speed-lock multipliers 1.0. It removes the drive model's input smoothing, slew limit and speed-dependent lock. The game reads these flats when a car spawns, so they're written before any save loads. A TweakXL `steering.yaml` did the same for the Caliburn during testing. `TweakDB:SetFlat` must not be called inside `pcall`: there it fails with "expected userdata, received nil", which is why the earlier CET runtime override never wrote anything.
- **Wheel mapping:** ±270° of wheel to full lock, with a mild curve (wheel^(1/1.4)). The car's turning follows the wheel in about 64 ms. The user's verdict: "a little better", with more tuning possible.

Left for [Phase 1](../design/overview.md#roadmap): steering range, curve and per-car values as config; checking the pass-through values on other cars (only the Caliburn was driven); gating for scenes with locked driving and autodrive (untested).

Option A (XInput) also works, but it's limited by the game's 0.24 stick deadzone and its input rate limiting. It stayed selectable as the XInput input mode until 2026-12-03, then was removed (with `steer.xinput_deadzone`): it lacked the soft lock and autodrive follow, and wasn't tested after this task. A saved `input.mode` of xinput now reads as direct.

# Findings

First wheel drive, 2026-11-24 (38.6 s, up to 47 m/s, gears R–5, CSV `telemetry-20261124-215828.csv`), with linear full-range steering (±450° wheel = full stick):

- **Input reaches the game.** The log shows `hooked XInputGetState in XINPUT9_1_0.dll`. The vehicle property `acceleration` became analog (145 distinct values, 0–1), which the keyboard can't produce, and `deceleration` reached 0.57. `AreFrontWheelsCentered` follows the wheel.
- **Deadzone:** with the wheel held steady at |steer| ≤ 0.25 (wheel fraction), the game reported the front wheels centered on every tick. They went off-center only at full lock. That matches the standard XInput left-thumb deadzone of 0.24 (7849/32767), about ±108° of a 900° wheel doing nothing. The sample between 0.15 and 0.25 is sparse.
- **Delay:** from the wheel crossing 0.10 to the game reporting the front wheels off-center took 230–500 ms (median about 300 ms; one outlier of 1.5 s). The wheel-to-yaw correlation stays flat out to about 400 ms rather than peaking, which fits a rate-limited response. Likely the `turnUpdateInput*` and `wheelTurnMaxAddPerSecond` flats.
- **Speed-dependent limit:** the steady-state yaw rate per unit of steering was 28.6 deg/s at 10–20 m/s, 6.0 at 20–30 m/s and 4.5 at 30–40 m/s. That's far below the geometric v·δ/L, and it falls with speed: likely the `turnUpdate*SpeedTurnMul` flats. The samples are small and include sliding.
- The user's verdict: "definitely not responsive".

Changes made after this drive (`crates/plugin/src/lib.rs`, `stick_from_wheel`):

- **Steering range:** ±270° of wheel (540° lock to lock, `STEER_RANGE = 0.6`) now gives full stick.
- **Deadzone compensation:** the wheel's center maps just past the game's deadzone (`GAME_STICK_DEADZONE = 0.24`), so any rotation steers. Within ±0.002 of center the stick stays at 0.

Both became settings (`steer.range_deg`, and `steer.xinput_deadzone` until the XInput mode's removal on 2026-12-03; [Settings](../using/settings.md)).

Second wheel drive, 2026-11-24 (43 s, up to 21 m/s, CSV `telemetry-20261124-220948.csv`), with the new mapping:

- **Deadzone fixed:** with the wheel held steady at 0.15–0.20 (about 70–90° of wheel), the game reported the front wheels off-center on 100% of ticks. Before, 0% up to 0.25.
- **Faster start:** from the wheel crossing 0.03 to the game's front wheels off-center took 77–126 ms (an outlier of 960 ms), down from about 300 ms.
- **Yaw still lags:** steering correlates best with yaw rate 250–370 ms later (0.75, vs 0.65 at 0 ms). That's part vehicle dynamics and part game smoothing. At moderate steering (0.15–0.20) the yaw rate was only 1–3 deg/s at 9–15 m/s. The response is weak until larger inputs.
- **Pedals:** brake reached 1.00 this time; the 0.57 before was a partial press.

Next:

1. ~~Drive again with the new mapping.~~ Done: the deadzone is fixed, but there's still a weak and lagging yaw response.
2. Read the car's `vehDriveModelData` steering flats from the explorer's **Drive model steering** section.
3. Try pass-through values for the `turnUpdate*` and `wheelTurnMax*PerSecond` flats (CET `TweakDB:SetFlat` first, TweakXL `.yaml` once settled), and re-measure the delay and the speed gain.

**Steering override toggle** (telemetry window, `STEERING_OVERRIDES` in `cet/cyber-dryver/telemetry.lua`, added 2026-11-24, **removed 2026-11-25**). **It never wrote anything:** its `SetFlat` calls ran inside `pcall`, where they fail (found later, see the `onInit` test below). Every "override on" drive on this page was really override off, and the conclusions drawn from them about runtime writes are void.

- The button changes the current car's `vehDriveModelData` flats with CET `TweakDB:SetFlat`, then calls `TweakDB:Update` on the record:
  - first version (used in the A/B drives below): `turnUpdateInputFast/SlowChangeSpeed` and `wheelTurnMaxAdd/SubPerSecond` × 10, and `turnUpdateMid/MaxSpeedTurnMul` and `TurnChangeMul` raised to at least 1.0
  - current version (after the three-mode drive): input change speeds 100, `wheelTurnMaxAdd/SubPerSecond` 2000, `turnUpdateMid/MaxSpeedTurnMul` 1.0, `TurnChangeMul` at least 1.0
  - temporary detection test (2026-11-25): also `maxWheelTurnDeg` 34.85 → 10. If the turning circle at full lock doesn't widen, the override isn't reaching the physics. Remove it after the test.
  - **Result:** no visible change in the full-lock circle, even after reloading a save and respawning the car with the override on (user, 2026-11-25). Only the override-off baseline was recorded (`telemetry-20261125-122313.csv`: full-lock road wheel est 30.8°, 88% of 34.85°, at about 6 m/s). Conclusion at the time: CET runtime `SetFlat` doesn't reach the physics. **Wrong:** the write failed inside `pcall`. A working runtime write applies to cars spawned afterwards (runtime write test below). Next at the time: the same test as a TweakXL `.yaml`, applied at game start. The telemetry window now shows the vehicle and drive model record names to target.
  - **Test car is now the Rayfield Caliburn** (`Vehicle.v_sport1_rayfield_caliburn_02_player`, drive model `Vehicle.v_sport1_rayfield_caliburn_inline0`). It has `maxWheelTurnDeg` 45, wheel slew 100/130°/s, speed thresholds 5/25/45 m/s, speed lock multipliers 0.41/0.16, and TurnChangeMul 1.58/2.15 (screenshot, 2026-11-25). The earlier drives used a different car (34.85° lock) whose record wasn't noted.
  - **TweakXL test:** `tweaks/cyber-dryver/steering-test.yaml` sets the Caliburn's `maxWheelTurnDeg` to 10. `task deploy` copies `tweaks/cyber-dryver/*.yaml` to `r6/tweaks/cyber-dryver/`. TweakXL applies it at game start.
  - **TweakXL result: works.** After a restart, the explorer read `maxWheelTurnDeg` 10 and the car's behavior was drastically different, as expected (user, 2026-11-25). The conclusion then was that drive-model changes must go through TweakXL at game start; CET `onInit` later turned out to work just as well (below).

**`tweaks/cyber-dryver/steering.yaml`** (2026-11-25, replaces the test file and the CET toggle). On `Vehicle.v_sport1_rayfield_caliburn_inline0`: input change speeds 100 (from 1 / 0.1), `wheelTurnMaxAdd/SubPerSecond` 2000 (from 100 / 130), `turnUpdateMid/MaxSpeedTurnMul` 1.0 (from 0.41 / 0.16). `maxWheelTurnDeg` stays 45, and `TurnChangeMul` is already above 1. Other cars are unchanged. The telemetry window's **Drive model steering** section shows the applied values, and the CSV's `drive model` column names the record.

- **First drive with `steering.yaml`** (2026-11-25, not recorded): the user's verdict was "VERY twitchy (in the best way)". The inverse curve (wheel^(1/1.65)) was still on and boosts small inputs, so part of the twitchiness may be the curve, which was fitted before the settings applied. Next: record a drive, then compare `STEER_CURVE_EXP` 1.65 against 1.0.
- **Recorded drive with `steering.yaml`, curve on** (`telemetry-20261125-123650.csv`, 44 s, Caliburn, up to about 40 m/s, 80 fps). Wheel → yaw peaks at 138 ms (r 0.94). Hardly any steady-hold samples, so this uses a regression of `road wheel est` (138 ms later) on the injected steering angle. The gain is per degree of injected command, against the earlier car (yaw-based estimate, so it includes understeer):

  | Speed (m/s) | Caliburn + yaml, \|wheel\| ≤ 0.5 | Earlier car, no yaml (`-120531`) |
  | --- | --- | --- |
  | 4–9 | 0.55 (r 0.91) | 0.31 |
  | 9–15 | 0.33 (r 0.93) | 0.22 |
  | 15–25 | 0.20 (r 0.75) | 0.08 |
  | 25–45 | 0.21 (r 0.86) | – |

  In degrees, that's about 3× the road-wheel angle at 15–25 m/s (45° lock against 34.85°), and the gain no longer drops above 25 m/s. It still falls from low to mid speed, probably the car's own understeer. With \|wheel\| ≤ 0.2 the fit is weaker (r 0.48–0.80): small inputs at speed are noisy, which fits "twitchy". The curve's slope near center is unbounded (wheel^0.61), so it's the prime suspect.
- **Curve off for the next drive:** `STEER_CURVE_EXP` = 1.0 (linear) is deployed for comparison.
- **Curve-off drive** (`telemetry-20261125-124111.csv`, 41 s, Caliburn, up to 33 m/s): the user's verdict was "unresponsive". Per degree of *injected* command, the game's response is about the same as with the curve: 0.32 / 0.38 / 0.19 / 0.18 for \|wheel\| ≤ 0.5 at 4–9 / 9–15 / 15–25 / 25–45 m/s, against 0.55 / 0.33 / 0.20 / 0.21. Wheel → yaw peaks at 113 ms (r 0.91).
- **So with `steering.yaml`, the game responds to TurnX roughly linearly.** The 1.65 curve measured earlier came from the drive model's input smoothing, which the yaml removes. What's left is our own wheel → TurnX sensitivity. With the curve, 45° of wheel (0.1) sends 0.34 of lock; linear sends 0.17. The curve felt twitchy and linear felt unresponsive, so the right sensitivity is in between. That's a tuning setting (Phase 1 config), not a game limit.
- **Next drive:** linear over ±180° (`DIRECT_STEER_RANGE` 0.4): 45° of wheel sends 25% of lock, between the two.
- **±180° drive** (`telemetry-20261125-124747.csv`, 137 s, Caliburn): the user felt full lock arrive too early, and small adjustments at mid speed were "maybe a little more sluggish than expected, but only by a little". The log agrees: the wheel was past ±180° (clamped at full lock) on 13% of ticks, 28% at 4–15 m/s, in 12 turns lasting 0.3–4.8 s, peaking at 205–377°. p90 was 202° and p99 338°, so the user naturally turns to about ±270–340°.
- **Next drive:** ±270° with curve 1.4. 45° of wheel sends 28% of lock, 90° 46%, 180° 75%, 270° full. If corners feel lazy, try ±240°.
- **±270° curve 1.4 drive** (`telemetry-20261125-125430.csv`, 90 s, Caliburn, up to 38 m/s): "definitely felt a little better, though more tweaking can be done in the future" (user).
  - Full lock is now reached mostly when parked or crawling: the wheel was at 270° or more on 24% of ticks below 4 m/s, 2.8% at 4–15 m/s and never above 15 m/s. Before, at ±180°, it was 28% at 4–15 m/s.
  - Wheel → yaw peaks at **64 ms** (r 0.95), the quickest so far (113–160 ms before).
  - Small inputs track yaw better at speed: r 0.70–0.86 for \|wheel\| ≤ 0.2 (0.29–0.73 in the linear runs).
  - Gain per injected degree above 25 m/s was lower than in earlier runs (0.07–0.09 against about 0.2). The drives differ, so it isn't confirmed. Check whether high-speed steering feels weak.
  - Further tuning (range, curve, per-car lock) goes to the Phase 1 config.

**Dynamic alternative to the `.yaml`: CET `onInit` test** (2026-11-25). `cet/dryverpunk/startup_tweaks.lua` runs from CET's `onInit`, before any save loads. It walks every `gamedataVehicle_Record`, finds each `vehDriveModelData` once, and sets flats from a table of functions of the original value. As a detection test it sets `maxWheelTurnDeg` to 10 on every car. The status window shows the counts. If cars turn much wider after a full game restart, `onInit` is early enough, and steering values can be computed per car in Lua instead of the static `.yaml`. If not, the next option is a TweakXL `ScriptableTweak` (redscript), which runs while TweakXL applies its tweaks.

- **Result: `onInit` works** (2026-11-25). The first three attempts wrote nothing: every `TweakDB:SetFlat` raised "stack index -1, expected userdata, received nil: value is not a userdata". That happened with the flat's name and with its ID, and with integer and float values. The cause was calling it **inside `pcall`**; reads (`GetFlat`) work there. Called directly, it set 81 of 82 drive models' `maxWheelTurnDeg` (one has no such flat). After loading a save, the full-lock turning radius was much wider (user: "a shitty turning radius, it's working").
- **This invalidates the CET runtime override results.** Its `SetFlat` calls also ran inside `pcall`, so they almost certainly never wrote anything. "Runtime changes don't reach the physics" is unproven. Whether a direct `SetFlat` on a spawned car applies is still open.
- CET API note: don't wrap `TweakDB:SetFlat` in `pcall`.
- **Full-lock angle by recording** (road-wheel angle estimated from motion, wheel at 270° or more, 3–12 m/s, median):

  | Recording | Setup | `maxWheelTurnDeg` in TweakDB | Full-lock angle |
  | --- | --- | --- | --- |
  | `-130333` | `onInit` test, writes failed | 45 | 31.1° |
  | `-131433` | `onInit` 10° applied | 10 | **7.3°** |
  | `-131827`, first 10 s | Runtime test, before the button | 45 | 25.3° |
  | `-131827`, after the button (in the car, then re-entered) | Runtime 10° | 10 | 31.1°, no change |
  | `-131941` | After a save reload and respawn | 10 | **8.0°** |

- **Runtime write test** (2026-11-25, telemetry window **Runtime lock test** button: a direct `SetFlat` plus `TweakDB:Update` from `onUpdate`, outside `pcall`; the startup changes were empty in this session, confirmed in `scripting.log`). It doesn't apply live, and not on re-entering the car. It does apply after a save reload and a respawn.
- **Moved to startup** (2026-11-25): `steering.yaml` and the runtime test button are removed. `startup_tweaks.lua` applies the pass-through values to every car's drive model at `onInit`, and TweakXL is no longer needed.
- **So drive-model flats are read when a vehicle spawns.** A runtime write applies to cars spawned afterwards. Changing steering while driving would need writes to the spawned car's own physics data in memory (offsets unknown). Startup writes from `onInit` cover every car from the first spawn.

**Drive model of the test car** (F7 dump, 2026-11-24): `maxWheelTurnDeg` 34.85, `useAlternativeTurnUpdate` true, `perfectSteeringFactor` 1, `wheelTurnMaxAddPerSecond` 100, `wheelTurnMaxSubPerSecond` 145. Speed thresholds are base 9.36, mid 14.39 and max 38.89 m/s. `turnUpdateMidSpeedTurnMul` 0.591, `turnUpdateMaxSpeedTurnMul` 0.353, and the TurnChangeMul values are mid 3, max 1.5. `turnUpdateInputDiffForFastChange` 1, `ForSlowChange` 0, `InputFastChangeSpeed` 1, `InputSlowChangeSpeed` 0.1, `ProgressionPow` 0.8. Read literally:
- the steering lock drops to 59% above 14.4 m/s and to 35% above 38.9 m/s
- steering input can change at 0.1/s for small changes, up to 1/s for full-scale ones (a power curve in between)
- the road wheels turn at most 100°/s outward and 145°/s back

**A/B drives**: override off `telemetry-20261124-221729.csv` (25 s), override on `telemetry-20261124-221842.csv` (28 s, on for the whole run).

- The yaw half-rise after the wheel leaves center was 691 ms off (n=4) vs 388 ms on (n=10), so faster with the override. The samples are small.
- The steady yaw per unit of wheel at 14–39 m/s was 1.4 off vs 4.2 deg/s on. Below 14 m/s it was 48 vs 22. The two runs had different maneuvers, so this isn't a clean comparison.
- The road-wheel angle back-calculated from motion (atan(yaw·L/v), L = 2.8 m assumed) was near 0° at steady inputs of about 0.2 at 14–24 m/s, in both runs.
- **Small inputs still don't steer.** The car drove straight with the wheel at up to +0.13/+0.14 (p90), and the game reported the front wheels centered up to +0.10. With the current mapping that's a stick value of about 0.37. Either the game's deadzone is larger than 0.24, or the slow input rate (0.1/s) keeps small inputs from building up. Hand driving can't separate the two.
- Not known: whether the override takes effect without respawning the car.

**Option B is known** (2026-11-24, from an outside write-up, checked against the source): [Immersive Driving](../references/mods.md) detours `vehicle::BaseObject::UpdateVehicleCameraInput` (address hash `501486464`, which is in this install's `cyberpunk2077_addresses.json`). It writes TurnX at `vehicle::BaseObject + 0x278` after the game has written its own inputs and before the vehicle consumes them. Its offsets are documented for exe 3.0.88.46235, the same build as this install. red4ext-rs can resolve the hash (`addr_hashes::resolve`) and attach the detour with the same `hooks!` machinery as the XInput hook.

Writing TurnX directly skips the XInput stick, its deadzone and the game's input-action mapping. The drive model's `turnUpdate*` smoothing turned out to apply after TurnX, so the flats are changed too (see Result).

**Option B implementation** (`crates/plugin/src/game/input_hook.rs`, 2026-11-24). Exploratory and pinned to game 2.50:

- **Hook:** `addr_hashes::resolve(501486464)` → detour `UpdateVehicleCameraInput`. After the original runs, the detour rewrites TurnX `0x278`, Accelerate `0x264`, Decelerate `0x268` and the forward axis `0x270`. The forward axis is adjusted by the pedal deltas, as Immersive Driving does, and clamped to -1..1. Handbrake and lean are left to the game.
- **Player vehicle only:** each tick, on the game thread, `GetPlayerObject;GameInstance` → `GetMountedVehicle;GameObject` → `IsPlayerDriver` (signatures from NativeDB `globals.json`) gives the vehicle pointer. The detour writes only when its argument is that pointer.
- **Offset sanity check:** the game's own values at the four offsets must be in range and either exactly 0 or a normal float. A tick that fails is skipped and counted as `invalid`.
- **Focus gate:** direct values are published only while the game window has focus. The writes bypass the game's input contexts, so an alt-tabbed pedal press must not move the car.
- **Mixing:**
  - Steering is the wheel over ±270° (`DIRECT_STEER_RANGE` 0.6) with a mild curve: it sends wheel^(1/1.4) (`STEER_CURVE_EXP`, since 2026-11-25). No deadzone compensation. Tried before: linear ±270° (unresponsive), curve 1.65 (twitchy), linear ±180° (lock too early). XInput mode keeps `STEER_RANGE` ±270°. (Since 2026-11-26 the range, curve and deadzone are settings: [Settings](../using/settings.md). The curve's default has since changed; see below.)
  - Throttle and brake are the larger of the game's value and the pedal, with no pedal deadzone. The pedals rest at exactly +1.00, which decodes to 0; add a deadzone in the Phase 1 config only if one ever drifts.
- **Modes:** `Dryverpunk_InputMode()`: 0 off, 1 XInput (Option A), **2 direct (default)**. (Since 2026-12-03: 0 off, **1 direct**; the XInput mode was removed, see Result.) Only the selected path injects. There's no automatic fallback; choose with the `input.mode` setting ([Settings](../using/settings.md)) (until 2026-11-26 an **Input** button in the Dryverpunk window cycled it). The CSV has an `input mode` column.
- **Overlay `direct:` line:** hook on/off, whether the player car is found, calls, player calls, writes, invalid, the injected steer/throttle/brake, and the game's own turn/accelerate/decelerate before our write.
- **Known risks** (accepted while exploring; from the code review):
  - RED4ext terminates the game if the hash is missing, so on another game build the plugin closes the game at load.
  - On another build, fields that moved but read as 0 still pass the sanity check.
  - Scenes with locked driving, and autodrive, aren't gated. The pedals could move the car there; untested.
  - The fields are rewritten by the game every tick: in the direct recording the throttle was exactly 0 on 49% of ticks and the brake on 93%, so the `max()` mixing doesn't latch.

**Three-mode drive**, 2026-11-24 22:34–22:36. Override off in all three. `telemetry-20261124-223453.csv` direct, `-223538` off (unintended, a useful control), `-223620` XInput:

| Metric | XInput | **Direct** | Off |
| --- | --- | --- | --- |
| Smallest steady wheel input that turns the front wheels | 0.125 (0.05–0.10: 0%) | **0.05 (100%)** | never |
| \|wheel\| while the game reports centered (p90) | 0.10 | **0.03** | 0.92 |
| Wheel crosses 0.03 → front wheels off-center | 77–729 ms | **19–25 ms** (once 152) | 1418 ms |
| Wheel → yaw correlation | 0.84 at 0 ms | **0.88 at 0 ms, 0.94 at 291 ms** | 0.01 |
| Analog throttle / brake (distinct values) | 178 / 69 | 210 / 82 | 2 / 2 |

- **Option B works:** the writes reach the game within a frame, small inputs register, and the pedals are analog. The off run shows the effect comes from the injection.
- **Still limited by the drive model:** in direct mode, the road-wheel angle estimated from motion was about 32% of the commanded angle at 4–9.4 m/s (input 0.43). It was only about 3% at 9.4–14.4 m/s and above 14.4 m/s, for small steady inputs (0.09–0.16). The `turnUpdate*` smoothing and the speed multiplier apply after TurnX, so the steering override is needed on top of direct mode. The override now uses near-instant values: input change speeds 100, wheel slew 2000°/s, speed lock multipliers 1.0. The explorer shows a live `road wheel est` next to `wheel steer`.

**Override A/B in direct mode**, 2026-11-25. `telemetry-20261125-104700.csv` override off (23 s, up to 26 m/s), `-104739` override on with the near-instant values (30 s, up to 21 m/s, on for the whole run):

- **The override makes the response slightly quicker:** wheel → yaw correlation peaks at 160 ms off (r 0.88) and 147 ms on (r 0.93).
- **It doesn't change the steady-state gain.** With the wheel held steady for 0.4 s at 4–26 m/s, the road-wheel angle estimated from motion was:

  | Steady command (fraction of 34.85°) | Off | On |
  | --- | --- | --- |
  | 0.05–0.10 | 0.23° | 0.13° |
  | 0.10–0.20 | 0.09° (n=1) | 0.20° |
  | 0.20–0.35 | 0.42° | 0.88° |
  | 0.35–0.50 | 1.38° | 2.17° |
  | 0.75–1.00 | 16.5° | 10.3° |

  Across both runs, where the car stayed below 0.3 g lateral (so not grip-limited), the fit is road wheel ≈ 0.22 · cmd^1.65 of full lock (n=171). Small and medium inputs are cut much more than large ones, so the response curve is non-linear. That's not what the rate and speed flats do, so something else shapes TurnX: an input curve in the drive model, or a flat we don't override yet.
- Caveats: the estimate assumes a kinematic bicycle (L = 2.8 m) and ignores understeer, the maneuvers differ between runs, and whether the override applied (the car was re-entered) isn't confirmed in the CSV.
- **Later:** the override never applied (`pcall`), so both runs are override off. The cmd^1.65 shape was the drive model's input smoothing; with real pass-through values the response is roughly linear (the `steering.yaml` drives above).

**Inverse curve drives**, 2026-11-25, direct mode with wheel^(1/1.65). `telemetry-20261125-120436.csv` override off (31 s, up to 13 m/s, medium and large inputs only), `-120531` override on (48 s, up to 21 m/s, including small inputs):

- **Low speed now feels linear:** override off, below 13 m/s, road wheel ≈ 0.66 · wheel^1.07 of lock, and wheel → yaw correlates at 0.99 with no lag. The two runs' speeds differ, so the earlier 1.65 fit was partly the speed effect below.
- **The gain falls steeply with speed, override or not.** Road-wheel angle per unit of injected TurnX, steady inputs:

  | Speed (m/s) | Wheel 0.02–0.20 | Wheel 0.20–0.50 |
  | --- | --- | --- |
  | 4–9.4 | 0.17–0.19 (on) | 0.38–0.39 (off), 0.37 (on) |
  | 9.4–12 | – | 0.38 (off), 0.34 (on) |
  | 12–14.4 | 0.05 (on) | 0.31 (off) |
  | 14.4–18 | 0.06 (on) | 0.11 (on) |
  | 18–25 | 0.04 (on) | 0.08 (on) |

- **The override has no measurable effect.** Where both runs overlap (4–12 m/s, wheel 0.2–0.5), the gain is the same off and on (0.38 vs 0.34–0.37). The speed drop remains with the speed-lock multipliers set to 1.0. Across four A/B runs, the override has changed nothing beyond noise, so it probably isn't reaching the car's physics. **Later:** it never wrote at all (`SetFlat` inside `pcall`), so these are two override-off runs.
- Small inputs are still cut more than medium ones (0.17 vs 0.37 at low speed), so the curve under-compensates near center.

- Decision (A or B): **B**, direct injection (the default). A stays as a selectable mode.
- Steering input field / call site: TurnX at `vehicle::BaseObject + 0x278`, written in the `UpdateVehicleCameraInput` detour.

**Center response with the engine's wheel angle** (`telemetry-20261130-221131.csv`, 241 s, Villefort Cortes, mostly 8–33 m/s, raining; user: "a lot of sloppiness around the center"). The road-wheel angle is now read from the engine ([task 10](10-wheel-physics.md)), not estimated from motion:

- **The game turns the front wheels by about the square of TurnX.** Over 2,674 steady samples, the angle as a fraction of full lock fits 0.81 · TurnX^1.86, at every speed band from 0 to 40 m/s (so it isn't the speed lock). A second drive (`telemetry-20261130-215100.csv`, 35 samples) fits TurnX^2.03. The startup tweaks remove the smoothing and the speed lock, not this curve.
- **With `steer.curve` 1.4 the net mapping is still convex** (about wheel^1.33): under 3° of rim the front wheels don't move, 10° of rim gives about 0.4°, 40° about 3°. That's the dead-feeling center. A curve near 1.9 would cancel it (net about wheel^0.98).
- The engine's wheel angle follows the rim within the same frame (r 0.97). Yaw rate lags by about 90 ms, and the [aligning torque](08-ffb/08.1-aligning-torque.md) (built on yaw rate) and the force output by about 90–110 ms. The front slip angle from the engine's wheel angle lags by one frame (r 0.94).
- Nothing in the CSV marks rain or wet roads (`bb IsInWater` 0, no surface names), so its share can't be split out. Lateral acceleration still reached 1.37 g (p99).
- **Default changed to `steer.curve` 1.9** (2026-11-30). A value saved by Mod Settings stays, so set it on the page. Next drive: same car, dry if possible, with the new high-speed centering ([08.2](08-ffb/08.2-centering.md#high-speed-centering)).
- **Default changed to `steer.curve` 1.0** (2026-12-02). `startup_tweaks.lua` now sets the drive model's `useAlternativeTurnUpdate` to false, which turns off the game's squared turn branch, so the front wheels follow TurnX linearly and no counter-curve is needed ([Settings](../using/settings.md)). The flat applies to every car in every input mode, so pad and keyboard steering is linear too. The linear branch applies the car's `c0(speed)` lock taper, which the plugin cancels (`steer_taper::update`) whenever it's enabled and `steer.linear_lock` is on, on cars, in any input mode, except while autodrive steers or VR Port's own road curve is live. With `general.enabled` off the taper applies.
