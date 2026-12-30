---
type: Task
title: "Task 16: Restyle and split for 1.0"
description: "Can the code be split into separate mods and brought to the owner's style, with the owner designing the subjective parts and an agent porting the rest, while every feature keeps working as it does now?"
tags: [task, refactor, style, architecture]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

# Question

The code was written by AI and isn't in the owner's style ([Code style](../contributing/code-style.md)). Can it be split into separate mods ([Split into mods](../design/mod-split.md)) and restyled for 1.0, keeping every feature as it is now?

# Who does what

- **The owner designs the subjective areas,** meaning gameplay rules, feel tuning, and UX and defaults. He designs their types, and writes any part he wants.
- **An agent ports the objective areas** to the style guide: formats, protocols, device and memory plumbing, and formulas. For each area it sketches the shape first, and ports only after the owner approves the sketch. It also adapts callers, and never rewrites the owner's code without asking.

# Behavior

Features stay as they are now, but ports don't have to be bit-for-bit equivalent. The equivalence harness on the `v1/core-rewrite-setup` branch (`equiv/`, comparing old and new code on random inputs) is a tool where a comparison is cheap, not a gate. The in-game checks decide. The `.drvp` format is free to change.

# How much is subjective

Measured over every `.rs` file on 2026-12-20:

| Crate | Lines | Tests | Code | Comment share of text | Consts | Statics | Free fns | Fns over 60 lines |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| core `crates/core/src/` | 15.1k | 4.6k | 7.5k | 36% | 287 | 0 | 154 | 11 |
| `crates/plugin/` | 17.4k | 2.3k | 11.9k | 27% | 246 | 114 | 375 | 27 |
| `crates/binds/` | 1.7k | 0.6k | 0.9k | ~17% | 26 | 0 | 7 | 1 |
| `crates/overlay/` | 2.3k | 0.3k | 1.7k | ~8% | 29 | 0 | 28 | 6 |

About half of the core (~7.7k lines) and a third of the plugin (~5.5k lines) are subjective. Every file breaks the comment rules, with about 130 lines of history in comments. The biggest offenders: `crates/core/src/gearbox.rs` (4.1k lines; an 80-line header, 65 consts, 34 free fns, one `decide()` with a 20-field input), `crates/plugin/src/tick/mod.rs` (2.5k lines, a 473-line function) and `crates/plugin/src/game/transmission.rs` (1.6k lines, a 303-line function).

| Area | Subjective | Who |
| --- | --- | --- |
| `gearbox` | Gameplay rules and feel throughout | Owner designs |
| Rules in `tick/` (PRND, blinker, autodrive follow, gating) and `transmission.rs` (rev matching) | Gameplay and feel, mixed with orchestration and memory writes | Owner designs the rules; agent separates them |
| `ffb/` | Feel tuning: gains, frequencies, fades, curves | Owner designs the types; agent ports the formulas |
| `clutch` and its hook | Feel and gameplay | Owner designs |
| `settings/schema.rs` | UX and defaults | Owner decides the content |
| `steer_taper`, `resistance`, `rev_lights`, VR dash mounts | Small choices | Owner reviews; agent ports |
| Hook statics, `drvp`, `telemetry_export`, `directinput`, `profile`, `memscan`, `env_scan`, offsets, natives, `crates/binds/`, `crates/overlay/` | Objective | Agent ports |

# Priority

0. Settle [Split into mods](../design/mod-split.md), then make the empty crates.
1. `gearbox`: traits per shifter, the rules as owned components, feel values as config. One rule at a time, from [Gearbox rules](../design/gearbox-rules.md), so the owner can settle the style on real code. This comes before more objective ports (6).
2. The rules hidden in the plugin (`transmission.rs`, and PRND, blinker and autodrive in `tick/`) move into types the owner designs.
3. `ffb`: an effect trait and config structs.
4. `clutch` with its hook.
5. Settings content review.
6. The objective core, one sketch-approved area at a time.
7. Plugin plumbing: statics into per-subsystem owners, splitting `tick/mod.rs`, typed errors on memory reads.
8. `crates/binds/` and `crates/overlay/`.

# Decisions

- **One DLL for 1.0** (2026-12-21): the crates stay, the second DLL waits ([Split into mods](../design/mod-split.md#decisions)).
- **The open PR stack (#101 to #104)** (2026-12-21): the owner reviews it and ports the features he wants by hand, instead of merging it first.
- **The paddles act like a real dual clutch** (2026-12-22): in the new gearbox, strict clutch only affects the H-shifter. In the old one it also raises the paddles' stall speeds, stops the throttle from starting the engine and turns off some rev matching. Players who use both would notice, so it goes in the changelog when the new gearbox replaces the old one.
- **The new gearbox's types follow a real car** (2026-12-23): `Car` has the engine and the drivetrain, and the drivetrain has the clutch and the gearbox, so the gear is `car.drivetrain.gearbox.current_gear`. The current gear stays in with the clutch disengaged; the gear written to the game is separate (`Decision::game_gear`). What the mod makes up about the engine (stalling, starting) is in `car.engine.simulated`, apart from what is read from the game. A part can reach the rest of the car: `car.gearbox()` is the gearbox with the car attached (`InCar<Gearbox>`), read-only, so `car.gearbox().speed_for(gear, rpm)` can use the engine. Facts about the car are methods on its parts; rules that depend on settings stay outside. Writes go down from the top (`car.drivetrain.gearbox.current_gear = ..`).
- **A paddle downshift that would over-rev is refused** (2026-12-22), as in a real dual clutch: the driver pulls again. In the old gearbox it waits while the paddle is held and goes in once the car is slow enough. Also for the changelog.
- **The handbrake opens the automatic clutch at any speed with the throttle released** (2026-12-26), for the paddles and for the lever without strict clutch, so locked rear wheels don't drag the engine down. With the throttle pressed the gear stays in at speed; near a stop the clutch opens either way. The old gearbox did this at speed only with the mod's own clutch in a forward gear, whatever the throttle. Also for the changelog.
- **Strict clutch keeps its shorter time to save a stall** (2026-12-27): 0.5 s instead of 1 s, as in the old gearbox (`EngineConfig::strict_stall_recovery_time`).
- **A throttle start keeps the gear** (2026-12-27), for the lever in neutral and for the paddles in any gear. The old gearbox put the car in the gear for its speed, from neutral or R too, and ignored the lever until it moved. Also for the changelog.

# Gearbox: where it stands

As of 2026-12-29, on branch `v1/logic`. The new gearbox is `crates/input/src/gearbox/`. The game runs it since 2026-12-28, through `crates/plugin/src/tick/driving/` and `game/gear_writer.rs`, driven on 2026-12-29 with a few checks left ([In-game checks](../contributing/in-game-checks.md#the-new-gearbox)). Nothing uses the old one (`crates/core/src/gearbox.rs`) any more, tests included: it can be deleted.

**How the work goes:** the files started as prototypes with `todo!()` bodies. The agent explains what the old code did, and the owner makes the open decisions. Then either of them fills it in: the agent reviews what the owner writes, and writes the tests. Names and style follow `ADAMS_RUST_STYLE_RULES.md` in the repo root (untracked, newer than [Code style](../contributing/code-style.md)). The rules to port are in [Gearbox rules](../design/gearbox-rules.md), which uses the old code's names.

| File | State |
| --- | --- |
| `car.rs` | Done (types only): `Car`, `Motion`, `Drivetrain`, `Gearbox`, and `InCar`, a part that can reach the rest of the car |
| `engine.rs`, `gear_table.rs`, `pedals.rs`, `shifter.rs`, `paddles.rs` | Done and tested (`crates/input/tests/gearbox_*.rs`) |
| `input.rs` | Done (types only): the driver's `Controls` |
| `clutch.rs` | `AutoClutch` done and tested; `ClutchMode::new` done; `engagement` done and tested; `SlippingClutch`, when the mod's own clutch works the gear, done and tested |
| `refusal.rs` | Done and tested. `Decision::refusal_buzz` is for the wheel |
| `stall.rs` | Done and tested |
| `lever.rs` | Done and tested, alone and with the paddles |
| `control.rs` | `new`, `restart` and `update` (clutch pedal, shifter, current gear, automatic clutch, refusals, stalling, starting, hold, shift sounds, `Decision`) done and tested, the lever's rules with stand-in shifters |
| `starter.rs`, `hold.rs` | Done and tested |
| `prnd.rs` | Done and tested. Not part of `DrivetrainControl`: the plugin runs one or the other |
| `shift_sound.rs` | Done and tested. `Decision::shift_cue` is for the plugin to play, if `gearbox.shift_sound` is on |
| `rev_match/` | done, tested and connected: `RevMatch` runs the parts, and `Decision` gets the engine speeds to write and the throttle, already cut or raised. Decided (2026-12-28): strict clutch turns its parts off for the lever only, except `ClutchPull`, which does what a real clutch does; `ClutchPull` only works as a gear goes in, so without the mod's own clutch a half-pressed pedal is open or closed; strict clutch still writes the gear's engine speed, but no longer cuts the throttle just after a gear goes in; a gear after the automatic clutch waits for the engine also when it revs above the stall speed; the game's own gear change (`gearbox.game_shift`) isn't ported |

**Helpers** (the owner's request, all done): what is worked out in several places becomes a method on the object that owns the data. Only a move, with the same behavior. The owner approved the shapes (2026-12-28). Done: the forward gear in its car, `car.gearbox().gear(n)`, a `ForwardGear` with `rpm_for`, `speed_for`, `rpm_error_for`, `top_speed`, `stall_speed_for`, `over_revs`, `fits_speed` and `revs_fit`. Each rule about it stays in its own file. Also done, the small ones:

- `car.motion`: `rolling_against(gear)` (over 1 m/s the wrong way) and `standing_still()` (under 0.3 m/s).
- `car.engine`: `simulated.running()` and `spec.rpm_range()`. `rev_match/` can use the second.
- `car.clutch()`: `slipping()`, `engine_near_stall()` and `stalled_engine()`, all false without the mod's own clutch.
- `Gear::forward()`, the number of a forward gear, and `Selection::from_lever()`.
- Tests: `crates/input/tests/common/` has the test car and its gear table (`avenger.rs`), `Random`, the stand-in shifter, the driver who holds the controls, and `Drive`, a drive through the whole drivetrain.
- `Gear::into_game_int()` and `Gear::from_game_int()`: the game's numbers, -1 neutral, 0 reverse, 1 and up the forward gears. The plugin uses them too.

**Inputs that know what changed** (the owner's request, approved 2026-12-28, done): no rule remembers an input's last value itself. The plugin fills `RawControls`, and `Controls::update(&raw, now)` runs once per tick, before any rule and with the gearbox off too. What changed stays readable until the next tick, for every rule that asks.

| Input | Answers | Replaces |
| --- | --- | --- |
| `controls.shifter`, an `AxisGroup`: axes of which at most one is pressed | `pressed() -> Option<usize>`, `changed()` | `Lever` in both `HShifter` and `PrndSelector`, its settle time in both configs, and `NoClutch::last_lever_gear` |
| `controls.clutch` | `position()`, `pressed()`, `just_pressed()`, `just_released()`, `pressed_within(time, now)` | `ClutchPedal` in `clutch.rs`, `Refusals::clutch_was_down`, `NoClutch::clutch_pressed_at`, `PushStart`, now the function `push_starts` |
| `controls.throttle`, `brake`, `handbrake`, `start`, `paddle_up`, `paddle_down`: each an `Axis` | `position()`, `pressed()`, `just_pressed()`, `just_released()` | `RELEASED_THROTTLE`, `RELEASED_BRAKE`, `PaddlePresses`, and `start_pressed`, which the caller had to find |

- `controls.braking()` is the brake or the handbrake, which `clutch.rs`, `stall.rs` and `hold.rs` each worked out.
- `controls.shift_step(menu_open) -> Option<Step>` is the paddles' press, none while a menu is open. A menu isn't one of the driver's controls, so it is passed in (the owner's request): to `DrivetrainControl::update`, and in `ShifterInput`.
- `controls.shifter` is the H-shifter's gates (the owner's idea): reverse, then 1st and up, each a button. What gear a gate means is worked out later, by `gear_in` in `lever.rs`, for `HShifter` and `PrndSelector`. A gate counts after 40 ms and letting go of one at once, as before.
- Every other input is an `Axis` with a `min` and `max` (the owner's request): a button goes from 0 to 1, a pedal from 0 to n, a wheel from −n to n. So the handbrake and the clutch can be a button or a lever, and the rules don't need to know which. `AxisConfig` also has the point where it counts as pressed, and how far below that it is released.
- Readings stay whole numbers, as DirectInput gives them (the owner's request): the press point becomes a reading and is compared as one, and only `position()` is a float. A pedal is 0 to 65535: DirectInput's -32768 to 32767, moved so that rest is 0. The plugin does that move, and turning an axis that falls when pressed, before `RawControls`.
- What changed is kept by one small type, `Tracked`: the value and whether it changed this tick. It starts from the value's default, so a button held on the first tick counts as pressed then, as before.
- The clutch pedal isn't reset for another car either: a foot on it stays on it. Its engage point (setting `gearbox.clutch_bite`) is `controls.clutch.config.press_point`.
- The lever needs no restart for another car: only a move counts, wherever it rests. Without a reading from the shifter the plugin passes `None`, and it stays as it was.
- `ShiftCues::last_tick_gear` and `ShiftThrottleCut::last_gear` follow the gearbox, not an input. The same type could give `current_gear` a `changed()` later.

**To decide later,** since they change behavior: the throttle and the brake count as released up to 0.1 (`Axis::pressed`), but the throttle up to 0.05 in `stall.rs`, and the brake up to 0.05 for the PRND creep.

**Next:** both shifters and the PRND selector are done, and every rule is connected in `DrivetrainControl::update`. The helpers above are done too. Rev matching is connected there as well, and so is the mod's own slipping clutch (`SlippingClutch`, `Decision::clutch_engagement`). The plugin runs it all (the owner approved the steps, 2026-12-28). `Driving` has the controls, the car and which transmission is active: the game's, the manual gearbox or PRND. It starts again for another car, and when the manual gearbox, PRND or what to shift with is switched. `gearbox.game_shift` is gone (breaking). Recordings have `gearbox_shift_rpm`, `gearbox_engine_rpm` and `gearbox_throttle` instead of the inner steps of rev matching (`blip`, `clutch_pull`, `cut_throttle`, `throttle_scale`, `lift`, `preseat`, `matched_rpm`, `free_rpm`, `throttle_brakes`). What is left is under "Before it is done".

**Known differences from the old gearbox,** besides the decisions above: with strict clutch and `gearbox.throttle_start` on, the throttle doesn't start an engine the driver switched off, a start input held in a menu doesn't switch the engine off, both paddles pressed on the same tick shift up (the old one did up, then down), a paddle gear also steps down for the speed while a menu is open, and a gear that is in stays in with the clutch pressed: rolling too fast for it with the clutch in and letting the clutch up over-revs, where the old one refused the gear. The buzz for a refused gear stops as soon as no gear is refused (the old one for a shift without the clutch played its full time), and can run on from one refused gear into the next. In a gear that never stalls with the throttle pressed (the Avenger's 2nd), the throttle and a push start start the engine; the old one refused both. A paddle press that doesn't change the gear leaves a lever gear the lever's (the old one made it the paddles', so it could then step down by itself). A gear held with the clutch pressed counts towards the 400 ms before a gear past the shifter's top. A refused gear can't push start, and a dead engine doesn't hold the car if its gear was refused (the owner's decision): the car rolls. The PRND selector doesn't creep with the handbrake on, and starts in R when rolling backward over 1 m/s, where the old one started in D (the owner's decisions). A gear put in with the engine not running sounds without the exhaust effect, and neutral at a standstill forgets the last gear, so the next one sounds like the first: up, or down for reverse, without the exhaust (the owner's decisions). A lever move in a menu sets the PRND position at once, and a shifter reading that comes back doesn't count as a lever move. After a restart with the paddles, the first lever move without the clutch is refused like any other. A gear that goes in under 3 m/s is never rev matched, even straight after another one. Every gear stalls at its idle speed (**Breaking:** `gearbox.stall_share` is gone), where the old one used the gear's minimum speed with strict clutch and at most half of it without. With the slipping clutch, only a fully open clutch saves a choked engine or lets the starter turn, not a pedal just past its press point. With both shifters in use, a missing H-shifter no longer stops the paddles.

**Stalling at idle** (the owner's request, 2026-12-29): the engine should stall only once its revs would drop to idle, in every gear, strict clutch or not. The game's lines don't allow it (2nd and 4th of the car driven never reach idle, 6th does at 30 mph), so first a test of real gear ratios (`debug.real_gear_ratios`). It drove well, so every gear now stalls at its idle speed, strict clutch or not: `StallConfig::strict_share_of_min_speed` and `gearbox.stall_share` are gone, and braking to a stop in gear and the lever's 1st or 7th use the same speed. Driven on 2026-12-29: real gear ratios are now how the manual gearbox works, without the setting, and 2nd pulls away under its stall speed with the throttle on and the engine a fifth of its range over idle, less the faster the car rolls (`StallConfig::pull_away_margin_over_idle`); 3rd and up still stall (the owner's decisions).

**Tests:** while the gearbox was ported, tests compared it with the old one on random drives. Since 2026-12-29 each test states a rule instead, with the numbers on both sides of its limit (3rd stalls at 7.3 m/s and not at 7.4), so they don't need the old gearbox. The old gearbox's own tests were gone through for rules the new ones missed. To check that they notice a mistake, each comparison, condition and constant in the gearbox was changed one at a time (constants by 10%): a test failed for 564 of the 570 changes that compiled. The other six are a margin of 0, which 10% doesn't change, the smoothing time for how fast the revs rise, and two defaults that the plugin always sets from the settings.

The names in the recordings for why the engine stalled, why a gear was refused and the engine's state are on `StallCause`, `Refused` and `EngineState` in the new gearbox. The recordings are the same.

**Before it is done:** support shifters with 7 forward gears (`controls.shifter` has the gates for them; `Shifter::n_forward_gears` in `crates/core/src/input.rs` is always 6: it needs a setting, and its value passed to `HShifter::new`), delete the old gearbox, the `allow` at the top of `gearbox/mod.rs` and the unused `log` dependency, and add the changelog lines.

# Result

Pending.

- **Shared logic** (2026-12-20): `signal`, `car` and `steering` moved into `dryverpunk-logic` from an approved sketch. `time.rs` is the owner's hand-written `signal`, with clippy's fixes. `steering` is `CabinWheel` (measured consts) and `DirectSteering` (config); `car` gives `Chassis` one `WheelState` per `Wheel`, and units in every field's name. Compared with the old functions in a scratch crate, bit for bit: the cabin inverse over every float within ±400° plus NaN and infinity (2.29 billion inputs), 40M random `steer_input` and `rim_for` calls, and 4M random `Rate` and `Since` steps, with no differences. The `.drvp` columns are unchanged.
- **Recordings, step 1** (2026-12-20): the `.drvp` format and the zip writer moved into `dryverpunk-record` from an approved sketch ([Split into mods](../design/mod-split.md#what-moves-where)), with typed errors at the file edge (`drvp::Error`, `read::Error`, `zip::Error`), the chunk kinds as an enum and varints in their own module. The file format is unchanged; the decoder's self-test passes on the new fixture. Next: a generic `Recording`, then the metadata sections with the `Spec`, then the streams to their owners.
- **Recordings, step 2** (2026-12-21): `Recording` (`crates/record/src/recording.rs`) opens and closes each drive's file without knowing the car, moved from core's `Recorder` from an approved sketch. Each tick returns a `Step` (closed, opened, row due, metadata due) that the plugin's `tick::recording::Recorder` acts on: it registers `frame`, `phys` and `ffb_model` and points the device thread and the CET natives at the file. `Pacer` moved to `logic::time`. Same files, streams and timing; the recorder's tests moved to `crates/record/tests/recording.rs`. Next: the metadata sections with the `Spec`.
- **Recordings, step 3** (2026-12-21): the meta chunk has a section per owner (`recording`, `environment`, `hardware`, `settings`, `car`), from an approved sketch; `car` carries the whole `Spec`. `CarMetadata` and its car fields, which repeated `Spec` from other reads, are gone. `Recording` writes the `recording` section, the plugin adds the rest through `drvp::Meta`. `drvp_decode.py` reads the new layout only (owner: no compatibility with older files). Next: the telemetry and report code to their owners.
- **Recordings, step 4** (2026-12-21): the telemetry and report code moved to their owners, from an approved sketch. `input` (now also an `rlib`, which the plugin links until input is the DLL) has the UDP telemetry, the `frame` stream, the `hardware` section and `telemetry_probe`; `ffb` has the `ffb_model` stream; `plumbing` has `paths`, the `environment` section, its scan and `reveal`; `record` has the report's file search and zip, which now take folders. `input` and `ffb` depend on core for the gearbox, clutch and FFB types until those are ported. The gear coding both streams use is in `logic::car::gear`. The DirectInput controller list stays in the plugin (`input/attached.rs`) until `directinput` moves. Core's `telemetry_export/` is gone.
