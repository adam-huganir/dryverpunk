---
type: Task
title: "Task 4: XInput steering linearity"
description: Is XInput steering linear, or does the game smooth and limit it?
tags: [task, input, steering, xinput]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Is steering through XInput linear? This task decides between input injection Option A (hook `XInputGetState`) and Option B (write the vehicle's steering input directly). See [Architecture](../architecture.md#components) and the top item in [Risks](../risks.md).

# Pass

Sweep the stick from -1 to +1 in 0.05 steps at several speeds. The car's steering angle follows the input, with no visible smoothing and no speed-dependent limit.

# If it fails

Find where the vehicle stores its steering input and write it directly (Option B).

# Method

[Task 5](05-vehicle-telemetry.md) found no script getter for the road-wheel steer angle. So the test compares the injected stick (`wheel steer` in the telemetry CSV; it's linear in the wheel position) with the car's response: yaw rate, lateral g and `AreFrontWheelsCentered`. In steady cornering, yaw rate ≈ v · δ / wheelbase. So at a fixed speed, yaw rate should scale linearly with the stick if steering is 1:1. A lag between the stick and the yaw rate shows smoothing, and a yaw-rate ceiling that drops with speed shows a speed-dependent limit.

# The game's steering pipeline

NativeDB shows the steering smoothing and speed limit as TweakDB flats on each car's `vehicleDriveModelData`: `turnUpdateInput*` (input rate limiting), `turnUpdate*Speed*` (speed-dependent lock and rate), `wheelTurnMaxAdd/SubPerSecond` (road-wheel slew), and `maxWheelTurnDeg` (lock). See [NativeDB vehicle findings](../references/nativedb.md#steering-pipeline-tweakdb-vehicledrivemodeldata). The telemetry explorer shows them per car. If the test shows smoothing or limiting, the first fix to try is overriding these flats with TweakXL or `TweakDB:SetFlat`, before Option B.

# Option A implementation

`plugin/src/xinput.rs`, built 2026-11-24:

- **Hook:** game 2.5 imports only `XInputGetState`, from `XINPUT9_1_0.dll` (dumpbin). The plugin detours it in `on_load` through RED4ext's hooking (`hooks!` + `SdkEnv::attach_hook`). It falls back to `xinput1_4.dll` or `xinput1_3.dll` if that module isn't loaded.
- **Controller 0:** wheel → left stick X (linear over the full wheel range, 900° in G HUB), throttle pedal → right trigger, brake pedal → left trigger.
  - A real pad's other inputs pass through, and each trigger takes the higher of pad and pedal.
  - With no real pad, controller 0 reports as connected while injection is active.
  - The packet number is bumped whenever the injected values change.
- **Thread safety:** the game loop publishes values through atomics, so the detour never locks.
- **Active:** while the wheel is open and readable. Injection turns off when the `Running` state exits or the plugin unloads.
- **Pedal safety:** each pedal counts as released until its axis has reported once. Before the first device report every axis reads 0, which would decode as half pressed.
- **Pedal axes:** throttle = Y, brake = Rz, clutch = slider 0. This is the usual Logitech layout and matches the axes that rest at +1.00, but it's **not confirmed per pedal** yet. The overlay's `inject:` line shows the decoded values, so you can check by pressing each pedal.
- **Overlay:** the `xinput:` line shows whether the hook is on, whether injection is active, the number of calls for controller 0, whether a real pad is present, and the raw injected values.
- **Conflicts:** none on this install. There's no ViGEm or x360ce, and no other XInput proxy DLL in `bin/x64`.

# Result

Partial. Option A works: the hook attached, and the game received the injected steering and analog pedals. But steering through it isn't linear or immediate. Two causes were on our side and are now fixed: the game's stick deadzone and the full-range mapping. The game-side smoothing and speed limit still need the TweakDB experiment.

# Findings

First wheel drive, 2026-11-24 (38.6 s, up to 47 m/s, gears R–5, CSV `telemetry-20261124-215828.csv`), with linear full-range steering (±450° wheel = full stick):

- **Input reaches the game.** The log shows `hooked XInputGetState in XINPUT9_1_0.dll`. The vehicle property `acceleration` became analog (145 distinct values, 0–1), which the keyboard can't produce, and `deceleration` reached 0.57. `AreFrontWheelsCentered` follows the wheel.
- **Deadzone:** with the wheel held steady at |steer| ≤ 0.25 (wheel fraction), the game reported the front wheels centered on every tick. They went off-center only at full lock. That matches the standard XInput left-thumb deadzone of 0.24 (7849/32767), about ±108° of a 900° wheel doing nothing. The sample between 0.15 and 0.25 is sparse.
- **Delay:** from the wheel crossing 0.10 to the game reporting the front wheels off-center took 230–500 ms (median about 300 ms; one outlier of 1.5 s). The wheel-to-yaw correlation stays flat out to about 400 ms rather than peaking, which fits a rate-limited response. Likely the `turnUpdateInput*` and `wheelTurnMaxAddPerSecond` flats.
- **Speed-dependent limit:** the steady-state yaw rate per unit of steering was 28.6 deg/s at 10–20 m/s, 6.0 at 20–30 m/s and 4.5 at 30–40 m/s. That's far below the geometric v·δ/L, and it falls with speed: likely the `turnUpdate*SpeedTurnMul` flats. The samples are small and include sliding.
- The user's verdict: "definitely not responsive".

Changes made after this drive (`plugin/src/lib.rs`, `stick_from_wheel`):

- **Steering range:** ±270° of wheel (540° lock to lock, `STEER_RANGE = 0.6`) now gives full stick.
- **Deadzone compensation:** the wheel's center maps just past the game's deadzone (`GAME_STICK_DEADZONE = 0.24`), so any rotation steers. Within ±0.002 of center the stick stays at 0.

Both become TOML settings in Phase 1.

Second wheel drive, 2026-11-24 (43 s, up to 21 m/s, CSV `telemetry-20261124-220948.csv`), with the new mapping:

- **Deadzone fixed:** with the wheel held steady at 0.15–0.20 (about 70–90° of wheel), the game reported the front wheels off-center on 100% of ticks. Before, 0% up to 0.25.
- **Faster start:** from the wheel crossing 0.03 to the game's front wheels off-center took 77–126 ms (an outlier of 960 ms), down from about 300 ms.
- **Yaw still lags:** steering correlates best with yaw rate 250–370 ms later (0.75, vs 0.65 at 0 ms). That's part vehicle dynamics and part game smoothing. At moderate steering (0.15–0.20) the yaw rate was only 1–3 deg/s at 9–15 m/s. The response is weak until larger inputs.
- **Pedals:** brake reached 1.00 this time; the 0.57 before was a partial press.

Next:

1. ~~Drive again with the new mapping.~~ Done: the deadzone is fixed, but there's still a weak and lagging yaw response.
2. Read the car's `vehDriveModelData` steering flats from the explorer's **Drive model steering** section.
3. Try pass-through values for the `turnUpdate*` and `wheelTurnMax*PerSecond` flats (CET `TweakDB:SetFlat` first, TweakXL `.yaml` once settled), and re-measure the delay and the speed gain.

**Steering override toggle** (telemetry window, `STEERING_OVERRIDES` in `cet/cyber-dryver/telemetry.lua`, added 2026-11-24):

- The button changes the current car's `vehDriveModelData` flats with CET `TweakDB:SetFlat`, then calls `TweakDB:Update` on the record:
  - `turnUpdateInputFast/SlowChangeSpeed` and `wheelTurnMaxAdd/SubPerSecond` × 10
  - `turnUpdateMid/MaxSpeedTurnMul` and `turnUpdateMid/MaxSpeedTurnChangeMul` raised to at least 1.0
- Each value is read back to confirm the change. Clicking again, reloading mods or quitting restores the originals.
- The **Drive model steering** section shows the overridden values next to the originals.
- The CSV gets a `steering override` column, so A/B drives are labeled.
- The game may only read drive-model data when a car spawns, so re-enter or respawn the car after toggling. Whether a toggle takes effect live is itself one of the things to find out.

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

Writing TurnX directly skips the XInput stick, its deadzone and the game's input-action mapping. Whether the drive model's `turnUpdate*` smoothing applies before or after TurnX is unknown. If after, the steering override is still needed.

- Decision (A or B): A so far. B only if the TweakDB overrides can't remove the smoothing.
- Steering input field / call site (if B):
