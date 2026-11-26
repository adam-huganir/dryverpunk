# cyber-dryver wiki log

## 2026-11-26

- **Result** Built road texture (task 08.5), partial: the front wheels' damped spring force minus its 0.3 s average gives a 30 Hz vibration (0.05 s average, reseeded on touchdown, peaks held 0.1 s; review changes: the first version's 0.3 s average let braking weight transfer through) (2,000 to 8,000 N, up to 0.12, only when no slip cue is active). New `Chassis::damper_force`, overlay `road`, CSV `ffb road`. Prior-work search found no formula from damper speed to force feedback (only the idea of texture as a separate vibration layer), so the method is ours. Replayed on `telemetry-20261126-133437.csv`: the fast part of the damper force is 2.5 times larger on concrete and dirt (about 1,060 N) than on asphalt (about 430 N); thresholds chosen so asphalt is nearly silent. Not yet checked in game; game testing wasn't available.
- **Update** PR #1 review fixes: the manual gearbox gets gear count 0, not the previous car's, when a car has no drive model or the telemetry update fails ([task 9](tasks/09-manual-gearbox.md)); the plugin gearbox stays off if `Vehicle/BlockChangeGear` can't be set; impacts skip ticks over 50 ms so frame hitches aren't hits ([08.6](tasks/08-ffb/08.6-impacts.md)); memscan Clear all also cancels queued finds; `task memscan` finds recordings through `GAME_DIR` (`--dir`) and says so when there are none; `task plugin:log` needs the game folder. Not yet checked in game.
- **Creation** `README.md`: a minimal front page (status, requirements, install from the release zip, build tasks, links into `docs/`, license).
- **Update** Version set to `0.1.0-alpha.0` for the first prerelease. The plugin now reports the prerelease to RED4ext too (`SemVer::exact`, alpha 0), parsed from Cargo's version at compile time.
- **Result** Wheel setup fields named ([Memory layout](memory-layout.md#wheel-setup)): friction multipliers at `+0x84`/`+0x88` and mass at `+0x94` (the fork's names there were wrong), tire grip 1.805 at `+0x98`, braking torque, dampers and suspension lengths in TweakDB order, and spring and swaybar stiffness stored × 1,635. `+0x8C`/`+0x90` differ front to rear and aren't TweakDB values: the next lead for a grip limit. The presets file is now one per car.
- **Result** Task 10: poke set 5 found the engine's wheel setup structs (`vehicle::Wheel`, the TweakDB wheel presets) at `[vehicle+0x2D0]+0x110 + i·0x130`, fronts first; dimensions and dampers at the fork's offsets, the rest matched by value. Drive on engine values: yaw rate confirmed in game (corr 0.991 against CET's), surface names resolve (concrete, asphalt, dirt, …). Axle distances drift while moving (update timing), so they're now measured near standstill and held; the CET mod writes `wheel-presets.txt` to name the remaining setup fields.
- **Update** Builds carry their version ([Development](development.md#versions)): `plugin/build.rs` stamps `0.1.0` (clean at the release tag) or `0.1.0+g<hash>[.dirty]` into the plugin (log, `Dryverpunk_Version()`, RED4ext's SemVer) and the DLL's file properties (`winresource`, MIT, build time only). `task deploy` and the release write it into the CET mod as `version.lua`; the Dryverpunk window shows it and flags a plugin mismatch. The version now lives once, in `[workspace.package]`, and the release fails unless the tag and the built DLL match it.
- **Update** Memory scan: `findset` searches for several values together (groups of 3+ within a window), `**` searches two pointer levels deep, and several finds in one apply all report. Poke set 5 is built from the current car's TweakDB wheel presets (now listed in the Drive model section) to locate the engine's tire and suspension values (task 10). Not yet run.
- **Update** `task start` launches the game. The game folder for `deploy`, `start` and `plugin:log` is now found through Steam (`scripts/game_dir.ps1`) instead of a hardcoded `D:` path; `GAME_DIR=...` still overrides it ([Development](development.md#commands)).
- **Update** Added red4ext-rs-bindings (MIT, generated RTTI types, pinned to the patch 2.5 commit) ahead of the in-game UI; the plugin's hand-written `GameObject` and `VehicleObject` markers now come from it. Its `Vector4` can't be used for `call!` results (no `Default`), so ours stays. red4ext-rs is now referenced by tag to unify with the bindings. Types only, no methods: script calls and the memory offsets are unchanged. Second git dependency to watch ([Development](development.md)).
- **Update** FFB uses engine values where confirmed (task 10): yaw rate (`[vehicle+0x2D8]+0x2C`, checked against the wheel positions' heading), front wheel angles, per-wheel contact for in the air, and axle distances from the wheel positions and center of mass (`+0x170`); falls back to the old estimates when unreadable. Also confirmed: body velocity, wheel world positions, rear order w2 rear right and w3 rear left; the fork's orientation (`+0x30`) is wrong on 2.5. Not yet driven.
- **Update** Task 10: the surface under each wheel (`physMaterial` CName at block `+0xA0`, the fork's offset; found in the Delamain's memory scan) is read, resolved to its name, and written to the CSV as text (`phys w0 surface` … `w3`) and shown on the overlay. The CSV now keeps text columns, quoted.
- **Result** Task 10 third car (Delamain, 1,930 kg, `telemetry-20261126-130038.csv`): braking slip does exist on some cars: the Delamain's fronts read `slip?` 0.3–0.94 in a straight full stop (`IsSkidding` 0.2–0.5), where the other two stayed within ±0.1. So the "no lock-up" conclusion is revised to per car; `slip?` scale and sign are open. Per-wheel contact catches single-wheel lifts on rough ground that `IsInAir` misses. Load, steering and contact hold on all three cars.
- **Update** Spelling switched to American English (tire, curb, center, asphalt) in memory layout, tasks 08, 08.5 and 10; the rule is added to [Wiki conventions](wiki-conventions.md).
- **Result** Task 10 second car (960 kg, `telemetry-20261126-124722.csv`): load, contact, steering order and time in the air confirmed on both cars; brake torque is per car, but neither locks (slip within ±0.1 under full braking). Load shows weight transfer but not landing impacts (those are in the damper force). [Memory layout](memory-layout.md#wheel-runtime-data) statuses updated.
- **Result** Task 10 drive (`telemetry-20261126-124021.csv`): per-wheel load (`+0xFC`, sums to m·g), contact (`+0x100`) and time in the air (`+0x134`) identified; brake torque, drive torque, slip and ground speed likely (`+0xE8`, `+0xEC`, `+0x118`, `+0xF4`). The game doesn't simulate lock-up: under full braking slip stays 0 and the wheels keep turning. CSV columns renamed; [Memory layout](memory-layout.md#wheel-runtime-data) updated.
- **Result** Task 10 wheel blocks placed (memory scan `memscan-1795714431`): `[vehicle+0x2D0]+0x5E0`, `0x190` bytes per wheel (fork `0x188`), the rigid body pointer at each block's `+0x40`; fields after it are the fork's + 8. Steering angle at block `+0x104` confirmed (front left and right, Ackermann); rotation, spring, swaybar and damper fit by range. Also found the commanded angle and input in the physics object. `wheel_phys.rs`, preset 1 and [Memory layout](memory-layout.md) updated.
- **Creation** [Memory layout](memory-layout.md): one reference for every game memory offset (vehicle inputs, transmission, wheeled physics, wheel runtime data, rigid body, hooks), each with type, meaning, 2.5 status, source and users, and the writes to avoid. Memory scan, tasks 9 and 10, and the code constants point to it.
- **Result** Task 10 find: `maxWheelTurnDeg` is at `[vehicle+0x2D0]+0xC50` on 2.5 (fork `0xC10`, +0x40), followed by our 2000/2000 turn rate override. Plugin anchor fixed; the wheel blocks' position is still open (preset 1 watches three candidates; the memory scan now records the physics object as a 0x1000-byte block).
- **Result** Task 10 first load: `PhysicsData` (`vehicle+0x2D8`) holds on 2.5 (back-pointer ok, 1,750 kg), but `maxWheelTurnDeg` at `[vehicle+0x2D0]+0xC10` reads 0.03 against TweakDB 45, so the `WheeledPhysics` layout differs. **Update** Memory scan poke gets `find path;kind;value[;size]` (one search, `*` for every block the vehicle points to) and a selectable status box; preset 2 searches for the max wheel turn.
- **Creation** [Task 10: Wheel physics from memory](tasks/10-wheel-physics.md), from the Let There Be Flight SDK fork's physics structs (found through Kineticle, MIT): `plugin/src/wheel_phys.rs` reads `maxWheelTurnDeg` (checked against TweakDB on the overlay), the rigid body and 23 floats per wheel into `phys …` CSV columns. Not yet run in game.
- **Update** Memory scan poke takes pasted lines `path;kind[;value]` (a line without a value is a watch, `clear`, comments), prints the active set back for reuse, adds `i16` and `u64`; planned sets get **Apply set** buttons (`POKE_PRESETS` in `telemetry.lua`); the analysis prints ready poke lines. Bare path offsets are now hex.
- **Update** Docs and code comment audit: module headers brought up to date (plugin overview, memory scan path, device layer, vehicle state reads, base effects, CET headers); architecture components (device effects, plugin-side telemetry, FFB as built vs model v1, gearbox, memory scan, config as planned); risks (memory writes, the blocked automatic left on after a crash, aligning torque basis); development (gearbox files, scripts, `task memscan`); tasks 08.2 and 08.3 marked pass per the user's earlier feel report, and a per-effect status table on task 8.

## 2026-11-25

- **Result** Transmission write test 4 (`BlockChangeGear` on): no more shift attempts, and the HUD gear follows the target gear; but each gear holds a minimum speed (1st about 1.4 m/s, 2nd about 7.8 m/s with no throttle, RPM 800), so a forced high gear at low speed launches the car.
- **Creation** [Task 9: Manual gearbox](tasks/09-manual-gearbox.md), first version built (not yet checked in game): `plugin/src/gearbox.rs` writes the H-shifter's gear into the transmission (target gear never −1; engaged −1 for neutral and clutch), with the clutch pedal and an automatic clutch for braking and stops, and a read-back sanity check before writing; `cet/dryverpunk/gearbox.lua` adds the Manual gearbox checkbox, blocks the automatic while on, and passes the forward gear count. The Drive model section now lists the car's TweakDB gear table.

- **Result** Transmission write test 3 (no pedals, with a memory scan): neutral via engaged gear `+0x3a8` = −1 works (coasted from 14.4 m/s, no crash); the engaged gear, not the target, decides the drive. The automatic keeps attempting shifts against the held values (timer `+0x38c` restarting, HUD gear flickering), and its downshift attempts set the post-shift RPM `+0x3b0`, which surged the car from 2.9 to 14.8 m/s with no throttle in forced 2nd. Next: the same with `Vehicle/BlockChangeGear` on.

- **Result** Transmission write test 2 (`telemetry-20261125-232608.csv`): holding target gear `+0x3a4` and engaged gear `+0x3a8` together engages the gear. 1st pulled to the limiter (15.1 m/s) without the automatic shifting; 2nd engaged while moving (rpm matching). Open: no acceleration in 2nd at full throttle (slope, or other shift state unset), the HUD gear stayed at 1, neutral untested.

- **Result** Transmission write test 1: holding `[vehicle+0x5f8]+0x3a4` at 1 from a stop changed the shown gear but didn't engage it (9,000 rpm at 0.1 m/s), so it's the target gear and the drive follows the engaged gear `+0x3a8`; holding `+0x3a4` at −1 while moving crashed the game (it indexes a gear table with it). **Update** The poke holds several values at once (Clear all), to set target and engaged gear together. Not yet run.

- **Result** First memory scan (`memscan-1795666375`, 97.5 s on the automatic, gears N, R, 1–6): the transmission's gear is an i32 at `[vehicle+0x5f8]+0x3a4`, matching the blackboard gear in every frame and changing one frame earlier (score 1.00). Its neighbors: `+0x3a8` engaged gear (−1 while a shift runs), `+0x3ac` previous gear, `+0x3b0` a per-shift RPM, `+0x38c` a shift timer (−inf when idle). See [Memory scan](memory-scan.md#transmission-state-2026-11-25). Not yet written to.

- **Update** F7 now starts and stops the memory scan (read by the plugin); the vehicle method dump is button-only and `Dryverpunk_DumpPresses` is removed.

- **Update** Memory scan framework ([Memory scan](memory-scan.md)): `plugin/src/memscan.rs` records the vehicle object and pointer targets 2 levels deep (safe reads via `ReadProcessMemory`) every 100 ms with reference values (blackboard gear and RPM from CET via `Dryverpunk_SetRefs`, speed, pedals, steer, handbrake, H-shifter); `scripts/memscan.py` (`task memscan`) ranks offsets by consistent per-level code, same-frame changes, or correlation, and prints poke paths; a poke in the Dryverpunk window holds a value at a path to test a candidate. Tested on a synthetic recording. Prior-work search first (web, NativeDB, Nexus with the user's login): no public map of the transmission state; Manual Transmission V10 (Nexus 28342) does it in a closed native plugin whose permissions require asking the author. Not yet run in game.

- **Update** Reverted the MANUAL TRANSMISSION V10 work (user): hybrid input mode, the XInput clutch axis, the Left Shift and automatic clutch, the reverse pedal swap and gear push, the paddle arrow keys, and the gearbox experiment (its result is above). Kept the handbrake button (accept, 22 → Space), which works with the game's own handbrake. The entries above stay as the record of what was tried. Next: a framework for finding game state in memory (the transmission first).

- **Result** Gearbox experiment (`telemetry-20261125-224224.csv`): with `BlockChangeGear` on and the H-shifter's gear written to the blackboard `GearValue`, the car **never left neutral**: `GearValue` read back −1 the whole time while the shifter went R, 1–5, and full throttle only revved the engine to 9,000 rpm at 0.1 m/s. So the blackboard value is a display copy the game rewrites from the real transmission, and `BlockChangeGear` just freezes the current gear (here neutral). V10's real gear change is its native plugin's `MtSetRecoveryGear`, which it calls next to the blackboard write. Owning the gearbox needs native access to the transmission state, not script calls.

- **Update** Gearbox experiment (`cet/dryverpunk/gearbox_test.lua`): with MANUAL TRANSMISSION V10 and its native plugin (`ManualClutch.dll`) disabled, a checkbox turns on the game option `Vehicle/BlockChangeGear` (stops the automatic) and writes the H-shifter's gear (new native `Dryverpunk_ShifterGear`) to the blackboard `GearValue`, the same two calls V10 used; restored on uncheck or unload. Question: are the game's own mechanics enough for Dryverpunk to own the gearbox, instead of more workarounds for V10 (hybrid mode, pedal swaps, Left Shift clutch, still uncommitted)? Pedals in direct mode. CSV columns `gearbox test`, `shifter gear`. Not yet run.

- **Result** Hybrid mode, first run (`telemetry-20261125-222932.csv`, mode 3): shifting worked better. Stopping was mixed: in 1st under full brake the car sometimes held at 1.3 m/s (V10's engine keeps the gear's crawl speed; its car gearbox sets `usesAnalogClutch = false`, so the stick clutch may not count for cars; its engine side is a native plugin, `red4ext/plugins/ManualTransmission/ManualClutch.dll`). Reverse misbehaved for two game reasons: holding the brake at a standstill starts the game's own reverse (`isReversing` 1, 9,000 rpm in 3rd), and in reverse gear the game drives on Decelerate, so the throttle did nothing (−1.4 m/s) and the brake revved. **Update** Hybrid now follows the gear (CET pushes `bb GearValue` with `Dryverpunk_SetGear`): pedals swapped in reverse, no brake below 0.5 m/s; the clutch (pedal past half, or automatic) also holds Left Shift, V10's clutch key. Not yet checked in game.

- **Result** Wheel keys and the Left Shift clutch, second run (`telemetry-20261125-221138.csv`): the clutch telemetry matched the clutch pedal and hard braking; with V10's "require clutch" on, a manual-clutch stop worked once, then other combinations didn't, and reverse misbehaved (stuck near −1.4 m/s, revs rising on the brake). Reading V10's Lua (no license file; the user allowed it): its clutch key is ignored unless "require clutch" is on; it reads throttle and brake from the game's `Accelerate`/`Decelerate` input actions, which direct mode bypasses, so it always saw no pedals; and it sets the engine throttle itself, which direct mode's writes can override. **Update** New input mode 3, **hybrid**: steering direct, pedals as XInput triggers, the clutch pedal as left stick Y (V10's default `mt_clutch_axis`, pressed = down); the automatic clutch now drives that axis instead of Left Shift. Not yet checked in game.

- **Result** Wheel keys, first run: the handbrake button works; the paddles didn't shift, though the keyboard arrows do in V10. The paddles tapped (down and up in the same tick), which the game didn't see; they now hold the arrow while pulled. **Update** Automatic clutch: V10's engine in gear out-pushes the brakes (user: a real car's brakes would just stop it), so the plugin holds Left Shift (V10's clutch key) while the clutch pedal is past half, the brake is over 0.6, or the brake is on below 4 m/s. Overlay shows the clutch. Not yet checked in game.

- **Update** Wheel buttons as keys, for testing (`plugin/src/wheel_keys.rs`): upshift paddle (button 4) and downshift paddle (5) tap the Up/Down arrows, which MANUAL TRANSMISSION V10 shifts on (the user re-enables that mod); the accept button (22) holds Space, the game's default handbrake. Sent with `SendInput` scan codes, only while the game is focused and the player drives; the handbrake key is released when either stops or the plugin unloads. Overlay shows shifts sent and the handbrake state. Not yet checked in game.

- **Result** Wheelspin, first run (`telemetry-20261125-214332.csv`, asphalt): triggered and felt when flooring it while rolling backward (slip 5.0); standing launches in first read only 0.5–1.0, below the 1.5 start. To try off asphalt. Lock-up paused until a wider search of vehicle attributes and methods.

- **Update** Wheelspin (task 08.7): the game's wheel slip (`IsSkidding`, binary-searched over 0.2–5.0 in the plugin) from 1.5 to 5.0 with throttle over 0.3 gives a 25 Hz vibration up to 0.2; the vibration plays the strongest of front buzz, rear rumble, wheelspin and impact thump. Lock-up not built: across 8 drives `IsSkidding` read 0 in 89% of hard-braking samples (1.3–2.7 g deceleration), so the game doesn't show brake lock. Not yet checked in game.

- **Result** Impacts pass (task 08.6): hits felt right and the small landing was noticed (user).

- **Result** Impacts, two runs (`telemetry-20261125-213128.csv`, `-213231.csv`): hits fired on collisions with thumps 0.10–0.40 and jolts up to ±0.30, every sideways jolt toward the side the collision force came from; head-on hits mostly thumped. The only jump was small (0.21 s, 1.6 m/s down): wheel light in the air, landing thump 0.11.

- **Update** Built impacts (task 08.6): a world-velocity jump over 1 m/s in one tick is a hit; its sideways part jolts the wheel toward the hit side (up to 0.6, 80 ms decay, added after the slew limit), and any hit gives a 10 Hz thump on the vibration effect. In the air (`IsInAir`) the aligning torque is off and the spring at 30%; landing gives a thump from the downward speed. Overlay and `ffb impact/thump/in air` CSV columns. Not yet checked in game.

- **Result** Aligning torque passes (task 08.1): the lightening at the grip limit and the 40 Hz buzz / 15 Hz rumble were felt at the right times (user). Strengths and frequencies kept for now, to tune later. Task 08.7 partial (slip vibration done; wheelspin and lock-up not built).

- **Result** Slip vibration and the bigger understeer drop, first run (`telemetry-20261125-211506.csv`): median aligning torque falls from 0.20 at 0.6–0.85 grip use to 0.05 at the limit; the 40 Hz buzz and 15 Hz rumble both played (24% of moving samples), each at the expected moments.

- **Update** Slip vibration and a bigger understeer drop (tasks 08.1, 08.7): the G923's sine effect gives a fine 40 Hz buzz (up to 0.15) as grip use goes 0.85 → 1.0 and a 15 Hz rumble (up to 0.25) as rear slip goes 4° → 15°, stronger one only; the steady oversteer pull is removed from the force; mechanical trail share 0.25 → 0.1. Not yet checked in game.

- **Result** Aligning torque version 3, first run (`telemetry-20261125-210319.csv`): understeer and oversteer cues both fire (18 episodes each) but always together, since the car reaches the limit by sliding the rear; the aligning torque's drop and the oversteer pull's rise are in the same direction and cancel, so the force through the limit stays about like a normal corner. Not felt (user).

- **Update** Aligning torque version 3 (tasks 08.1, 08.2, 08.7): trail from the grip in use ($`\lvert v_x r \rvert`$ over a fixed 1.2 g limit, through the inverted brush force curve), so the wheel lightens near the limit whatever the wheel angle; an oversteer cue from rear slip (4–15°, up to 0.3 toward counter-steer); the centering spring falls from 0.35 to 0.15 over 10–20 m/s and the aligning gain goes back to 0.5. Learning the grip limit per car was tried on the recordings and dropped (lateral acceleration spikes to 2–4 g). Not yet checked in game.

- **Result** Aligning torque with more damping at speed (`telemetry-20261125-205118.csv`): releases at 23–28 m/s now decay in 1.2–2 s (two or three swings) instead of oscillating indefinitely. Near center, the 4% minimum force turns ±0.01 aligning noise into ±0.04–0.05 output steps.

- **Update** Shorter status: the Dryverpunk window no longer shows the startup-tweaks summary (still printed to the CET console), and the `ffb:` line no longer lists the separate paused, menu, photo mode and time readouts; the gate state names the reason.

- **Result** Aligning torque version 2, run (`telemetry-20261125-203556.csv`): torque follows cornering and is zero going straight, but the wheel oscillated at 1.4 Hz at 28–33 m/s: lateral acceleration lags the wheel by about 100 ms, so the torque acts as a late spring. Damper now rises at speed (+0.2 over 15–35 m/s) and the aligning gain drops 0.5 → 0.35. Not yet checked in game.

- **Result** Aligning torque, first run (`telemetry-20261125-202713.csv`): the slip estimate was mostly the commanded angle (9–14° commanded vs 0.4–3° implied by yaw above 8 m/s), so the brush torque curve put its whole peak within about ±7° of wheel at center and the wheel oscillated at 1.7 Hz indefinitely after a release at speed. Version 2: torque = measured lateral acceleration ($`v_x r`$, full at 1 g) × brush pneumatic trail at the slip angle ($`\alpha_{sl}`$ widened to 40°) plus 25% mechanical; zero going straight. Not yet checked in game.

- **Update** Built aligning torque (task 08.1): front slip angle from the car's velocity, heading-derived yaw rate and the road-wheel angle (TurnX times the car's `maxWheelTurnDeg`, pushed by CET with `Dryverpunk_SetMaxWheelTurn`), through the brush curve $`x(1-x)^3`$ with $`\alpha_{sl}`$ = 10° plus a 25% mechanical-trail share, gain 0.5, faded in over 2–6 m/s, direct mode only. Goes through the output shaping and safety gate; the centering spring stays on. Overlay `aligning:` line, `ffb slip angle/aligning/yaw rate` CSV columns. Not yet checked in game.

- **Result** Base effects, third run (`telemetry-20261125-201805.csv`), hands-off releases at 14–21 m/s: the wheel returns to center in 0.3–0.5 s with one overshoot of about 15–25% and no sustained oscillation; it comes to rest 7–8° off center, where friction outweighs the spring.

- **Result** Base effects, second run (`telemetry-20261125-201356.csv`): with the speed fix the wheel recenters while driving, and the spring, damper and friction follow the speed schedule. The soft-lock wall was held at the G923's physical stop against full output. Oscillation when let go at speed still to judge.

- **Result** Base effects, first run (`telemetry-20261125-200837.csv`): parked weight, the soft-lock wall and the gate behaved and all effects pushed the right way, but there was no centering while driving. The plugin's speed was always 0: `GetCurrentSpeed` is a script method registered as `GetCurrentSpeed;`, so the short-name call failed. Fixed. The wall reaches full output but can still be pushed through, likely the G923's motor limit.

- **Update** Built centering, damping, friction and soft lock (tasks 08.2–08.4). The G923's own spring, damper and friction condition effects (`src/wheel.rs`), with strengths set each tick from the car's speed (`GetCurrentSpeed`, new in `vehicle_input.rs`): spring 0 parked rising to 0.35 by 8 m/s, friction 0.35 parked to 0.05, damper 0.25 to 0.12. Soft lock in the constant force past ±270° in direct mode, full force 10° past the edge, added after the gain. All behind the safety gate. Overlay `effects:` line and `ffb spring/damper/friction/soft lock` CSV columns. Not yet checked in game.

- **Update** Brush-model formulas for aligning torque (task 08.1), from the Lund report TFRT-7606 and arXiv 2006.16319 (the user's text extracts): one normalized slip $`x = \tan\alpha / \tan\alpha_{sl}`$, $`F_y \propto 3x - 3x^2 + x^3`$, $`M_z \propto x(1-x)^3`$ (our simplification, cross-checked against both papers), so the torque peaks at $`x = 1/4`$ with 58% of peak grip and is zero at the grip peak. Proposed to replace model v1's sine curve, one parameter $`\alpha_{sl}`$ per car.

- **Result** FFB safety gate passes (task 08.10, fourth check): the radial menu and the scanner close it while they slow time; a scanner that doesn't slow time leaves it open, as wanted. Every case on the checklist works except the untested passenger seat.

- **Result** FFB gate, third check: the hub menus now close it (`IsInMenu` from CET). The radial menu (hold Alt) and the scanner (Tab) slow time without pausing and left it open. Added a time dilation check (`GetActiveTimeDilation` below 0.95 closes the gate; `time` on the overlay). Not yet checked in game.

- **Result** FFB gate, second check: photo mode now closes it (`IsPhotoModeActive`), but the hub menus (map, progress, inventory) don't set `IsPausedState`, so they left it open; the pause menu still closes it through the watchdog. Added the `UI_System` blackboard's `IsInMenu`, read by CET and pushed to the plugin with `Dryverpunk_SetInMenu` (ignored after 500 ms without a push); the gate state is now `paused / menu / photo mode`. Not yet checked in game.

- **Update** Trimmed the CET windows. The status and telemetry windows are merged into one **Dryverpunk** config and debug window (plugin status, input mode, CSV, method dump, drive model, plots); the per-field value table is gone (dashboard values are in the export telemetry window, everything in the CSV). The plugin status drops the raw axes and buttons (still logged), the injected values and the inactive input path, and shows only the active path's hook and counters. The "Toggle Dryverpunk telemetry" binding is gone; "Toggle Dryverpunk status" is now "Toggle Dryverpunk window".

- **Result** FFB safety gate checked in game (task 08.10): driving, on foot, pause menu and loading (watchdog), alt-tab and the F8 kill switch work; photo mode and the hub menus (map, progress) don't stop the car's input update, so the push still applied there. Added a `paused / photo mode` gate state from `gameTimeSystem.IsPausedState` and `gamePhotoModeSystem.IsPhotoModeActive`, shown in the overlay; not yet checked in game.

- **Update** Built the FFB safety gate and output shaping (`plugin/src/ffb.rs`, tasks 08.10 and 08.9): zero force without the wheel, focus, driving, a car input update within 100 ms (the watchdog for pause, menus and loading, to be confirmed), or with the F8 kill switch on; 0.5 s fade-in; clamp with clipping count, 4% min force, slew limit, gain 0.8. The F10/F11 test push now goes through it, so it only works while driving. New native `Dryverpunk_Ffb(index)` and `ffb *` CSV columns. Not yet checked in game.

- **Update** Task 8 prior work for the core four (08.1–08.4): Wikipedia tire facts (aligning torque, pneumatic trail, slip angle, Magic Formula, relaxation length), OpenFFBoard (MIT) for endstop, spring, damper, friction and inertia, Microsoft's `DICONDITION`, and irFFB's wiki (no license, so docs only). LMUFFB is proprietary and excluded. Brush-model formulas are still missing. Credits updated.

- **Update** Docs math: GitHub-style ```` ```math ```` blocks and inline `` $`...`$ ``, rendered on the site with a pinned KaTeX (see [Wiki conventions](wiki-conventions.md#math)). The FFB model's formulas now use it.

- **Creation** [Task 8: Force feedback](tasks/08-ffb.md) with ten subtasks (`tasks/08-ffb/`): aligning torque, centering, damping and friction, soft lock, road and suspension feel, impacts, slip effects, engine and drivetrain, output shaping, and the safety gate. Each lists the feel, our inputs, a pass check, open questions and an empty prior-work table.

- **Update** The repo is on GitHub (private, `adam-huganir/dryverpunk`) with feature branches. Added GitHub Actions: CI (fmt, clippy, tests and a plugin build on pushes to `main` and on PRs; fmt is advisory for now) and a release workflow that runs only on `v*` tags and publishes the plugin and CET mod as a zip in game-folder layout, plus the PDB. Added the `task check`, `task fmt` and `task test` commands, and pre-commit hooks (hygiene, rustfmt on staged files, clippy). See [Development](development.md#ci-and-releases).

- **Update** Docs review for stale facts: risks, architecture, task index, tools, G923, NativeDB, FFB model and tasks 2–5 now reflect the task 4 outcome. Task 4 marks the CET override results as void (`SetFlat` inside `pcall` never wrote) and drops leftover toggle notes. The throttle and brake axes are confirmed; the clutch is still assumed. Tasks 3–5 set to `status: stable` per the conventions. The export window's `collision` channel now uses `GetCollisionForce()` (the blackboard flag is stuck true), and `damage_state` is dropped.

- **Update** Renamed the project from cyber-dryver to **Dryverpunk**: crates `dryverpunk` and `dryverpunk-plugin` (`dryverpunk_plugin.dll`), the game folders `red4ext/plugins/dryverpunk/` and CET `mods/dryverpunk/`, natives `Dryverpunk_*`, and the CET window and binding names. Earlier log entries keep the old names. CET key bindings must be set again under the new mod.

- **Update** Added the CET **export telemetry** window (`export_telemetry.lua`): dashboard and overlay channels with stable ids, a first draft of the Phase 6 packet. Added the plugin native `CyberDryver_Pedal(index)` for the wheel's raw pedals. Checked in game in three cars (one with a 54° full lock and six gears, so the startup steering changes also work beyond the Caliburn): "everything looks good" (user).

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

- **Result** Task 4, three-mode drive: **Option B (direct) works and is chosen.** The wheel registers from 0.05 (XInput: 0.125), and the front wheels react in 19–25 ms (XInput: 77–729 ms). The pedals are analog, and the unintended "off" run confirms the effect. The drive model's smoothing and speed lock still cut the road-wheel angle at speed (about 3% pass-through above 9.4 m/s for small inputs). The steering override now uses near-instant values, and the explorer shows a live `road wheel est`.
- **Update** Code review triage (`CLAUDE-REVIEW.md`). Kept: the forward-axis clamp, the denormal check in the offset sanity check, a focus gate for direct writes, and the injected values in the overlay. Reverted as too much for exploratory code: the exe-version gate, the session-long disable latch, the automatic Direct→XInput fallback and the 4% pedal deadzone. Their risks are listed in [task 4](tasks/04-xinput-steering-linearity.md).

- **Update** Built Option B (`plugin/src/vehicle_input.rs`). It detours `UpdateVehicleCameraInput` and writes TurnX, Accelerate, Decelerate and the forward axis for the player's vehicle only, with an offset sanity check. Direct mode is the default; XInput and off are selectable from the telemetry window. Not yet tested in game.

- **Update** The project is now MIT-licensed (`LICENSE`, plus `license` in both crates). Relicensing under the GPL stays an option if real GPL code is ever needed. [Credits](references/credits.md) and the conventions are updated.

- **Creation** [Credits and attribution](references/credits.md): every outside project, dataset and write-up used so far, with what was taken, where, and its license. Added a repo convention to credit sources in the same change and not to copy GPL code. Immersive Driving is GPL-3.0, so only its facts (hook hash, offsets) are used. This repo has no license yet.

- **Update** Option B located: Immersive Driving (ArthurHub) hooks `vehicle::BaseObject::UpdateVehicleCameraInput` (hash `501486464`) and writes TurnX at `+0x278` on game 2.5. Both the offsets and the hash check out on this install. Added it and the natpoh Moza wheel mod to [Mods](references/mods.md).

- **Result** Task 4 A/B: the test car's drive model limits steering input to 0.1–1 per second and cuts lock to 59% above 14.4 m/s and 35% above 38.9 m/s. The steering override made the yaw response faster (half-rise 691 to 388 ms), but small wheel inputs (≤0.1–0.14) still don't steer. Hand driving can't separate the deadzone from the slow input rate.

- **Update** Added a steering override toggle to the telemetry window. It raises the current car's `turnUpdate*` and `wheelTurnMax*` drive-model flats to pass-through values, restores them on toggle-off, and labels CSV rows with `steering override`. It's for the task 4 A/B test.

- **Result** Task 4, second wheel drive: deadzone compensation works (steering registers from about 0.15 of wheel, and the front wheels react in about 100 ms), but the yaw response is still weak and lags 250–370 ms. Task 5: the blackboard suspension forces and `MeanSlipRatio` stay 0 on cars, so there's no ready-made lateral force. `wheel slip >=` tracks driven-wheel spin.

- **Result** Task 4, first wheel drive: injection works (analog throttle and brake reach the game), but steering was unresponsive. The causes measured: the game's 0.24 stick deadzone (about ±108° of wheel), full stick only at ±450°, about 300 ms of game-side smoothing, and steering gain falling with speed. The plugin now maps ±270° to full stick and compensates for the deadzone.

- **Creation** [NativeDB vehicle findings](references/nativedb.md): blackboard physics outputs (`SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio` and more), the TweakDB steering pipeline flats (`maxWheelTurnDeg`, `turnUpdate*`, `wheelTurnMax*PerSecond`), and per-wheel persistent state. The telemetry explorer now reads the new blackboard entries and shows the steering parameters.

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

- **Update** Started the RED4ext plugin (`plugin/`, red4ext-rs v0.11.2, Rust 1.95.0). It logs the per-tick rate and runs the task 3 wheel test in the game. Added the [Development](development.md) page.

- **Result** Task 3, outside the game: the probe reads all G923 inputs and plays constant force correctly.

- **Update** Task 3 started: added the DirectInput8 device layer (`src/wheel.rs`) and `task probe`. The G923 enumerates as `046D:C26E` with force feedback.

- **Update** Renamed the Phase 0 "spikes" to "tasks": `spikes/` is now `tasks/`, with page type `Task` and the `task_result` key. Older entries below still say "spike".
- **Result** Task 1 passed: the VR Port works on game 2.5, so the project now targets 2.5 instead of 2.31. Task 2 decided: Rust with red4ext-rs.

- **Deprecation** Deleted `cp2077-wheel-ffb-plan.md` from the repo root. This wiki is now the source of truth for the plan.

- **Update** Added `scripts/okf_site.py`, which builds the wiki as a static site with Kiso 0.2.7. Documented it in [Wiki conventions](wiki-conventions.md#building-the-site).

- **Initialization** Set up `docs/` as an OKF v0.3 bundle. Split `cp2077-wheel-ffb-plan.md` into concept pages: overview, architecture, risks, G923 hardware notes, the FFB model, safety rules, one page per Phase 0 spike, and the reference lists.
