# Dryverpunk wiki log

## 2026-12-02

- **Decision** Commit messages and PR titles follow Conventional Commits from now on; PRs are squash-merged, so a branch ends when its PR merges ([Development](contributing/development.md#conventions)). Prompted by PR #20, whose fixes missed PR #11's squash merge.
- **Update** HUD review fixes left out of PR #11's squash merge (PR #20) ported onto current code ([Task 11](tasks/11-hud-widgets.md)): the HUD tick carries a generation so a callback still queued from before a detach ends its chain (`hud.reds`); `task reds` compiles against the clean `final.redscripts.bk` (`scripts/reds_check.ps1`); misplaced doc comments in `lib.rs` and `ffb.rs` moved back onto their functions. Its HID++ rev light fixes are moot (removed 2026-12-01).
- **Update** VR dash HUD fallback mount offset ([Settings](using/settings.md), [VR compatibility](using/vr-compatibility.md)): verified the car-attached 3D `WorldWidgetComponent` HUD works in VR; set the fallback dash mount to `(-0.25, 0.0, 0.0)` m from `steering_wheel` (until per-car stored coordinates are added) with `vr.hud_right` / `vr.hud_up` / `vr.hud_forward` defaulting to `0.0` as fine adjustments on top.
- **Update** Car-attached 3D `WorldWidgetComponent` VR dash HUD ([VR compatibility](using/vr-compatibility.md), [Settings](using/settings.md), `plugin/src/vr.rs`, `plugin/src/lib.rs`, `redscript/dryverpunk/hud.reds`): replaced Option 1 (`VRWorldMarkerAnchor`, which lagged one frame behind moving cars and grew with speed / vibrated with frame-time jitter) with Option 4 — spawning CyberpunkVR Port's transparent 3200 × 1600 UI quad (`vrport\ui\vr_menu.ent`, dedicated `DynamicTexture` via `MenuSurface`) and attaching it directly to the vehicle's `vehicle_slots` (`seat_front_left` / `chassis`) in the engine's transform hierarchy via `VRAttachToSlot` + `SetLocalTransform`, angled toward the driver's eyes from `steering_wheel` with live `vr.hud_right` / `vr.hud_up` / `vr.hud_forward` & `hud.scale` updates and zero custom `.archive`.
- **Update** Cross-links: about 75 first mentions of wiki topics in existing text now link to their pages (input mappings, safety gate, memory scan, the G923, roadmap phases, task and subtask numbers and similar); no text added.
- **Update** Docs readability: log entries before this one cut to their lead sentences, with links to the pages that hold the detail; "In short" summaries added to the top of [Settings](using/settings.md), [VR compatibility](using/vr-compatibility.md), [G923](using/hardware/g923.md), [Memory layout](internals/memory-layout.md), [Memory scan](internals/memory-scan.md) and [Development](contributing/development.md).
- **Update** Live `c0(speed)` speed-taper cancellation (`plugin/src/wheel_phys.rs`, `plugin/src/lib.rs`): `telemetry-20261202-170824.csv` confirmed `useAlternativeTurnUpdate = false` with `steer.curve = 1.0` eliminated the hands-off center wobble (`rw/expected = 1.00` at 5–15 m/s) while the linear branch's baked `.curveset` speed curve `c0` cut steering lock to 88% at 15–20 m/s and 79% at 20–25 m/s. Added `wheel_phys::update_speed_taper` / `restore_speed_taper` (verifying 9 game-2.5 instruction witnesses once, reading `c0` via the engine's curve evaluator, and scaling the mounted player car's `WheeledPhysics.maxWheelTurnDeg` by `1 / c0` with automatic restore on dismount, car change, disable, or unload). Unit tested; ready to test in game.
- **Result** Telemetry analysis of `telemetry-20261202-165740.csv` & `device-trace-1796248088.csv`: the 2.0–2.7 Hz hands-off wobble came from Mod Settings keeping the saved `steer.curve = 1.9` on top of `useAlternativeTurnUpdate = false` (giving a 1:1 steering ratio near center); resetting to defaults (`steer.curve = 1.0`, `telemetry-20261202-170824.csv`) completely eliminated the wobble.
- **Update** Docs reorganized by reader ([Wiki conventions](contributing/wiki-conventions.md#layout)): `using/` (settings, input mappings, VR, hardware), `design/` (overview, architecture, risks, FFB), `internals/` (memory layout and scan), `contributing/` (development, conventions, audits), `references/game-api/` (NativeDB pages); the root index now starts with reader paths.
- **Update** Docs correctness pass ([Docs audit 2026-12-02](contributing/audits/2026-12-02-docs-audit.md)): stale hotkeys, steering curve, test push and rumble claims fixed; safety rules and FFB model summaries rewritten as built; roadmap status added; tasks 10 (pass) and 11 (partial) results recorded.
- **Update** 3D car-pinned VR dash HUD ([VR compatibility](using/vr-compatibility.md), [Settings](using/settings.md)): added `Dryverpunk_VrProjectPoint` / `Dryverpunk_VrAnchorWidget` forwarding dynamically to CyberpunkVR Port's `VRWorldMarkerScreenPoint` / `VRWorldMarkerAnchor` natives (`plugin/src/vr.rs`, `lib.rs`), plus `vr.hud_dash` (default on) and `vr.hud_right` / `vr.hud_up` / `vr.hud_forward` offset settings (`settings.rs` → `settings.reds`).
- **Update** Smooth linear steering & 1:1 VR cabin wheel matching ([VR compatibility](using/vr-compatibility.md), [Settings](using/settings.md), [Task 7](tasks/07-ingame-wheel-lock-to-lock.md)): set `useAlternativeTurnUpdate = false` in `cet/dryverpunk/startup_tweaks.lua` (adding boolean flat support) to disable the game's squared thumbstick turn branch (`TurnX^~1.86`).
- **Update** Nexus page description (`nexus/description.bbcode`) cut to short sections and one-line bullets (owner: the old one was a wall of text); detail stays in this wiki. Not yet pasted into the Nexus page. Added a force feedback list there, and a Contributors section there and in the README. See [task 8](tasks/08-ffb.md).
- **Result** In-headset VR compatibility walkthrough passed on Cyberpunk 2077 2.5 + CyberpunkVR Port `v0.2.7` + G923 ([VR compatibility](using/vr-compatibility.md)): runtime detection and CET `vr:` status (1), unfocused desktop mirror focus handling and `Pause` kill switch (2), VR menu / world-map safety gate (3), steering-curve suppression and center hold (4).
- **Decision** Hotkey cleanup after in-headset VR testing ([VR compatibility](using/vr-compatibility.md), [Safety rules](design/ffb/safety.md), [Settings](using/settings.md)): removed the `F10`/`F11` debug test-push hotkeys and moved Dryverpunk's FFB kill switch from `F8` to `Pause` (`VK_PAUSE`).
- **Update** VR compatibility code-review fixes ([VR compatibility](using/vr-compatibility.md), [Safety rules](design/ffb/safety.md), [Risks](design/risks.md)): forwarded `vr_focused` through `device::Frame` into `device::run` so the 500/s device-thread FFB gate stays open when the desktop mirror loses focus in VR.

## 2026-12-01

- **Creation** [VR compatibility](using/vr-compatibility.md) and `plugin/src/vr.rs` (Tier 1, 100% inside Dryverpunk against stock `dariulone/cyberpunk-vr-port` `v0.2.7`): lazily detects `cyberpunkvrport.dll` (`CyberpunkVR_StereoModuleLoaded`) and maps `CyberpunkVR_Hands_Shared` read-only (`Win32_System_Memory`) for OpenXR frame heartbeat (slot `127`, keeps wheel/pedals/gearbox/buttons/FFB active when the desktop mirror loses focus while desktop hotkeys `F6`/`F8`/`F10`/`F11` still require desktop focus), VR menu / world-map FFB safety gate and Direct-input pause (slot `81`), weapon-drawn check (slot `144`), and rim-armed diagnostics (slot `163`).
- **Result** [Task 7](tasks/07-ingame-wheel-lock-to-lock.md) passed using [CyberpunkVR Port](references/credits.md)'s live game 2.5 measurements: road cars' cabin steering wheel turns 130° lock-to-lock (±65°, $`44.95n + 20.05n^3`$, ~0.1 s lag) in vanilla and 325° lock-to-lock (±162.5°, $`112.375n + 50.125n^3`$, lag removed) with VR Port's archive (`mulFactor = 2.5`).
- **Update** Release `0.2.0-alpha.1` ([development](contributing/development.md#ci-and-releases)): pinned `Nexus-Mods/upload-action@v1.0.0-beta.11` in `.github/workflows/release.yaml` (no `v1` tag exists) and updated `astral-sh/setup-uv` to `v10.4.1` in `.github/workflows/docs.yaml`; bumped version to `0.2.0-alpha.1`.
- **Update** Release review fixes: with `general.enabled` off, `Settings::effective` now passes game rumble through (`game_rumble = true`) and `lib.rs` gates wheel toggle buttons and XInput button/handbrake publishing on `settings.enabled`; `follow_position` maps the measured front-wheel angle linearly to `steer_range` without reapplying `steer_curve`.
- **Update** Nexus release metadata & workflow ([development](contributing/development.md#ci-and-releases)): embedded YouTube video `541X_-hrqiE` in `nexus/description.bbcode`, enabled `show_requirements_pop_up: true` in `.github/workflows/release.yaml` and `nexus/metadata.yaml`.
- **Decision** Master switches (owner): `general.enabled` ("Enable Dryverpunk") and `ffb.enabled` ("Enable force feedback"), both on by default and first on the page.
- **Decision** Nexus (owner): the mod page is 40225 and the API key secret is set. `mod_id` is filled in `nexus/metadata.yaml` and the workflow; the main file's ID is 8502294 (owner, from Manage Files -> Advanced), and the upload step no longer has `if: false`, so it runs on every tag.
- **Decision** Release prep, version `0.2.0-alpha.0` (owner; from the code review): the autodrive follow servo runs only in direct input mode (`lib.rs`; in XInput mode the stick mapping differs from `follow_position`'s).
- **Decision** HUD (owner): the force feedback cue's frame is `rpg_cell_fg` (333 × 53, atlas `atlas_shapes_sync.inkatlas`) instead of `cont_neo_01`; the cue row is 36 tall (`DryverpunkCueHeight`, was 57) and the box shrank by the difference. Compiles; not seen in game.
- **Decision** HUD (owner): the AUTO / MANUAL label is size 20 (was 14), centered on its frame and allowed to spill past it into the box's padding, so the box doesn't change; the label sits at 68 from the frame's top. Compiles; not seen in game.
- **Decision** Flats are noisier (owner): with any tire flat, the road texture level and the wheelspin vibration are multiplied by 1.4 (`ffb.rs` `FLAT_NOISE`), which gives the road and wheelspin cues 40% more strength (their vibrations were at most 0.12 and 0.2, so nothing clips).
- **Result** In-game flat tire test (owner; `telemetry-20261201-163806.csv`, plugin log 16:35–16:41; no warnings, no crash, clean unload): the owner shot out one tire at a time, getting back in the car each time (the gate shows four not-driving stretches, at 159, 171, 182 and 195 s), then drove on all flats.
- **Decision** Flat tire pull (owner): a steady pull toward the flat side, 0.05 for one tire on a side and 0.09 for both (front or rear counts the same), the sides cancelling (fl+fr, rl+fr, fl+rr, rl+rr and all four give none; two on a side against one leaves the difference), from 2 m/s to full at 8 m/s (`ffb.rs` `flat_pull`, added to the requested force, so it gets the slew limit and the shaping; unit tested). See [task 08.11](tasks/08-ffb/08.11-damage.md).
- **Decision** HUD (owner): the container keeps its width (240) while the gauge is 224 wide, so the side padding is 8 instead of 20 (`DryverpunkBoxSidePad`); top and bottom padding unchanged. Compiles; not seen in game.
- **Decision** HUD (owner): an RPM label in the tach container's top left ([task 11](tasks/11-hud-widgets.md)). Compiles; not seen in game.
- **Decision** HUD (owner): MANUAL was too squeezed, so the side frames are 68 wide (was 56) and the whole gauge width 224 (was 200; the tach, pedals and cue scale with it, the wheel stays 82, the lights are recentered); the flat tire light is now the word FLAT in amber across the third row, replacing the warning triangle ([task 11](tasks/11-hud-widgets.md)). Compiles; not seen in game.
- **Decision** HUD (owner): the flat tire light uses `service_s_039` (the warning triangle, 41 × 36), no longer a placeholder; and an AUTO / MANUAL label under the gear in its frame (manual gearbox on or off), the gear moved up in the frame to make room ([task 11](tasks/11-hud-widgets.md)). Compiles; not seen in game.
- **Decision** Flat tire (owner): the CSV gets `flat tire index` and `has flat tire` (`telemetry.lua`) to check what the game reports, and the HUD's indicator grid gets a third row with a flat tire light (`VehicleComponent.HasFlatTire`) at its left. See [task 11](tasks/11-hud-widgets.md), [task 5](tasks/05-vehicle-telemetry.md).
- **Deprecation** CET Dryverpunk window: removed the Plots section (`PLOTS`, the sample history, `format`) and emptied the memory scan's planned sets (`POKE_PRESETS`: physics check, find maxWheelTurnDeg, hold 1st gear, neutral; all in git history).
- **Result** In game (owner): the rectangle tach runs, but is "missing one segment at the end". The 31 measured bars were centered, leaving one bar-width of empty space at the container's right end; there are now 32 bars, placed across the flipped container's outline (22 to 542 of 557). Compiles; not seen in game ([task 11](tasks/11-hud-widgets.md)).
- **Result** The `inkMask` tach crashed the game on the first drive after loading (16:01:43, "Can only FlushCounter() from the main thread BUT NOT from any job", `red4ext-2026-12-01-15-59-03.log`), as the HUD was first built. See [task 11](tasks/11-hud-widgets.md).
- **Decision** HUD sections can be switched off (owner): new settings `hud.tach`, `hud.pedals`, `hud.cue` (tach and cue on by default, pedals off) under `hud.wheel`, now "Show the HUD"; the top row is always shown. `Hud::Widgets` is a bitmask again (bit 0 HUD, 1 tach, 2 pedals, 3 cue).
- **Update** Telemetry CSV: new columns `autodrive` and `follow rim deg` (`Dryverpunk_Hud` 24 and 25), to tell autodrive from manual driving and to check how closely the rim follows the tires. Built and unit tested; not yet seen in game. The 15:31 drive's wheel looked fine; its idle stretch at t=230–252 (rim 19° off the tires, no force) is probably autodrive off, to be confirmed with the new column.
- **Decision** Autodrive (owner's two requests after a test drive). (1) The HUD's auto drive light read the vehicle blackboard's `IsAutopilotOn`, which doesn't follow autodrive; it now reads `UI_AutodriveData.AutoDriveEnabled`, what the game's own HUD listens to (seen in the LHUD mod's scripts).
- **Decision** HUD: the whole stack now sits inside one nine-sliced `cont_neo_01` container (owner), the indicator, gear and cue frames inside it. Compiles; grid margins (32, 16, 16, 16) and padding 20 are guesses, not seen in game.
- **Decision** HUD cue names (owner, revised): "Front slip" and "Rear slip" instead of Understeer and Oversteer, to be clear about what's measured.
- **Decision** HUD cue names (owner): label each cue by its real-world cause, not the effect: front buzz is Understeer, rear rumble Oversteer, thump Impact, stall Stalled, limiter Rev limiter, road Road surface, shift Gear shift.
- **Decision** HUD: added the `cont_neo_01` frame under the pedals with the name of the vibration cue playing (`Hud::Cue`, index 23, from `ffb::Output::cue`). I read "active ffb" as that cue; the steady forces aren't named. Compiles; not seen in game.
- **Decision** HUD: removed the RPM number under the tach (owner); the bars alone show it. `Hud::Rpm` stays exported.
- **Decision** HUD overhaul: removed the FFB meter and drivetrain panel (`hud.ffb`, `hud.drivetrain`) and the rectangle wheel. See [task 11](tasks/11-hud-widgets.md).
- **Decision** RPM readout below the tach: the number in the car HUD's digital readout font, from a new `Hud::Rpm` value ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Tachometer second in the HUD stack: `rpm_empty` as the strip, `rpm_full` bars laid over it by the RPM fraction (vehicle HUD atlas `car_hud.inkatlas`); 15 bars (a first guess of 17 was wrong, measured from the strip screenshot), red from 0.93 ([task 11](tasks/11-hud-widgets.md)).
- **Result** In game (owner): the gear sat in the top left corner of its frame (text alignment did nothing), and the wheel was a bit too big. The gear is now anchored at the center and offset to the frame's center; the wheel is 82 wide ([task 11](tasks/11-hud-widgets.md)).
- **Result** In game (owner): the right frame with the gear in it didn't show: a negative scale on the frame drew nothing (the gear itself did). Now mirrored with `SetBrushMirrorType`. The top row was also shrunk to the tach's width: frames 56, wheel 88 wide, lights 22 ([task 11](tasks/11-hud-widgets.md)).
- **Decision** The gear moved into a mirrored copy of the indicators' frame on the wheel's right, centered in it; the top row is symmetric ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Parking brake and auto drive indicators fill the other two slots ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Check engine light by damage level (owner): 0 off, 1 yellow, 2 flashing, 3 solid red; replaces "on above 1" ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Headlights indicator, second slot, from the vehicle's light mode ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Check engine light, first of 2 × 2 indicator lights in a frame left of the wheel; shown when `VehicleComponent` damage level is above 1 ([task 11](tasks/11-hud-widgets.md)).
- **Decision** HUD tuning after the first look (owner): gauges squeezed horizontally to 200 units, the stack moved down off the mission line, 20 units of padding under the wheel ([task 11](tasks/11-hud-widgets.md)).
- **Decision** HUD layout (owner): the pedal meters together are as wide as the tach (254), and the gear moved up beside the wheel in the top row ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Pedal bars below the RPM readout: clutch, brake, throttle, as the tach's meter stood up and shrunk to 0.6 (owner's request), 15 segments each ([task 11](tasks/11-hud-widgets.md)).
- **Decision** The gear indicator shows the shifter's selected gear (`Gearbox::selected_gear`), not the engaged one: parked, 2nd selected with the clutch out stalled and showed N because a stall engages neutral (owner, in game).
- **Decision** Gear indicator next to the tach: R, N or the gear number, digital readout font, red while stalled ([task 11](tasks/11-hud-widgets.md)).
- **Decision** Tach contrast and last bar (owner, in game): the strip is dimmed to 25% and solid rectangles are the lit bars (the atlas' `rpm_full` is hollow, so it read as outlines on the solid `rpm_empty`); the bars now scale to the red line (0.93) so the last one lights there ([task 11](tasks/11-hud-widgets.md)).
- **Deprecation** Removed the HID++ rev lights: `src/leds.rs`, the writer thread in `plugin/src/rev_lights.rs`, the `wheel.rev_lights_hidpp` setting, and the `windows` crate features only it used (SetupAPI, file I/O, IO, security). See [G923 rev lights](using/hardware/g923.md#rev-lights).
- **Result** In-game drive with the driver rev lights on (11:22–11:28, plugin log and `telemetry-20261201-112703.csv`): "things worked pretty well" (owner).
- **Result** Rev lights through the driver with force feedback (`task probe:release -- --rev-lights-driver`, bench, game closed, hands off): every case settled like the runs without lights (the full set and no vibration within 2.3° of center, centering only overshot 42–44° then settled, the device effects held at ±31°, the coast at ±62°), the sign check moved the rim +41.6°, and the wheel was never re-acquired. See [08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering), [G923](using/hardware/g923.md#rev-lights).
- **Update** Features from the [Direct Wheel comparison](references/direct-wheel-comparison.md) (Let There Be Flight skipped). See [Separate pedals](using/hardware/wheels.md#separate-pedals), [Memory layout](internals/memory-layout.md).
- **Result** Rev lights through the driver, LEDs only (`task leds -- --driver`, G HUB running): every escape accepted, and the owner saw the sweep work, but over the red line the driver only shows all lit, with no flash. See [G923 rev lights](using/hardware/g923.md#rev-lights).
- **Update** Added a root `rustfmt.toml` (`style_edition = "2024"`) and reformatted. A `rustfmt.toml` in the home folder (style 2015) was used locally, so `task check` passed while CI's fmt step failed on import order ([Development](contributing/development.md#ci-and-releases)).
- **Creation** [Direct Wheel comparison](references/direct-wheel-comparison.md): compares Dryverpunk with Direct Wheel (natpoh's Moza fork, v3.3.1, of clevergrant's Logitech G923 mod; both MIT, game 2.31). Both use the same hook and offsets for input and both have physics-driven FFB. See [Mods](references/mods.md), [Credits](references/credits.md).
- **Update** Release notes & changelog ([development](contributing/development.md#ci-and-releases)): added `CHANGELOG.md` and `scripts/release_notes.ps1`, and updated `.github/workflows/release.yaml` (`fetch-depth: 0`) so tagged releases get a descriptive title (`Dryverpunk v<version> — <subtitle>`), curated highlights, the commit log since the previous `v*` tag, install/requirements summary, compare link, and a concise Nexus Mods changelog.
- **Result** Rev lights after unplugging and replugging the wheel ([G923](using/hardware/g923.md#rev-lights)): still break the force feedback on the bench (+0.2 moved the rim 0.0°); without them, straight after, every case settled.
- **Result** First drive after the rev-light fix ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering)): "things feel better" (user); a released swerve settled in about 1.5 s (±42°, ±28°, ±20°, ±7°, `device-trace-1796137766.csv`).

## 2026-11-30

- **Result** Wheel drift and swipes: **the rev lights** ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering), [G923](using/hardware/g923.md#rev-lights)).
- **Result** Bench release probe ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering)): with no game and no hands, the G923 sometimes kept pushing the old way after the constant force changed sign and ran the rim into its stop.
- **Result** Fifth drive ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering)): the game made no `XInputSetState` calls, so the rumble isn't the cause. **Create** `task probe:release` (`examples/ffb_release.rs`): the plugin's high-speed effects on the bench, released from ±60° with parts switched off case by case, to settle the sign question and find the part that misbehaves.
- **Result** Hands-off drive (`telemetry-20261130-230937.csv`, [08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering)): with nobody touching the wheel the rim crept off center and stayed there against 0.2–0.3 of our force; in game the rim responds to our force about 20 times less than on the bench.
- **Result** Device traces of released swerves ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering)): the aligning torque, about 100 ms behind the rim through the car's yaw, did positive work on every fast swing; the high-speed damper sat at its cap. **Update:** the frame's request fades with rim speed (half at 200°/s), the damper's cap is 0.8. Not yet checked in game.
- **Result** Wheel swipe on release ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering), `telemetry-20261130-225444.csv`): the rim reached 810°/s against the force the CSV shows. See [Update rate](design/ffb/model.md#update-rate).
- **Update** Device thread rate ([Update rate](design/ffb/model.md#update-rate)): new setting `ffb.device_rate` (250, 500 (default) or 1000 per second), applied while running. The plugin log's tick line and the overlay show the thread's busy share; the log also shows the longest send to the wheel each second.
- **Result** First high-speed centering drive ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering), `telemetry-20261130-224355.csv`, Caliburn): released on a straight, the wheel swung past center further each time (about 1 Hz, to ±90° at 29 m/s) and the car swerved off the road; at 89° the centering had faded out because the spin read as full grip use.
- **Update** Version bumped to `0.1.0-alpha.3`.
- **Update** High-speed centering ([08.2](tasks/08-ffb/08.2-centering.md#high-speed-centering)): a pull back to center from the rim position, computed on the device thread, fading in over 10–20 m/s and lighter near the grip limit. See [task 4](tasks/04-xinput-steering-linearity.md), [Settings](using/settings.md).
- **Result** Center feel drive ([task 4](tasks/04-xinput-steering-linearity.md), `telemetry-20261130-221131.csv`, 241 s, Villefort Cortes, rain): the game turns the front wheels by about TurnX^1.86 at every speed, so with `steer.curve` 1.4 under 3° of rim does nothing.
- **Update** FFB update rate ([FFB model](design/ffb/model.md#update-rate)): a device thread (`plugin/src/device.rs`) owns the wheel and reads it, gates, shapes and sends the force at 500/s; the effects are still computed each game frame (`Ffb::effects` → `Shaper`). See [Safety](design/ffb/safety.md).
- **Update** Plugin log: the pause signals (`pause signals:`) are logged when they change instead of every second; the old `paused by:` line was about 1,050 of 4,680 lines in one session, because the time system reads paused while driving. Checked in code: `-1` for an axis or button and a `wheel.rotation_deg` under 90 mean "use the profile" (`Mapping::resolve`).
- **Create** `nexus/` ([development](contributing/development.md#layout)): added Nexus Mods page metadata (`nexus/metadata.yaml`), BBCode mod description (`nexus/description.bbcode`), permissions/credits text (`nexus/credits.bbcode`), `nexus/media/`, and a publish checklist (`nexus/README.md`) with stubbed `mod_id`/`file_id` values.
- **Update** Release workflow ([development](contributing/development.md#ci-and-releases)): added a stubbed `Nexus-Mods/upload-action@v1` step (`if: false`) to `.github/workflows/release.yaml` to upload `dryverpunk-<tag>.zip` with the generated GitHub release notes once `NEXUSMODS_API_KEY`, `file_id` and `mod_id` are configured.
- **Update** `task undeploy` ([development](contributing/development.md#commands)): removes the deployed plugin, redscript and CET Lua from the game, keeping the CET mod's recordings and presets unless `ALL=true`.
- **Update** H-shifter past six gears ([task 9](tasks/09-manual-gearbox.md#more-than-six-gears)): moving the lever into position p selects gear p + 6 when the car has it, it fits the speed and gear p doesn't (6 → "1" at speed is 7th), and only from the gear next to it (6 → 7 → 8, never 5 → 7); decided once per move (`gearbox::HighGears`).
- **Update** Telemetry CSV ([task 5](tasks/05-vehicle-telemetry.md)): new columns for the wheel's pedals (with the clutch), the per-car constants (`rpm max`, `rpm idle`, `gear count`; the RPM range read moved from `export_telemetry.lua` to `telemetry.lua`), the plugin's gearbox state (`plugin gear`, `manual gearbox`, `stalled`).
- **Update** Per-car force feedback and rev lights: steering weight (aligning torque, spring, damper, friction) scales with the car's mass from memory, new setting `ffb.mass_weight` (0.5; [task 8](tasks/08-ffb.md#per-car-steering-weight)); the rev lights fill toward the gear's shift point, its TweakDB `maxEngineRPM` sent by CET (`Dryverpunk_SetGearMaxRpms`; [G923](using/hardware/g923.md#per-car-and-per-gear-shift-point)).
- **Update** Export telemetry ([task 5](tasks/05-vehicle-telemetry.md)): new channels `health` (the vehicle's Health stat pool, %) and `damage_level` (`VehicleComponent.damageLevel`), for [task 08.11](tasks/08-ffb/08.11-damage.md), also recorded in the CSV (`health`, `damage level`). Not yet seen in game.
- **Update** [NativeDB](references/game-api/nativedb.md#vehicle-damage): vehicle damage sources for [task 08.11](tasks/08-ffb/08.11-damage.md) in place of the blackboard's `DamageState` (0 on cars): the Health stat pool (first choice), `VehicleComponent.damageLevel`, the persistent destruction grid (30 floats by area, a side for a pull), the flat tire index and `IsDestroyed()`.
- **Creation** [Vehicle API](references/game-api/vehicle-api.md) and [Vehicle TweakDB records](references/game-api/vehicle-tweakdb.md): every member of the game's vehicle classes, components, persistent state, systems, blackboards, events and enums, and the vehicle TweakDB records, generated from NativeDB's dump by `scripts/nativedb_ref.py` (`task nativedb`; format decoded as in NativeDB's MIT source, credited). See [NativeDB findings](references/game-api/nativedb.md#feature-ideas).
- **Create** [Task 08.11: Damage feel](tasks/08-ffb/08.11-damage.md): a todo for more force feedback as the car takes damage. Inputs not yet found (`DamageState` reads 0 on cars).
- **Update** [NativeDB](references/game-api/nativedb.md#vehicle-lights): vehicle light control in the engine: head light mode (`vehicleELightMode` Off/On/HighBeams on `vehicleControllerPS`), the cycle event the D-pad left binding triggers, and `vehicleController.ToggleLights` per light type, including blinkers, which have no player binding. Untested.
- **Update** HUD widgets ([task 11](tasks/11-hud-widgets.md), [Settings](using/settings.md)): `hud.ffb`, `hud.drivetrain` and `hud.wheel` now default to off (were on). An install where Mod Settings already saved these values in `user.ini` may keep them on (not checked).
- **Update** Fixes from the [docs audit](contributing/audits/2026-11-30-docs-audit.md#fixes-applied): settings-window and checkbox mentions now point to the Mod Settings page; − is the gearbox toggle in [Wheels](using/hardware/wheels.md) and [G923](using/hardware/g923.md); the README's wheel selection, the shifted-int count in [Settings](using/settings.md). See [safety gate](design/ffb/safety.md), [Architecture](design/architecture.md), [08.1](tasks/08-ffb/08.1-aligning-torque.md).
- **Creation** [Docs audit 2026-11-30](contributing/audits/2026-11-30-docs-audit.md): every page and the README checked against the code at `c86d81a`, following the documentation-audit skill (2389 Research, MIT; credited) where it doesn't conflict with OKF. 23 false or stale claims (most from the settings move to Mod Settings and the − button becoming the gearbox toggle) and 7 task result lines that contradict `task_result`; fixes listed, not yet applied.
- **Update** Version bumped to `0.1.0-alpha.2`.
- **Update** G923 buttons ([Input mappings](using/input-mappings.md)): + (18) toggles force feedback and − (19) toggles the manual gearbox, each on a press (settings `wheel.ffb_toggle_button`, `wheel.gearbox_toggle_button`, replacing `wheel.ffb_on_button` and `wheel.ffb_off_button`).
- **Update** Paddle shifting ([task 9](tasks/09-manual-gearbox.md#paddle-shifting)): the paddles' gear resets to neutral when the player's car changes or paddle shifting is turned on, so a new car no longer gets the last car's gear written while stopped.
- **Update** Review fixes for the settings move ([Settings](using/settings.md#how-it-works)): releases now ship the redscript (`r6/scripts/dryverpunk/`: the settings page and the HUD), and the README lists redscript, Codeware and Mod Settings.
- **Update** G923 buttons ([Input mappings](using/input-mappings.md)): + (18) and − (19) turn force feedback on and off (the kill switch F8 toggles; settings `wheel.ffb_on_button`, `wheel.ffb_off_button`), and the Xbox button (10) is the pad's RB, the game's default in-car radio, so the radio still works while the paddles shift.

- **Create** [Input mappings](using/input-mappings.md): wheel buttons now reach the game as Xbox pad buttons on controller 0 (`plugin/src/pad_buttons.rs`, through the `XInputGetState` hook, in every input mode; setting `input.pad_buttons`, on), so the game's own pad bindings apply (A handbrake, X horn, B exit, LS autodrive, D-pad lights/camera/heal/phone and dialogue choices).
- **Update** Paddle shifting ([task 9](tasks/09-manual-gearbox.md#paddle-shifting)): with the manual gearbox, the paddles (G923 4/5; `wheel.upshift_button`, `wheel.downshift_button`) step R ↔ N ↔ 1 ↔ … ↔ top, with N ↔ R only under 1 m/s, and a 150 ms clutch dip on each shift so no clutch is needed.
- **Create** [External handbrake](using/hardware/handbrake.md): a standalone USB lever as a second, input-only DirectInput device (`InputDevice` in `src/wheel.rs`, `plugin/src/handbrake.rs`), on/off past `handbrake.on_at` with 0.1 hysteresis, ORed into the pad's handbrake. Found by VID/PID or a name with "handbrake"; settings `handbrake.*`, off by default. Not tested with a real lever.

- **Update** Settings move to the game menu ([Settings](using/settings.md#how-it-works)): the plugin's settings are on a Dryverpunk page of Mod Settings (jackhumbert, MIT; v0.2.32 installed, works on 2.5), now required. See [Credits](references/credits.md).
- **Update** Two more surfaces from the triage file ([task 08.5](tasks/08-ffb/08.5-road-suspension.md)): `paper` 0.15 (lighter than cardboard) and `trash_bag` 0.2 (like `trash`). Not yet felt in game.
- **Update** [Development](contributing/development.md#ci-and-releases): the repo is now public, and a new workflow (`.github/workflows/docs.yaml`) publishes this wiki to GitHub Pages at <https://adam-huganir.github.io/dryverpunk/> on each push to `main` that changes it.
- **Result** Gate fix checked (`telemetry-20261130-131703.csv`, 129 s, Makigai MaiMai, up to 28 m/s): the gate stayed open for the whole recording, while the plugin log still printed `paused by: time system Some(true)` on 79 of its 2 s lines, so the time system's paused state really does read true while driving.
- **Update** Engine buzz ([task 08.8](tasks/08-ffb/08.8-engine-drivetrain.md), [Settings](using/settings.md)): a little strong at 0.03–0.07, now 0.02–0.05. Its strength setting `ffb.engine_buzz` now defaults to 1 (was 0): the settings window's Engine buzz switch is on by default, so the buzz looked on while the strength kept it off. The strength label is now "Engine buzz strength (0 = off)".
- **Update** FFB gate ([task 08.10](tasks/08-ffb/08.10-safety-gate.md)): the time system's paused state (`IsPausedState`) no longer closes the gate.
- **Result** Drive with the min-force ramp (`telemetry-20261130-124516.csv`, 105 s, Archer Hella): no force feedback at all. The gate read `paused / menu / slowed / photo mode` from the moment the player got in (98% of ticks; the rest F8 kill, pressed twice), while the game ran at 40–60 ticks/s. See [task 08.10](tasks/08-ffb/08.10-safety-gate.md).
- **Update** Output shaping at center ([task 08.9](tasks/08-ffb/08.9-output-shaping.md), [FFB model v1](design/ffb/model.md#output-shaping)): the minimum force no longer steps from 0 to 0.05 at a request of 0.01; it ramps linearly from 0 to the lifted force over requests up to 0.04, so near-center noise of ±0.01 gives about ±0.02 out instead of ±0.04–0.05. See [Settings](using/settings.md).
- **Result** Rev lights ([G923](using/hardware/g923.md#rev-lights)): the owner confirmed the probe (`task leds`) lights the LEDs. Deployed; not yet driven in game.

## 2026-11-29

- **Update** Rev lights ([G923](using/hardware/g923.md#rev-lights)): the G923 (Xbox) rev LEDs follow the engine RPM over HID++ feature 0x807A (`src/leds.rs`, `plugin/src/rev_lights.rs`, setting `wheel.rev_lights`, on), dark below 60% of the RPM range, full at 93%, blinking above. See [Credits](references/credits.md).
- **Update** Smooth roads and the engine felt too smooth: asphalt and default ground get a road texture floor of 0.08 (was 0; [task 08.5](tasks/08-ffb/08.5-road-suspension.md)), and the engine buzz is 0.03–0.07 (was 0.02–0.06; [task 08.8](tasks/08-ffb/08.8-engine-drivetrain.md)).
- **Result** Dogtown drive (`telemetry-20261129-205829.csv`, 73 s, Caliburn, direct mode): one new surface, `plaster.physmat` (front wheels 28.5–32.7 s, around a wall crash), now in `ffb::SURFACES` with the other triage finds ([task 08.5](tasks/08-ffb/08.5-road-suspension.md)): tiles 0.15; plaster, trash and plastic_electronics 0.2; metal_hollow, metal_heavypiercable and metal_transparent 0.25; mud 0.5. See [task 11](tasks/11-hud-widgets.md), [memory layout](internals/memory-layout.md#wheel-runtime-data).
- **Create** [Task 11: HUD widgets](tasks/11-hud-widgets.md): in-game widgets drawn with the game's UI system in redscript (`redscript/dryverpunk/hud.reds`, needs Codeware): an FFB meter, a steering wheel that turns with the rim, and a drivetrain panel. See [Settings](using/settings.md), [Credits](references/credits.md).
- **Update** One recording key ([Memory scan](internals/memory-scan.md), [Development](contributing/development.md)): F6 now records the telemetry CSV and the memory scan together, and F7 is no longer used.

## 2026-11-28

- **Update** Debug tools behind a setting ([Settings](using/settings.md), [Development](contributing/development.md)): new `debug.enabled` (Debug group, off by default).
- **Update** PR #9 review fixes ([Memory layout](internals/memory-layout.md#motorcycles)): the two-wheel layout is used only when it agrees with the bike class check (a car reading zero rear wheels on mount no longer counts as a bike); contact over 1 (up to 1.5) is accepted on two wheels only; the measured axles reset whenever the player's vehicle pointer changes. See [Credits](references/credits.md).
- **Update** Motorcycle review fixes ([Memory layout](internals/memory-layout.md#motorcycles)): a two-wheel chassis accepts a wheelbase from 1.0 m (cars still 1.5 m), so a short bike no longer falls back to the car's 1.4 m rear axle and over-triggers the rear slide rumble. New test: a bike's rear wheel doesn't feed road texture or the surface floor.
- **Update** FFB on motorcycles ([task 8](tasks/08-ffb.md#result)): the plugin checks whether the player's vehicle is a `vehicleBikeBaseObject` (`vehicle_input::bike`; the CET status line shows "(bike)") and turns aligning torque and the front grip buzz off on bikes, whatever the settings (`ffb::Category::BIKE_OFF`). The rear slide rumble and the other effects stay on. Not yet checked in game.
- **Update** Version bumped to `0.1.0-alpha.1`.
- **Update** PR #8 review fixes ([Settings](using/settings.md)): a settings save whose write or close fails (disk full) deletes the `.tmp` and keeps the old `settings.txt`; a failed save is retried after `SAVE_EVERY` instead of every tick; at start the `.tmp` is read if `settings.txt` is missing (a crash between the save's remove and rename).
- **Update** [Wiki conventions](contributing/wiki-conventions.md): checked the bundle against OKF v0.3; it conforms (all frontmatter parses, `type` present on every concept, subdirectory indexes have no frontmatter, log format is right).

## 2026-11-27

- **Result** First motorcycle ride ([Memory layout](internals/memory-layout.md#motorcycles)): the bike crash at 16:35 was an access violation in the game's render code (a lookup with handle 0), with no Dryverpunk code on the crashing stack and the gearbox off; a second ride with the CSV and memory scan running didn't crash.
- **Update** Motorcycle chassis ([Memory layout](internals/memory-layout.md#motorcycles), [task 10](tasks/10-wheel-physics.md)): the chassis check allows contact up to 1.5 (a bike reads 1.13; those ticks fell back to the heading yaw rate and `IsInAir`); a chassis whose wheels 2 and 3 sit at (0, 0, 0) is a motorcycle (`Chassis::two_wheels`): its road-wheel angle, front-off check. See [08.5](tasks/08-ffb/08.5-road-suspension.md).
- **Update** Strict clutch review fixes ([task 9](tasks/09-manual-gearbox.md)): the stop stall uses the gear's full minimum speed (at least 1 m/s, so R and 1st) instead of the automatic clutch's 4 m/s, so creeping in 1st with a light brake no longer stalls; the throttle over 0.05 keeps the engine running against the brake or handbrake (hill starts).
- **Result** Manual gearbox ([task 9](tasks/09-manual-gearbox.md)): pass.
- **Update** Review follow-ups ([Settings](using/settings.md)): `settings.txt` is saved through a temporary file and a rename, so a crash mid-save can't leave it truncated; the strict clutch switch is labeled "(partial)" and its tooltip says the clutch assists still work; tests for the FFB safety gate (kill switch beats every other state, each closed condition, the watchdog's 100 ms timeout, no force while closed).
- **Update** PR #7 review fixes ([08.8](tasks/08-ffb/08.8-engine-drivetrain.md)): the engine buzz plays under any cue below 0.001, and the thump and shift kick are cut to 0 there (their decay tails kept the buzz off for seconds after each shift); the rev limiter shudder starts at 93% of the range, not 97% (a held limiter read 8,600 rpm, 95% of the fallback range).
- **Update** PR #6 review fixes ([Settings](using/settings.md), [Wheels](using/hardware/wheels.md)): other Logitech wheels get a vendor-wide profile with the G923's values (force sign −1, shifter and handbrake buttons), as before profiles, instead of the generic profile's opposite force sign.

## 2026-11-26

- **Update** Engine and drivetrain (task 08.8), built: an engine buzz (0.02–0.06, 25–60 Hz, rising with the RPM fraction; plays only when no other vibration cue does; setting `ffb.engine_buzz`, off by default) and a shift kick (12 Hz pulse of 0.3, decaying over 0.06 s, when the engaged gear changes above 1 m/s, neutral skipped; setting `ffb.shift_kick`, default 1).
- **Creation** [Settings](using/settings.md) and [Wheels](using/hardware/wheels.md). FFB tuning is paused. The CET settings window now holds the plugin's settings, which replaces the TOML plan.
- **Update** PR #4 review fixes (task 9): a hold interrupted by alt-tab, leaving the car, losing the wheel or the gear table now restores the real target gear at once (it could leave −1 in memory while the car rolled); the brake sends nothing at a standstill (a light brake under 0.1 could drive the car in R or rev it in a forward gear).
- **Update** PR #3 review fixes (task 08.5): the chassis read again checks it looks like a car's 4-wheel data, now by the wheel loads (finite, not negative, summing to at most 1.1 m·g and to at least 0.05 m·g with any wheel touching; no rejections in 81,440 recorded ticks), since fractional contact can't check the layout.
- **Update** Manual gearbox stall margin (task 9): a gear now stalls below half its minimum speed, or below the full minimum with strict clutch on (the switch's first effect; the clutch assists are still to do). Not yet checked in game.
- **Result** Manual gearbox (task 9), confirmed in game: the brake stops the car downhill and the hold keeps it at exactly 0 with no pulsing (`telemetry-20261126-213104.csv`), the handbrake holds it with the throttle pressed, and the handbrake wins over 1st (user).
- **Update** Manual gearbox hold (task 9): the handbrake hold worked in game; with the brake, the hold pulsed downhill (the brake input was withheld for the whole hold, and target −1 doesn't brake a moving car). The brake now keeps braking during a hold until the car is under 0.05 m/s. Not yet checked in game.
- **Update** Manual gearbox (task 9): the standstill hold fluttered in game (target gear flipping several times a second); it now lasts until the brake and handbrake are released (or the gear engages, or 1 m/s), and the rear-torque handbrake guess is gone. The handbrake near a stop disengages the gear, so it wins over 1st. New "Strict clutch" switch, not implemented yet. Not yet checked in game.
- **Update** Manual gearbox brakes at a standstill (task 9): with a real target gear the car crept at ~0.1 m/s and turned in place under full brake or the handbrake; the game only holds a stopped car with target gear −1.
- **Update** Manual gearbox (task 9): shifting confirmed in game on `[vehicle+0xbc8]`.
- **Result** Manual gearbox, first in-game try (task 9): worked on the first car, stuck in neutral after a reload. The transmission pointer `[vehicle+0x5f8]` pointed at static data after the reload (`memscan-1795743211`), so the gearbox wrote nothing. See [Memory layout](internals/memory-layout.md#transmission).
- **Result** Wheel contact (`+0x100`) is a fraction, not 0/1: on rough dirt and stone it reads 0.7–0.99, and the plugin dropped the whole engine chassis read (bumps, surface floor, yaw rate, steering angle, wheel contact) unless every wheel read exactly 0 or 1, so the road cue went silent off-road (`telemetry-20261126-201924.csv`, 52–146 s). See [Memory layout](internals/memory-layout.md#wheel-runtime-data).
- **Update** Manual gearbox: `GameOptions.SetBool` fails for `Vehicle/BlockChangeGear` in game, so the box stayed off ("could not set"). Restored the `GameOptions.Set` string fallback that write test 4 ran with, and the message now shows the errors. Not yet rechecked in game.
- **Update** Road texture by surface (task 08.5): a per-material texture floor from the front wheels' surface names (asphalt 0 up to sand 0.55, faded in over 2–15 m/s), played as the larger of the floor and the damper bumps; CSV `ffb surface`.
- **Result** Road texture surface survey (`telemetry-20261126-200019.csv`, task 08.5): nine surfaces recorded, six new names (sand, cardboard, fabrics, plastic, metal_painted, metal_techpiercable). See [Memory layout](internals/memory-layout.md#wheel-runtime-data).
- **Update** The Dryverpunk CET window is narrower and resizable (text wraps; starts at 380 wide). The status text is down to the device, tick rate and focus, the FFB gate and output, the input path and handbrake, the gearbox and the last error; the per-effect, aligning and physics debug lines are gone (the values are still in the CSV, and the physics check is gone with `wheel_phys::status`).
- **Creation** CET **settings** window (`settings.lua`): on/off switches for each FFB category (aligning torque, soft lock, impact jolt, spring, damper, friction, front buzz, rear rumble, wheelspin, thump, road texture), so effects can be tested individually in game.
- **Result** Built road texture (task 08.5), partial: the front wheels' damped spring force minus its 0.3 s average gives a 30 Hz vibration (0.05 s average, reseeded on touchdown, peaks held 0.1 s; review changes: the first version's 0.3 s average let braking weight transfer through) (2,000 to 8,000 N, up to 0.12, only when no slip cue is active).
- **Update** PR #1 review fixes: the manual gearbox gets gear count 0, not the previous car's, when a car has no drive model or the telemetry update fails ([task 9](tasks/09-manual-gearbox.md)); the plugin gearbox stays off if `Vehicle/BlockChangeGear` can't be set; impacts skip ticks over 50 ms so frame hitches aren't hits ([08.6](tasks/08-ffb/08.6-impacts.md)).
- **Creation** `README.md`: a minimal front page (status, requirements, install from the release zip, build tasks, links into `docs/`, license).
- **Update** Version set to `0.1.0-alpha.0` for the first prerelease. The plugin now reports the prerelease to RED4ext too (`SemVer::exact`, alpha 0), parsed from Cargo's version at compile time.
- **Result** Wheel setup fields named ([Memory layout](internals/memory-layout.md#wheel-setup)): friction multipliers at `+0x84`/`+0x88` and mass at `+0x94` (the fork's names there were wrong), tire grip 1.805 at `+0x98`, braking torque, dampers and suspension lengths in TweakDB order, and spring and swaybar stiffness stored × 1,635.
- **Result** Task 10: poke set 5 found the engine's wheel setup structs (`vehicle::Wheel`, the TweakDB wheel presets) at `[vehicle+0x2D0]+0x110 + i·0x130`, fronts first; dimensions and dampers at the fork's offsets, the rest matched by value.
- **Update** Builds carry their version ([Development](contributing/development.md#versions)): `plugin/build.rs` stamps `0.1.0` (clean at the release tag) or `0.1.0+g<hash>[.dirty]` into the plugin (log, `Dryverpunk_Version()`, RED4ext's SemVer) and the DLL's file properties (`winresource`, MIT, build time only).
- **Update** Memory scan: `findset` searches for several values together (groups of 3+ within a window), `**` searches two pointer levels deep, and several finds in one apply all report. Poke set 5 is built from the current car's TweakDB wheel presets (now listed in the Drive model section) to locate the engine's tire and suspension values (task 10). Not yet run.
- **Update** `task start` launches the game. The game folder for `deploy`, `start` and `plugin:log` is now found through Steam (`scripts/game_dir.ps1`) instead of a hardcoded `D:` path; `GAME_DIR=...` still overrides it ([Development](contributing/development.md#commands)).
- **Update** Added red4ext-rs-bindings (MIT, generated RTTI types, pinned to the patch 2.5 commit) ahead of the in-game UI; the plugin's hand-written `GameObject` and `VehicleObject` markers now come from it. See [Development](contributing/development.md).
- **Update** FFB uses engine values where confirmed (task 10): yaw rate (`[vehicle+0x2D8]+0x2C`, checked against the wheel positions' heading), front wheel angles, per-wheel contact for in the air, and axle distances from the wheel positions and center of mass (`+0x170`); falls back to the old estimates when unreadable.
- **Update** Task 10: the surface under each wheel (`physMaterial` CName at block `+0xA0`, the fork's offset; found in the Delamain's memory scan) is read, resolved to its name, and written to the CSV as text (`phys w0 surface` … `w3`) and shown on the overlay. The CSV now keeps text columns, quoted.
- **Result** Task 10 third car (Delamain, 1,930 kg, `telemetry-20261126-130038.csv`): braking slip does exist on some cars: the Delamain's fronts read `slip?` 0.3–0.94 in a straight full stop (`IsSkidding` 0.2–0.5), where the other two stayed within ±0.1.
- **Update** Spelling switched to American English (tire, curb, center, asphalt) in memory layout, tasks 08, 08.5 and 10; the rule is added to [Wiki conventions](contributing/wiki-conventions.md).
- **Result** Task 10 second car (960 kg, `telemetry-20261126-124722.csv`): load, contact, steering order and time in the air confirmed on both cars; brake torque is per car, but neither locks (slip within ±0.1 under full braking). Load shows weight transfer but not landing impacts (those are in the damper force). [Memory layout](internals/memory-layout.md#wheel-runtime-data) statuses updated.
- **Result** Task 10 drive (`telemetry-20261126-124021.csv`): per-wheel load (`+0xFC`, sums to m·g), contact (`+0x100`) and time in the air (`+0x134`) identified; brake torque, drive torque, slip and ground speed likely (`+0xE8`, `+0xEC`, `+0x118`, `+0xF4`). See [Memory layout](internals/memory-layout.md#wheel-runtime-data).
- **Result** Task 10 wheel blocks placed (memory scan `memscan-1795714431`): `[vehicle+0x2D0]+0x5E0`, `0x190` bytes per wheel (fork `0x188`), the rigid body pointer at each block's `+0x40`; fields after it are the fork's + 8. See [Memory layout](internals/memory-layout.md).
- **Creation** [Memory layout](internals/memory-layout.md): one reference for every game memory offset (vehicle inputs, transmission, wheeled physics, wheel runtime data, rigid body, hooks), each with type, meaning, 2.5 status, source and users, and the writes to avoid. Memory scan, tasks 9 and 10, and the code constants point to it.
- **Result** Task 10 find: `maxWheelTurnDeg` is at `[vehicle+0x2D0]+0xC50` on 2.5 (fork `0xC10`, +0x40), followed by our 2000/2000 turn rate override. Plugin anchor fixed; the wheel blocks' position is still open (preset 1 watches three candidates; the memory scan now records the physics object as a 0x1000-byte block).
- **Result** Task 10 first load: `PhysicsData` (`vehicle+0x2D8`) holds on 2.5 (back-pointer ok, 1,750 kg), but `maxWheelTurnDeg` at `[vehicle+0x2D0]+0xC10` reads 0.03 against TweakDB 45, so the `WheeledPhysics` layout differs.
- **Creation** [Task 10: Wheel physics from memory](tasks/10-wheel-physics.md), from the Let There Be Flight SDK fork's physics structs (found through Kineticle, MIT): `plugin/src/wheel_phys.rs` reads `maxWheelTurnDeg` (checked against TweakDB on the overlay), the rigid body and 23 floats per wheel into `phys …` CSV columns. Not yet run in game.
- **Update** Memory scan poke takes pasted lines `path;kind[;value]` (a line without a value is a watch, `clear`, comments), prints the active set back for reuse, adds `i16` and `u64`; planned sets get **Apply set** buttons (`POKE_PRESETS` in `telemetry.lua`); the analysis prints ready poke lines. Bare path offsets are now hex.
- **Update** Docs and code comment audit: module headers brought up to date (plugin overview, memory scan path, device layer, vehicle state reads, base effects, CET headers); architecture components (device effects, plugin-side telemetry, FFB as built vs model v1, gearbox, memory scan, config as planned).

## 2026-11-25

- **Result** Transmission write test 4 (`BlockChangeGear` on): no more shift attempts, and the HUD gear follows the target gear; but each gear holds a minimum speed (1st about 1.4 m/s, 2nd about 7.8 m/s with no throttle, RPM 800), so a forced high gear at low speed launches the car.
- **Creation** [Task 9: Manual gearbox](tasks/09-manual-gearbox.md), first version built (not yet checked in game): `plugin/src/gearbox.rs` writes the H-shifter's gear into the transmission (target gear never −1; engaged −1 for neutral and clutch), with the clutch pedal and an automatic clutch for braking and stops, and a read-back sanity check before writing.

- **Result** Transmission write test 3 (no pedals, with a memory scan): neutral via engaged gear `+0x3a8` = −1 works (coasted from 14.4 m/s, no crash); the engaged gear, not the target, decides the drive.

- **Result** Transmission write test 2 (`telemetry-20261125-232608.csv`): holding target gear `+0x3a4` and engaged gear `+0x3a8` together engages the gear. 1st pulled to the limiter (15.1 m/s) without the automatic shifting; 2nd engaged while moving (rpm matching). Open: no acceleration in 2nd at full throttle (slope, or other shift state unset), the HUD gear stayed at 1, neutral untested.

- **Result** Transmission write test 1: holding `[vehicle+0x5f8]+0x3a4` at 1 from a stop changed the shown gear but didn't engage it (9,000 rpm at 0.1 m/s), so it's the target gear and the drive follows the engaged gear `+0x3a8`; holding `+0x3a4` at −1 while moving crashed the game (it indexes a gear table with it).

- **Result** First memory scan (`memscan-1795666375`, 97.5 s on the automatic, gears N, R, 1–6): the transmission's gear is an i32 at `[vehicle+0x5f8]+0x3a4`, matching the blackboard gear in every frame and changing one frame earlier (score 1.00). See [Memory scan](internals/memory-scan.md#transmission-state-2026-11-25).

- **Update** F7 now starts and stops the memory scan (read by the plugin); the vehicle method dump is button-only and `Dryverpunk_DumpPresses` is removed.

- **Update** Memory scan framework ([Memory scan](internals/memory-scan.md)): `plugin/src/memscan.rs` records the vehicle object and pointer targets 2 levels deep (safe reads via `ReadProcessMemory`) every 100 ms with reference values (blackboard gear and RPM from CET via `Dryverpunk_SetRefs`, speed, pedals, steer, handbrake, H-shifter).

- **Update** Reverted the MANUAL TRANSMISSION V10 work (user): hybrid input mode, the XInput clutch axis, the Left Shift and automatic clutch, the reverse pedal swap and gear push, the paddle arrow keys, and the gearbox experiment (its result is above).

- **Result** Gearbox experiment (`telemetry-20261125-224224.csv`): with `BlockChangeGear` on and the H-shifter's gear written to the blackboard `GearValue`, the car **never left neutral**: `GearValue` read back −1 the whole time while the shifter went R, 1–5, and full throttle only revved the engine to 9,000 rpm at 0.1 m/s.

- **Update** Gearbox experiment (`cet/dryverpunk/gearbox_test.lua`): with MANUAL TRANSMISSION V10 and its native plugin (`ManualClutch.dll`) disabled, a checkbox turns on the game option `Vehicle/BlockChangeGear` (stops the automatic) and writes the H-shifter's gear (new native `Dryverpunk_ShifterGear`) to the blackboard `GearValue`, the same two calls V10 used; restored on uncheck or unload.

- **Result** Hybrid mode, first run (`telemetry-20261125-222932.csv`, mode 3): shifting worked better.

- **Result** Wheel keys and the Left Shift clutch, second run (`telemetry-20261125-221138.csv`): the clutch telemetry matched the clutch pedal and hard braking; with V10's "require clutch" on, a manual-clutch stop worked once, then other combinations didn't, and reverse misbehaved (stuck near −1.4 m/s, revs rising on the brake).

- **Result** Wheel keys, first run: the handbrake button works; the paddles didn't shift, though the keyboard arrows do in V10. The paddles tapped (down and up in the same tick), which the game didn't see; they now hold the arrow while pulled.

- **Update** Wheel buttons as keys, for testing (`plugin/src/wheel_keys.rs`): upshift paddle (button 4) and downshift paddle (5) tap the Up/Down arrows, which MANUAL TRANSMISSION V10 shifts on (the user re-enables that mod); the accept button (22) holds Space, the game's default handbrake.

- **Result** Wheelspin, first run (`telemetry-20261125-214332.csv`, asphalt): triggered and felt when flooring it while rolling backward (slip 5.0); standing launches in first read only 0.5–1.0, below the 1.5 start. To try off asphalt. Lock-up paused until a wider search of vehicle attributes and methods.

- **Update** Wheelspin (task 08.7): the game's wheel slip (`IsSkidding`, binary-searched over 0.2–5.0 in the plugin) from 1.5 to 5.0 with throttle over 0.3 gives a 25 Hz vibration up to 0.2; the vibration plays the strongest of front buzz, rear rumble, wheelspin and impact thump.

- **Result** Impacts pass (task 08.6): hits felt right and the small landing was noticed (user).

- **Result** Impacts, two runs (`telemetry-20261125-213128.csv`, `-213231.csv`): hits fired on collisions with thumps 0.10–0.40 and jolts up to ±0.30, every sideways jolt toward the side the collision force came from; head-on hits mostly thumped. The only jump was small (0.21 s, 1.6 m/s down): wheel light in the air, landing thump 0.11.

- **Update** Built impacts (task 08.6): a world-velocity jump over 1 m/s in one tick is a hit; its sideways part jolts the wheel toward the hit side (up to 0.6, 80 ms decay, added after the slew limit), and any hit gives a 10 Hz thump on the vibration effect.

- **Result** Aligning torque passes (task 08.1): the lightening at the grip limit and the 40 Hz buzz / 15 Hz rumble were felt at the right times (user). Strengths and frequencies kept for now, to tune later. Task 08.7 partial (slip vibration done; wheelspin and lock-up not built).

- **Result** Slip vibration and the bigger understeer drop, first run (`telemetry-20261125-211506.csv`): median aligning torque falls from 0.20 at 0.6–0.85 grip use to 0.05 at the limit; the 40 Hz buzz and 15 Hz rumble both played (24% of moving samples), each at the expected moments.

- **Update** Slip vibration and a bigger understeer drop (tasks 08.1, 08.7): the G923's sine effect gives a fine 40 Hz buzz (up to 0.15) as grip use goes 0.85 → 1.0 and a 15 Hz rumble (up to 0.25) as rear slip goes 4° → 15°, stronger one only; the steady oversteer pull is removed from the force; mechanical trail share 0.25 → 0.1. Not yet checked in game.

- **Result** Aligning torque version 3, first run (`telemetry-20261125-210319.csv`): understeer and oversteer cues both fire (18 episodes each) but always together, since the car reaches the limit by sliding the rear; the aligning torque's drop and the oversteer pull's rise are in the same direction and cancel, so the force through the limit stays about like a normal corner. Not felt (user).

- **Update** Aligning torque version 3 (tasks 08.1, 08.2, 08.7): trail from the grip in use ($`\lvert v_x r \rvert`$ over a fixed 1.2 g limit, through the inverted brush force curve), so the wheel lightens near the limit whatever the wheel angle; an oversteer cue from rear slip (4–15°, up to 0.3 toward counter-steer); the centering spring falls from 0.35 to 0.15 over 10–20 m/s and the aligning gain goes back to 0.5.

- **Result** Aligning torque with more damping at speed (`telemetry-20261125-205118.csv`): releases at 23–28 m/s now decay in 1.2–2 s (two or three swings) instead of oscillating indefinitely. Near center, the 4% minimum force turns ±0.01 aligning noise into ±0.04–0.05 output steps.

- **Update** Shorter status: the Dryverpunk window no longer shows the startup-tweaks summary (still printed to the CET console), and the `ffb:` line no longer lists the separate paused, menu, photo mode and time readouts; the gate state names the reason.

- **Result** Aligning torque version 2, run (`telemetry-20261125-203556.csv`): torque follows cornering and is zero going straight, but the wheel oscillated at 1.4 Hz at 28–33 m/s: lateral acceleration lags the wheel by about 100 ms, so the torque acts as a late spring. Damper now rises at speed (+0.2 over 15–35 m/s) and the aligning gain drops 0.5 → 0.35. Not yet checked in game.

- **Result** Aligning torque, first run (`telemetry-20261125-202713.csv`): the slip estimate was mostly the commanded angle (9–14° commanded vs 0.4–3° implied by yaw above 8 m/s), so the brush torque curve put its whole peak within about ±7° of wheel at center and the wheel oscillated at 1.7 Hz indefinitely after a release at speed.

- **Update** Built aligning torque (task 08.1): front slip angle from the car's velocity, heading-derived yaw rate and the road-wheel angle (TurnX times the car's `maxWheelTurnDeg`, pushed by CET with `Dryverpunk_SetMaxWheelTurn`), through the brush curve $`x(1-x)^3`$ with $`\alpha_{sl}`$ = 10° plus a 25% mechanical-trail share, gain 0.5, faded in over 2–6 m/s, direct mode only.

- **Result** Base effects, third run (`telemetry-20261125-201805.csv`), hands-off releases at 14–21 m/s: the wheel returns to center in 0.3–0.5 s with one overshoot of about 15–25% and no sustained oscillation; it comes to rest 7–8° off center, where friction outweighs the spring.

- **Result** Base effects, second run (`telemetry-20261125-201356.csv`): with the speed fix the wheel recenters while driving, and the spring, damper and friction follow the speed schedule. The soft-lock wall was held at the G923's physical stop against full output. Oscillation when let go at speed still to judge.

- **Result** Base effects, first run (`telemetry-20261125-200837.csv`): parked weight, the soft-lock wall and the gate behaved and all effects pushed the right way, but there was no centering while driving.

- **Update** Built centering, damping, friction and soft lock (tasks 08.2–08.4).

- **Update** Brush-model formulas for aligning torque (task 08.1), from the Lund report TFRT-7606 and arXiv 2006.16319 (the user's text extracts): one normalized slip $`x = \tan\alpha / \tan\alpha_{sl}`$, $`F_y \propto 3x - 3x^2 + x^3`$, $`M_z \propto x(1-x)^3`$ (our simplification, cross-checked against both papers), so the torque peaks at $`x = 1/4`$ with 58% of peak grip and is zero at the grip peak.

- **Result** FFB safety gate passes (task 08.10, fourth check): the radial menu and the scanner close it while they slow time; a scanner that doesn't slow time leaves it open, as wanted. Every case on the checklist works except the untested passenger seat.

- **Result** FFB gate, third check: the hub menus now close it (`IsInMenu` from CET). The radial menu (hold Alt) and the scanner (Tab) slow time without pausing and left it open. Added a time dilation check (`GetActiveTimeDilation` below 0.95 closes the gate; `time` on the overlay). Not yet checked in game.

- **Result** FFB gate, second check: photo mode now closes it (`IsPhotoModeActive`), but the hub menus (map, progress, inventory) don't set `IsPausedState`, so they left it open; the pause menu still closes it through the watchdog.

- **Update** Trimmed the CET windows. The status and telemetry windows are merged into one **Dryverpunk** config and debug window (plugin status, input mode, CSV, method dump, drive model, plots); the per-field value table is gone (dashboard values are in the export telemetry window, everything in the CSV).

- **Result** FFB safety gate checked in game (task 08.10): driving, on foot, pause menu and loading (watchdog), alt-tab and the F8 kill switch work; photo mode and the hub menus (map, progress) don't stop the car's input update, so the push still applied there.

- **Update** Built the FFB safety gate and output shaping (`plugin/src/ffb.rs`, tasks 08.10 and 08.9): zero force without the wheel, focus, driving, a car input update within 100 ms (the watchdog for pause, menus and loading, to be confirmed), or with the F8 kill switch on; 0.5 s fade-in; clamp with clipping count, 4% min force, slew limit, gain 0.8.

- **Update** Task 8 prior work for the core four (08.1–08.4): Wikipedia tire facts (aligning torque, pneumatic trail, slip angle, Magic Formula, relaxation length), OpenFFBoard (MIT) for endstop, spring, damper, friction and inertia, Microsoft's `DICONDITION`, and irFFB's wiki (no license, so docs only). LMUFFB is proprietary and excluded. Brush-model formulas are still missing. Credits updated.

- **Update** Docs math: GitHub-style ```` ```math ```` blocks and inline `` $`...`$ ``, rendered on the site with a pinned KaTeX (see [Wiki conventions](contributing/wiki-conventions.md#math)). The FFB model's formulas now use it.

- **Creation** [Task 8: Force feedback](tasks/08-ffb.md) with ten subtasks (`tasks/08-ffb/`): aligning torque, centering, damping and friction, soft lock, road and suspension feel, impacts, slip effects, engine and drivetrain, output shaping, and the safety gate. Each lists the feel, our inputs, a pass check, open questions and an empty prior-work table.

- **Update** The repo is on GitHub (private, `adam-huganir/dryverpunk`) with feature branches. See [Development](contributing/development.md#ci-and-releases).

- **Update** Docs review for stale facts: risks, architecture, task index, tools, G923, NativeDB, FFB model and tasks 2–5 now reflect the task 4 outcome. Task 4 marks the CET override results as void (`SetFlat` inside `pcall` never wrote) and drops leftover toggle notes.

- **Update** Renamed the project from cyber-dryver to **Dryverpunk**: crates `dryverpunk` and `dryverpunk-plugin` (`dryverpunk_plugin.dll`), the game folders `red4ext/plugins/dryverpunk/` and CET `mods/dryverpunk/`, natives `Dryverpunk_*`, and the CET window and binding names. Earlier log entries keep the old names. CET key bindings must be set again under the new mod.

- **Update** Added the CET **export telemetry** window (`export_telemetry.lua`): dashboard and overlay channels with stable ids, a first draft of the Phase 6 packet. Added the plugin native `CyberDryver_Pedal(index)` for the wheel's raw pedals.

- **Update** Steering pass-through now applies to every car from CET `onInit` (`startup_tweaks.lua`). Removed `tweaks/cyber-dryver/steering.yaml`, the TweakXL deploy step and the runtime lock test button. TweakXL is no longer a dependency.

- **Result** Task 4, runtime write: a direct `SetFlat` on the current car's drive model doesn't apply live or on re-entering the car (full lock stayed about 31°). It does apply after a save reload and a respawn (8°). Drive-model flats are read at vehicle spawn.

- **Result** Task 4: CET `onInit` drive-model changes work for every car (`maxWheelTurnDeg` 10 on 81 drive models, much wider turning radius in game). `TweakDB:SetFlat` fails inside `pcall` ("expected userdata, received nil"), so the earlier CET runtime override never wrote anything, and its "runtime changes don't apply" conclusion is void.

- **Update** Added `cet/cyber-dryver/startup_tweaks.lua`: drive-model changes for every car from CET `onInit`, before a save loads. Detection test: `maxWheelTurnDeg` 10 on all cars.

- **Result** Task 4 **passed**: direct injection, plus `steering.yaml` through TweakXL, plus ±270° steering with curve 1.4. Range and curve tuning, other cars, and scene and autodrive gating move to Phase 1.

- **Result** Task 4, ±270° with curve 1.4: "a little better" (user). Full lock is reached mainly when crawling, wheel → yaw is 64 ms (the quickest yet), and small inputs track better. Further tuning goes to the Phase 1 config.

- **Update** Direct mode steering: ±270° with a mild curve (wheel^(1/1.4)).

- **Result** Task 4, ±180° drive: full lock comes too early. The wheel was past 180° on 13% of ticks (28% at 4–15 m/s), up to 377°. Near center it's slightly sluggish at mid speed.

- **Update** Direct mode steering is now linear over ±180° of wheel (`DIRECT_STEER_RANGE` 0.4, 360° lock to lock); XInput mode keeps ±270°.

- **Result** Task 4, curve-off drive: "unresponsive" (user). With `steering.yaml`, the game's response per degree of TurnX is about the same with or without the curve, so the game is now roughly linear. The earlier 1.65 curve came from the drive model's input smoothing. What's left is our wheel → TurnX sensitivity: between the curve (twitchy) and linear at ±270° (unresponsive).

- **Result** Task 4, recorded `steering.yaml` drive (curve on): about 3× the road-wheel angle at 15–25 m/s compared with before, no extra cut above 25 m/s, and wheel → yaw in 138 ms. Small inputs at speed are noisy. Deployed `STEER_CURVE_EXP` = 1.0 (linear) for the comparison drive. The CSV's text `drive model` column was dropped (the CSV keeps numbers only), so it's now `max wheel turn deg`.

- **Result** Task 4, first drive with `steering.yaml`: "VERY twitchy (in the best way)" (user). The steering now responds directly. The inverse curve may now over-boost small inputs; to be checked with a recording.

- **Update** Steering pass-through values moved to `tweaks/cyber-dryver/steering.yaml` (TweakXL, Caliburn only). Removed the CET steering override, which never applied. Every earlier "override on" drive was effectively override off. CSV rows now carry a `drive model` column.

- **Result** Task 4, TweakXL test: setting the Caliburn's `maxWheelTurnDeg` to 10° from a TweakXL `.yaml` took effect (value read back, handling drastically different). Drive-model changes go through TweakXL at game start, not the CET runtime override.

- **Result** Task 4, full-lock test: setting `maxWheelTurnDeg` to 10° with the CET override made no visible difference, even after a save reload and a car respawn. The runtime override doesn't reach the physics; the next test is TweakXL at game start. The telemetry window shows the record names to target.
- **Update** Added a TweakXL detection test (`tweaks/cyber-dryver/steering-test.yaml`: the Caliburn's full lock 45° → 10°). `task deploy` now also copies the tweaks to `r6/tweaks/cyber-dryver/`.

- **Update** The steering override temporarily also sets `maxWheelTurnDeg` to 10° (from 34.85°), to check whether the override reaches the car's physics at all.

- **Result** Task 4, override A/B in direct mode: the near-instant override makes the yaw response slightly quicker (wheel → yaw peak 160 → 147 ms) but doesn't change the steady-state gain. Unsaturated, the road-wheel angle is about 0.22 · cmd^1.65 of full lock, so small and medium inputs are heavily cut by something the rate and speed flats don't explain.
- **Result** Task 4, inverse curve drives: below 13 m/s the response is close to linear (0.66 · wheel^1.07, no lag), but the gain falls about 5× from 9 to 20 m/s, and the steering override still shows no measurable effect. It's probably not reaching the car's physics.
- **Update** Direct mode now sends wheel^(1/1.65) (`STEER_CURVE_EXP` in `plugin/src/lib.rs`) to undo that curve. Not yet tested in game.

## 2026-11-24

- **Result** Task 4, three-mode drive: **Option B (direct) works and is chosen. The wheel registers from 0.05 (XInput: 0.125), and the front wheels react in 19–25 ms (XInput: 77–729 ms). The pedals are analog, and the unintended "off" run confirms the effect.**
- **Update** Code review triage (`CLAUDE-REVIEW.md`). Kept: the forward-axis clamp, the denormal check in the offset sanity check, a focus gate for direct writes, and the injected values in the overlay. See [task 4](tasks/04-xinput-steering-linearity.md).

- **Update** Built Option B (`plugin/src/vehicle_input.rs`). It detours `UpdateVehicleCameraInput` and writes TurnX, Accelerate, Decelerate and the forward axis for the player's vehicle only, with an offset sanity check. Direct mode is the default; XInput and off are selectable from the telemetry window. Not yet tested in game.

- **Update** The project is now MIT-licensed (`LICENSE`, plus `license` in both crates). Relicensing under the GPL stays an option if real GPL code is ever needed. [Credits](references/credits.md) and the conventions are updated.

- **Creation** [Credits and attribution](references/credits.md): every outside project, dataset and write-up used so far, with what was taken, where, and its license. Added a repo convention to credit sources in the same change and not to copy GPL code. Immersive Driving is GPL-3.0, so only its facts (hook hash, offsets) are used. This repo has no license yet.

- **Update** Option B located: Immersive Driving (ArthurHub) hooks `vehicle::BaseObject::UpdateVehicleCameraInput` (hash `501486464`) and writes TurnX at `+0x278` on game 2.5. Both the offsets and the hash check out on this install. Added it and the natpoh Moza wheel mod to [Mods](references/mods.md).

- **Result** Task 4 A/B: the test car's drive model limits steering input to 0.1–1 per second and cuts lock to 59% above 14.4 m/s and 35% above 38.9 m/s. The steering override made the yaw response faster (half-rise 691 to 388 ms), but small wheel inputs (≤0.1–0.14) still don't steer. Hand driving can't separate the deadzone from the slow input rate.

- **Update** Added a steering override toggle to the telemetry window. It raises the current car's `turnUpdate*` and `wheelTurnMax*` drive-model flats to pass-through values, restores them on toggle-off, and labels CSV rows with `steering override`. It's for the task 4 A/B test.

- **Result** Task 4, second wheel drive: deadzone compensation works (steering registers from about 0.15 of wheel, and the front wheels react in about 100 ms), but the yaw response is still weak and lags 250–370 ms. Task 5: the blackboard suspension forces and `MeanSlipRatio` stay 0 on cars, so there's no ready-made lateral force. `wheel slip >=` tracks driven-wheel spin.

- **Result** Task 4, first wheel drive: injection works (analog throttle and brake reach the game), but steering was unresponsive. The causes measured: the game's 0.24 stick deadzone (about ±108° of wheel), full stick only at ±450°, about 300 ms of game-side smoothing, and steering gain falling with speed. The plugin now maps ±270° to full stick and compensates for the deadzone.

- **Creation** [NativeDB vehicle findings](references/game-api/nativedb.md): blackboard physics outputs (`SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio` and more), the TweakDB steering pipeline flats (`maxWheelTurnDeg`, `turnUpdate*`, `wheelTurnMax*PerSecond`), and per-wheel persistent state.

- **Update** Phase 1 input injection, Option A: the plugin detours `XInputGetState` (from `XINPUT9_1_0.dll`) and reports the G923 as Xbox controller 0. The wheel drives the left stick X, the throttle the right trigger and the brake the left trigger. Ready for the task 4 test.

- **Result** Task 5, third recording (parked, wheel and pedals in use): the wheel reaches ±1.00, the game gets no G923 input yet, and `vehicleController` only controls lights. Removed the CET hotkeys for recording and dumping, because a CET binding on F6 together with the plugin's own F6 fired twice and made recording hold-to-record.

- **Update** F6 starts and stops the telemetry CSV, and F7 dumps the vehicle methods. The plugin reads the keys and exposes press counters for the CET mod.

- **Result** Task 5, second recording: the vehicle properties `acceleration`/`deceleration` are the throttle and brake inputs (0/1 on the keyboard). `IsInAir`, `AreFrontWheelsCentered`, `GetCollisionForce` and `hitTimestamp` are usable. `IsSkidding` takes a wheel-slip threshold, so the explorer now sweeps it as a coarse wheel slip. The dump also covers `vehicleController`.

- **Update** Corrected the task 5 gear encoding: `GearValue` 0 is reverse and -1 is neutral, not the other way round.

- **Result** Task 5, first recording: speed, RPM, gear and velocity read every tick, and yaw rate, lateral velocity, slip and g can be derived. There is no script getter for steering angle, angular velocity or tire data. Added candidates from the method dump to the explorer.

- **Update** Task 5 started: a CET telemetry explorer window (`cet/cyber-dryver/telemetry.lua`) with ages per field, derived kinematics, blackboard discovery, a method dump and CSV recording. The plugin now exports `CyberDryver_Steer()`.

- **Update** Added a repo convention: YAML files use `.yaml`. Renamed `Taskfile.yml` to `Taskfile.yaml`.

- **Update** Fixed the force direction. The G923 turns right on a negative DirectInput magnitude, so `set_force` now flips the sign and positive means push right. F10 pushes left and F11 right, as labeled.

- **Update** The overlay, plugin log and probe now show the D-pad (POV hat 0) as a direction.

- **Update** Added a CET status overlay (`cet/cyber-dryver/init.lua`). The plugin exports `CyberDryver_Status()`, a live text of the device, tick rate, focus, force, steering, gear, axes, buttons and the last error.

- **Update** Mapped the shifter: R = button 11, 1–6 = buttons 12–17. Added `State::gear()`, and the plugin log now shows the gear.

- **Result** Tasks 2 and 3 passed in game 2.5. The plugin loads, ticks every frame, opens the G923 with the game window (`W2ViewportClass`, exclusive and background), reads the wheel and shifter, and plays constant force. Moved the test keys to F10/F11, because F9 is quick load.

- **Update** Started the RED4ext plugin (`plugin/`, red4ext-rs v0.11.2, Rust 1.95.0). It logs the per-tick rate and runs the task 3 wheel test in the game. Added the [Development](contributing/development.md) page.

- **Result** Task 3, outside the game: the probe reads all G923 inputs and plays constant force correctly.

- **Update** Task 3 started: added the DirectInput8 device layer (`src/wheel.rs`) and `task probe`. The G923 enumerates as `046D:C26E` with force feedback.

- **Update** Renamed the Phase 0 "spikes" to "tasks": `spikes/` is now `tasks/`, with page type `Task` and the `task_result` key. Older entries below still say "spike".
- **Result** Task 1 passed: the VR Port works on game 2.5, so the project now targets 2.5 instead of 2.31. Task 2 decided: Rust with red4ext-rs.

- **Deprecation** Deleted `cp2077-wheel-ffb-plan.md` from the repo root. This wiki is now the source of truth for the plan.

- **Update** Added `scripts/okf_site.py`, which builds the wiki as a static site with Kiso 0.2.7. Documented it in [Wiki conventions](contributing/wiki-conventions.md#building-the-site).

- **Initialization** Set up `docs/` as an OKF v0.3 bundle. Split `cp2077-wheel-ffb-plan.md` into concept pages: overview, architecture, risks, G923 hardware notes, the FFB model, safety rules, one page per Phase 0 spike, and the reference lists.
