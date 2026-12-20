---
type: Task
title: "Task 16.1: signal, steering, drag and car"
description: "Brief for the first rewrite step: the four leaf modules (the reading trackers, the steering math, the air and rolling drag, and the car state types), which depend on nothing else in the crate."
tags: [task, refactor, core, steering, physics]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-19
---

Part of [task 16: Hand rewrite of the core crate](../16-core-rewrite.md).

# In short

| Module | Lines | What it is | Old tests |
| --- | --- | --- | --- |
| `src/signal.rs` | 133 | Two small trackers: how fast a reading changes (`Rate`), and how long a value has held (`Since<T>`) | 3 |
| `src/steering.rs` | 176 | The rim position to the game's `TurnX`, and back from the tires' angle to the rim; the VR Port's cabin wheel curve | 5 |
| `src/drag.rs` | 145 | Air drag from the body's bounding box (`physics.air_drag`), and a tire's rolling resistance | 3 |
| `src/car.rs` | 194 | The car state the plugin reads each tick: `Motion` (from the game's API) and `Chassis` (from physics memory) | 1 |

None of them depend on another module in the crate. They're a warm-up for the workflow: the brief, your design, the harness, the review and the PR. Only `Since` is stateful with a clock, and it already takes `now` as an argument. The aim is the same outputs, bit for bit, from the same inputs, with whatever types and names you like.

# Who uses them

The harness compares only the public API, but your API has to cover these callers by the switch.

| Item | Callers |
| --- | --- |
| `signal::Rate` | `plugin/src/game/transmission.rs` (the RPM's rate of change, `rpm_rate`) |
| `signal::Since<T>` | `src/gearbox.rs`: how long the gear has held (`SettledGear`, `SeatWait`) and which side the lever is on |
| `steering::CENTER_EPSILON` | `plugin/src/game/input_hook.rs`: inside it, the wheel leaves the game's own steering alone |
| `steering::steer_command` | `plugin/src/tick/mapping.rs` wraps it (with the settings and the VR state), and `tick/mod.rs` calls the wrapper each tick |
| `steering::follow_position` | `plugin/src/tick/mod.rs`: the autodrive follow, where the rim follows the tires |
| `steering::CABIN_LOCK_DEG` | `plugin/src/tick/mapping.rs`: the steering range with the VR cabin lock |
| `drag::factor`, `rolling_impulse`, `ROLLING_RESISTANCE` | `plugin/src/game/resistance.rs`: the air drag write and the rolling resistance in each physics step |
| `car::Motion` | Built in `plugin/src/game/player_vehicle.rs`. Read by `src/ffb/` (aligning, impact, mod) and `src/telemetry_export/` (`to_local` for the local acceleration) |
| `car::Chassis` | Built in `plugin/src/game/wheel_phys.rs`. Read by `src/ffb/` (`airborne`, `front_off`, `front_wheels`, `wheels`, `road_wheel`, fields) and `plugin/src/tick/mod.rs` (`road_wheel`) |
| `car::test_chassis` | A `#[cfg(test)]` helper that the `ffb` tests share (aligning, road, mod) |

`Chassis::wheel_linear_speed` and `Chassis::driven_wheel_speed` have **no callers** outside their own test. You decide whether to keep them. If you drop them, the harness has nothing to compare for them; note the decision on this page.

# signal

## `Rate`

The smoothed rate of change of a reading, per second.

- **State:** the last reading (`Option<f32>`) and the smoothed rate (`f32`, starting at 0).
- **`update(value: Option<f32>, dt: f32, tau: f32) -> f32`,** in this order:
  1. If `value` is `None` or not finite: reset everything (no last reading, rate 0) and return 0.
  2. Store `value` as the last reading. If there was a last reading before:
     - with `dt` in `0.0005..0.25` (half-open): `raw = (value - last) / dt`, then `rate += (raw - rate) * (dt / (max(tau, 0) + dt))`;
     - with `dt >= 0.25` (a stalled frame): rate = 0;
     - otherwise (`dt < 0.0005`, or `dt` NaN): the rate is unchanged, but the last reading is still replaced.
  3. Return the rate. The first reading after a reset returns 0.
- **`get()`** returns the rate as of the last update.
- **Why the smoothing:** the game can update a reading less often than the plugin ticks (physics at 60 Hz under a 144 Hz frame rate). The raw difference is then 0 on most ticks and a multiple of the real rate on the others.
- **Constant:** the `dt` window, `0.0005..0.25` s (an associated const, `Rate::DT`).

**Old tests in plain words:**
- A reading that rises 1 per second but changes only every third tick, at 180 ticks per second with `tau` 0.04: once settled (the second half), every output is between 0.7 and 1.3.
- No reading or NaN gives 0. The first reading after that gap gives 0. A 0.5 s tick gives 0.

## `Since<T>`

A value and when it started; the clock starts again whenever the value changes.

- **`update(value, now) -> bool`:** returns true and restarts the clock when there's no value yet, or when the value differs from the last (`PartialEq`). Otherwise it returns false and leaves the start time alone.
- **`elapsed(now) -> Option<Duration>`:** `None` with no value. Otherwise the time since the start, saturating at zero if `now` is before it.
- **`clear()`:** no value, so the next `update` starts the clock.
- `Default` is empty. `T` needs no `Default`.

**Old test in plain words:** an empty tracker has no elapsed time. The first value starts the clock, and the same value 50 ms later doesn't restart it (elapsed is 50 ms). A new value restarts it. After `clear` the elapsed time is `None`, and the next update restarts the clock.

# steering

**Constants:**

| Name | Value | Meaning |
| --- | --- | --- |
| `CENTER_EPSILON` | 0.002 | Wheel jitter around center that stays at exactly zero; also the smallest nonzero output |
| `CABIN_LOCK_DEG` | 325.0 | The VR Port's cabin wheel lock to lock (±162.5°) |
| `CABIN_LINEAR_DEG` | 112.375 | Linear coefficient of the cabin curve |
| `CABIN_CUBIC_DEG` | 50.125 | Cubic coefficient |
| `CABIN_HALF_LOCK_DEG` | `CABIN_LINEAR_DEG + CABIN_CUBIC_DEG` = 162.5 | The cabin wheel's angle at `TurnX = 1` |

**The cabin curve:** `cabin_deg(n) = 112.375·n + 50.125·n³` degrees for `TurnX = n` (private). Written as `CABIN_LINEAR_DEG * n + CABIN_CUBIC_DEG * n * n * n`.

## `cabin_input_for_angle(degrees) -> f32`

The `TurnX` that puts the cabin wheel at `degrees`; the inverse of the curve.

- Not finite, or exactly 0 (including −0.0): return +0.0.
- `target = min(|degrees|, 162.5)`. Start from `n = target / 162.5`, then do **exactly 4** Newton steps: `err = cabin_deg(n) - target`, `deriv = CABIN_LINEAR_DEG + 3.0 * CABIN_CUBIC_DEG * n * n`, `n -= err / deriv`.
- Return `n.clamp(0, 1)` with the sign of `degrees` (`copysign`).

## `direct_steer(wheel, range, curve) -> f32`

`TurnX` from the rim without the cabin lock: ±`range` of the wheel is full lock, through the curve setting `steer.curve`.

- `s = clamp(wheel / range, -1, 1)`, `mag = |s|`.
- `mag <= CENTER_EPSILON`: return 0.0.
- Otherwise: `scaled = (mag - CENTER_EPSILON) / (1 - CENTER_EPSILON)`, and return `signum(s) * (CENTER_EPSILON + (1 - CENTER_EPSILON) * scaled.powf(1 / curve))`.
- The rescale keeps `curve > 1` from jumping off center. The output starts at `CENTER_EPSILON` because below it the input detour leaves the game's own steering in place.
- **Edge cases the harness will hit:** `range` 0 gives ±inf (or NaN for `0/0`), and NaN goes through the clamp, so the output is NaN. `curve` 0 gives `powf(inf)`. Copy what the old code does; don't add guards.

## `steer_command(wheel, range, curve, cabin_lock) -> f32`

- With `cabin_lock`: `cabin_input_for_angle(clamp(wheel / range, -1, 1) * CABIN_HALF_LOCK_DEG)`. The curve is ignored.
- Otherwise: `direct_steer(wheel, range, curve)`.

## `follow_position(road_wheel, max_turn_deg, steer_range, cabin_lock) -> f32`

The rim position (±1 over half the rotation) that matches the front tires' angle, for the autodrive follow.

- `n = clamp(to_degrees(road_wheel) / max_turn_deg, -1, 1)`.
- With `cabin_lock`: `rim = cabin_deg(n) / CABIN_HALF_LOCK_DEG`. Otherwise `rim = n`.
- Return `rim * steer_range`.

**Old tests in plain words:**
- **Pinned values** (range 0.6): −0.9 with curve 1.4 gives −1; 0.6 gives 1. 0.3 with curve 1 gives 0.5 (±1e-3). 0.3 with curve 1.4 gives 0.6095, and −0.3 gives −0.6095. Just past the dead band (curve 1.9), the output is above `CENTER_EPSILON` and below 0.01. Exactly at the band's edge it's 0.
- **Cabin inverse:** 0 and NaN give 0. For 14 angles from −162.5° to 162.5°, the curve applied to the result gives the angle back within 1e-3. ±220° gives ±1.
- **Cabin lock 1:1:** with range 325/900 and curve 1.9 saved, one degree of rim puts the cabin wheel at 1° (±1e-3).
- **Follow, linear:** fractions −1 to 1 of a 35° lock come back as the same fraction of range 0.6. Twice the lock clamps to the range.
- **Follow with the cabin lock** inverts `steer_command` within 1e-3.

# drag

**Constants** (only `ROLLING_RESISTANCE` is public):

| Name | Value | Meaning |
| --- | --- | --- |
| `AIR_DENSITY` | 1.2 kg/m³ | |
| `GAME_FORCE` | 1.05 N per factor per (m/s)² | The game's drag force per unit of `airResistanceFactor`, measured on the Avenger |
| `FRONT_FILL` | 0.85 | The share of width × height a car's front fills |
| `HEIGHTS` | `[1.25, 1.35, 1.8, 2.35]` m | Body heights: sports car, saloon, SUV or van, truck |
| `COEFFICIENTS` | `[0.30, 0.33, 0.42, 0.70]` | Their drag coefficients (the approach is Let There Be Flight's `DragAreaOf`, MIT, credited in the code comment; the credits page lists Let There Be Flight only for offsets) |
| `BIKE_SHARE` | 0.6 | A motorcycle's share of its front |
| `BIKE_RIDER` | 0.35 m² | The rider, added |
| `ROLLING_RESISTANCE` | `0.012 * 9.81` m/s² | A road tire's rolling resistance, 0.012 g |

These are the clearest case for your config-struct style (a `DragModel` or `Body` with `Default`). The harness will check your defaults against these values.

## `rolling_impulse(velocity: [f32; 3], mass, dt) -> Option<[f32; 3]>`

What rolling resistance takes off a body's momentum in one physics step.

- `speed = sqrt(sum of v²)`, summed in x, y, z order.
- `None` unless all of these hold: `speed > 0`, `speed` is finite, `mass` is in `10..=200_000`, and `0 < dt <= 0.1`. NaN fails every one.
- `lost = min(ROLLING_RESISTANCE * dt, speed)`. Return each component as `-v / speed * lost * mass`, in that order of operations.

## `coefficient(height) -> f32` (private)

Piecewise linear over `HEIGHTS` and `COEFFICIENTS`:
- at or below 1.25: 0.30;
- otherwise, the first segment `i` with `height <= HEIGHTS[i]`: `t = (h - H[i-1]) / (H[i] - H[i-1])`, and the result is `C[i-1] + t * (C[i] - C[i-1])`;
- above 2.35: 0.70.

## `drag_area(width, height, bike) -> Option<f32>`

- `None` unless `width` is in `0.2..=5.0` and `height` is in `0.4..=5.0`.
- `front = width * height * FRONT_FILL`.
- A bike: `BIKE_SHARE * front + BIKE_RIDER`. A car: `coefficient(height) * front`.

## `factor(width, height, bike) -> Option<f32>`

`0.5 * AIR_DENSITY * area / GAME_FORCE`, from `drag_area`.

**Old tests in plain words:**
- **Real vehicles:** the drag areas of the Avenger, Caliburn, Mackinaw, Emperor, a truck and a bike (boxes measured in game) fall in realistic ranges, in the order Caliburn < Avenger < Emperor < Mackinaw < truck.
- **Rolling resistance:** at 10 m/s it takes exactly 0.012 g against the motion. Rolling from rest for 600 steps, a 0.8% slope holds and a 3% slope rolls off at the slope less the resistance. Zero velocity, NaN mass and a zero `dt` all give `None`.
- **Factor:** the Avenger's is 0.35 to 0.5, about a sixth of the game's 2.4. Zero width, NaN height and a 40 m height give `None`.

# car

Mostly plain data with a few methods.

## `Motion`

Copy and Debug, all fields public. In order:
- `v_x`, `v_y` (m/s; lateral is right positive);
- `heading` (rad, counter-clockwise from world +x);
- `pitch`, `roll` (rad);
- `world_velocity: [f32; 3]`;
- `forward: [f32; 2]` (the flat forward unit vector);
- `axes: [[f32; 3]; 3]` (the car's `[right, up, forward]` unit axes in world space);
- `in_air: bool`;
- `wheel_slip: f32`;
- `collision_force: [f32; 3]`.

The field comments in `src/car.rs` give each one's source in the game API.

- **`to_local(v) -> [f32; 3]`:** for each axis in order, `axis[0]*v[0] + axis[1]*v[1] + axis[2]*v[2]`, summed left to right.
- **`flat_axes(forward: [f32; 2]) -> [[f32; 3]; 3]`:** `[[fy, -fx, 0], [0, 0, 1], [fx, fy, 0]]`.

## `Chassis`

Copy and Debug, all fields public. Wheels are numbered 0 front left, 1 front right, 2 rear right, 3 rear left. On a motorcycle: 0 front, 1 rear, and 2 and 3 all zeros. The fields:
- `yaw_rate`;
- `steer_deg: [f32; 2]` (left positive);
- `contact: [bool; 4]`;
- `damper_force`, `ground_speed: [[f32; 2]; 4]`, `load`, `spring_compression`, `suspension_travel`, `tire_radius`, `angular_vel`, `driven: [bool; 4]`;
- `position: [f32; 3]`;
- `axles: Option<(f32, f32)>`;
- `two_wheels: bool`;
- `mass: f32`.

The methods:
- **`airborne()`:** no wheel in contact. All four `contact` entries count, even on a bike.
- **`front_wheels()`:** `&[0, 1]`, or `&[0]` on two wheels. `wheels()`: `&[0, 1, 2, 3]`, or `&[0, 1]`. Both return `&'static [usize]`.
- **`front_off()`:** none of the front wheels in contact.
- **`road_wheel()`:** the mean front road-wheel angle in radians, **right** positive (the FFB's convention, the opposite of `steer_deg`). Exactly: `-(sum of steer_deg over front wheels).to_radians() / count`, so the sum is in degrees, then converted, negated and divided.
- **`wheel_linear_speed(w)`:** `None` if `w` is out of range for `tire_radius` or `angular_vel`, or unless `radius > 0` and `omega` is finite. Otherwise `omega * radius`.
- **`driven_wheel_speed()`:** the mean of `wheel_linear_speed` over `wheels()` that are `driven` and have one; `None` if none do. It adds them in wheel order, then divides by the count. (No callers; see above.)

**`test_chassis(front_damper, contact)`** (test only): all four contacts set to `contact`, front dampers as given and the rears 0, a load of 3700 N on each wheel, a mass of 1500 kg, everything else zero, `None` or false. The `ffb` tests use it, so the new crate needs an equivalent when `ffb` is rewritten (step 5), not now.

**Old test in plain words:** with radii `[0.35, 0.35, 0.40, 0.40]`, angular speeds `[20, 20, 50, 60]` and only the rears driven, the tread speeds are 7, 20 and 24 m/s and the driven mean is 22. A zero radius gives `None`, so the driven mean is `None` too.

# Getting bit-for-bit equal floats

The harness compares floats bit for bit. The same operations in the same order give the same bits, but a mathematically equal rewrite may not. Places to watch:

- `direct_steer`: `(1.0 - CENTER_EPSILON) * scaled.powf(1.0 / curve)`. Writing `scaled.powf(curve.recip())` is the same; `scaled.powf(1.0).powf(...)` or `exp(ln(...) / curve)` is not.
- `road_wheel`: sum in degrees, then `to_radians`, then negate, then divide. Converting each wheel first gives different bits.
- `rolling_impulse`: `-v / speed * lost * mass`, left to right. Precomputing `lost * mass / speed` changes the last bit.
- `to_local`: a dot product, summed left to right; `mul_add` changes the bits.
- `cabin_input_for_angle`: exactly 4 Newton steps. A convergence loop that stops early differs.

If you deliberately reorder something, say where in the PR. The harness then allows a few ulps there, with the reason written at the assertion.

# What the harness will check

`equiv/tests/signal.rs`, written against your API once it exists:

- **signal:** random sequences of readings (some `None` or NaN), `dt` values (including below 0.0005, above 0.25 and NaN) and `tau` values (including negative), comparing the rate at every step. Random `Since<i32>` sequences of values and times, including going back in time.
- **steering:** every function on random inputs, plus inputs taken from the edges (0, −0.0, ±`CENTER_EPSILON`·range, ±range, ±162.5°, NaN, inf, range 0, curve 0). The constants compared exactly.
- **drag:** random boxes and velocities across the sane limits, the limits themselves, NaN. The default config compared with the old constants.
- **car:** random `Motion` and `Chassis`, built in both crates from the same numbers, with every method compared, on cars and bikes, with wheel indices up to 5 for `wheel_linear_speed` if it's kept.
- **The old tests' scenarios**, run through both crates.

# Design notes

These are suggestions only; the design is yours.

- **Rate:** maybe hold `tau` and the `dt` window as fields (`Rate::new(tau)`), since every caller passes the same `tau` each tick. The harness adapter can then pass `tau` once.
- **Steering:** a `Steering` value holding range, curve and cabin lock, with `command(wheel)` and `follow(road_wheel, max_turn_deg)`, and the cabin curve as its own type (`CabinCurve` with `angle(n)` and `input_for(angle)`). `CENTER_EPSILON` is used by the input hook too, so it needs a public home.
- **Drag:** a `DragModel` with `Default` for the tuning, and methods for `factor` and `rolling_impulse`.
- **Car:** the wheel numbering is the obvious place for an enum or newtype (`Wheel::FrontLeft`, an `Axle`). `Motion` and `Chassis` stay mostly data; how they're built belongs to the plugin (phase 2).

# Result

Pending. `signal` matches: `Rate` and `Since` (`core/src/util/time.rs`) pass `equiv/tests/signal.rs`, with random sequences, steady ticks and the old tests' scenarios (1,024 cases each). `steering`, `drag` and `car` are still to come.
