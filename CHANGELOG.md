# Changelog

Release highlights for Dryverpunk. The `.github/workflows/release.yaml` workflow reads the matching version section here (via `scripts/release_notes.py`) to build the GitHub release title, body, and Nexus Mods changelog.

## v0.19.0-alpha.0 — Feel everything at once (2027-01-02)

- **All vibrations play together.** Before, only the strongest one played, the road went quiet during a slide, and a crash silenced the rest. Now the road, the engine, slides, bumps and hits mix into one force, and when the motor runs out, steering always keeps its share. The three strongest vibrations play in full and the others stay in the background, so it doesn't turn to mud.
- **Every effect is tuned again** to fit together. Slides, wheelspin, the road and the engine feel sharper, crashes and landings hit harder, and gear shifts are softer. Small bumps in the road no longer thump.
- **Breaking: Master gain scales everything**, also the soft lock and the wheel's own spring, damper and friction. At the default 0.8 the soft lock is 20% weaker than before; raise **Master gain** if you want it back.
- **The soft lock stays hard** whatever else plays.
- **Breaking: the rev limiter shudder is gone**, with its switch. The engine buzz already rises all the way to the limiter.
- **Warning for strong wheels:** hold the wheel with your thumbs outside the rim. None of this has been tried on a direct-drive wheel: start with a low **Master gain**.
- **Breaking: PRND starts in N again** when you get into a standing car, one step from D. The parking brake is on, and lets go as you press the gas in D or R. Autodrive still parks in P.
- **For bug reports:** the mark input flashes its number on screen, to find the moment in a video. Recordings show how strongly each vibration played.
- Tuned on a G923, game 2.51. Not driven on motorcycles, on other wheels or in VR.

## v0.18.0-alpha.0 — Take over from autodrive, and park where it stops (2026-12-31)

- **Take over from autodrive** with the gas, the brake or the handbrake, as on a gamepad. Before, the game didn't notice the wheel's pedals. Let go of a pedal that was already down first. Steering doesn't switch it off.
- **Autodrive parks the car** where it arrives, so it no longer rolls away: PRND goes to P, the manual gearbox to neutral with the parking brake on. The gas, brake or handbrake while it is still braking gives you the car at once, without parking.
- **Breaking: a standing car is parked when you get in.** PRND starts in P instead of N, so shift to D first (move the H-shifter's lever even if it is already in a gear). With the manual gearbox or the game's automatic the parking brake is on, and lets go as you pull away. Turn off **Parking brake** to start without it; PRND still starts in P. All of this needs a wheel connected, and works on motorcycles too.
- **Fixed: fighting the game's own braking.** Where the game stops the car itself, such as at the Dogtown border or a drop-off, the wheel's pedals and the PRND creep no longer push against it.
- **Fixed: PRND** no longer shifts into the opposite gear when you brake to a stop, goes to neutral in N at any speed, and doesn't creep with the engine off.
- **Enable Dryverpunk off now leaves the game and the wheel alone.** Before, the steering changes to every car, **Air drag from the car's size** and **Game's uphill assist** off still counted, and the wheel was still opened and lost its own centering. Restart the game after changing the switch: the changes to the cars are made at game start.
- **Other mods:** started with Dryverpunk off, it no longer hooks into the game's code, so it's easier to tell whether it gets in another mod's way. With the debug tools on it keeps one hook, for recordings.
- **Recording the game without Dryverpunk:** `.drvp` recordings work with it off, for comparing how a car drives by itself. You drive with the keyboard or a gamepad then.
- **Mod Settings** marks the two settings that only fully apply after restarting the game with "(Restart Needed)": **Enable Dryverpunk** and **Game's uphill assist**.
- Driven on a G923, game 2.51, with PRND and the manual gearbox. Not driven on motorcycles, on other wheels, in VR or on game 2.50.

## v0.17.0-alpha.0 — Crashes, curbs and flat tires you can feel (2026-12-31)

- **Vibrations play properly:** the G923 starts a vibration over whenever it changes, so any that kept changing barely shook the wheel and could pull it to one side. Dryverpunk now works them out itself and sends them as force. Expect every vibration to feel different, and most of them stronger.
- **Crashes** rattle and thump, harder the faster you hit. **Master gain** makes them softer or stronger, and landings too. Hits count on the car's roof or side too. A long fall lands harder than a short one.
- **Warning for strong wheels:** hold the wheel with your thumbs outside the rim. Crashes haven't been tried on a direct-drive wheel: start with a low **Master gain**, or turn off **Impact jolt** and **Thump (hits, landings, bumps)** (Dryverpunk: Advanced, Force feedback effects).
- **New: bumps.** Curbs, potholes and joints thump by how hard they hit the suspension, from any wheel. Curbs at walking pace can still be faint.
- **New: flat tires** wobble the wheel once per turn, and a flat front one pulls to its side, more with speed and under the brake. Not on motorcycles.
- **New: brake buzz** when the front tires get close to their grip limit under the brake. Not on motorcycles.
- **Wheelspin** follows how fast the wheels really spin, on any wheel that is on the ground.
- **Road texture** rises in pitch with speed, and dirt, grass and sand are stronger.
- The brake buzz and the flat tire each have a switch with the other effects on Dryverpunk: Advanced.
- **For bug reports:** recordings have the force with the vibrations (`sent`) next to the steering force.
- Most of these effects are based on javah88-dev's work ([#104](https://github.com/adam-huganir/dryverpunk/pull/104), [#110](https://github.com/adam-huganir/dryverpunk/pull/110)).
- Driven on a G923, game 2.51. Not driven on other wheels, in VR or on game 2.50.

## v0.16.0-alpha.0 — A force feedback switch you can see, and free + and − buttons (2026-12-30)

- **Pause shows what it does:** pressing it, or the button you bind to **Force feedback on/off**, shows a message each time and is logged. If the force is off, turning **Enable force feedback** off and on always brings it back. Before, it could stay off while the setting said on, for example after you unbound the button.
- **Pause works in any window** while the game runs, so also in VR when the desktop window isn't in front.
- **Breaking, + and − on the G923 and G29:** they no longer switch force feedback and the manual gearbox, which was easy to do by accident. By default they are the gamepad's RB and LB: next and previous tab in menus, radio and aim in the car. To get the switches back, bind **Force feedback on/off** and **Manual gearbox on/off** (Mod Settings, Dryverpunk, Controls).
- **Binding a wheel button** to cruise control, one of the on/off switches, Record or Mark takes it off the gamepad while you drive, so + as **Cruise faster** doesn't turn on the radio too.
- **Delete unsets a bind:** click the row, press Delete, then Apply. A middle click still puts back the default.
- These are based on javah88-dev's work ([#103](https://github.com/adam-huganir/dryverpunk/pull/103)).
- Driven on a G923 with an H-shifter, game 2.51. Not driven on other wheels, in VR or on game 2.50.

## v0.15.0-alpha.0 — Cruise control, and hills without the game's help (2026-12-30)

- **New: cruise control.** Bind **Cruise control** (Mod Settings, Dryverpunk, Controls; not bound by default). Hold it for half a second to hold your speed, from 30 km/h (19 mph); tap it to switch off, and again to go back to that speed. **Cruise faster** and **Cruise slower** change it by 1, or by 5 every half second while held, up to the car's top speed. It works with the manual gearbox and the automatic.
  - It only uses the throttle, so the car can run faster than the set speed downhill. You can always press the throttle to go faster.
  - The brake, clutch, handbrake, neutral, a stall or a crash switches it off, and a message says why. Another car starts without a set speed.
  - The HUD shows the set speed under the gear (`SET 50`), in the unit of the game's speedometer. It is the car's true speed, which is lower than what the game's dash shows.
- **New: Game's uphill assist** (Mod Settings, Dryverpunk, Car physics; on). The game pushes cars up slopes of up to 20 degrees, against about 40% of the slope's pull. Turn it off and hills slow the car as in real life. It counts for traffic too. Restart the game after changing it.
- **For bug reports:** the plugin log says when your car uses Authentic Shift's data, and recordings have cruise control's set speed and throttle.
- Cruise control and the uphill assist are based on javah88-dev's work ([#102](https://github.com/adam-huganir/dryverpunk/pull/102)).
- Driven on a G923 with an H-shifter, game 2.51, with PRND and the manual gearbox. Not driven on other wheels, on game 2.50 or with the game's own automatic.

## v0.14.0-alpha.0 — Real gear ratios and a rewritten gearbox (2026-12-29)

The manual gearbox and the PRND automatic are rewritten. Most of it drives as before; what is different is below.

- **Breaking, real gear ratios:** with the manual gearbox on, engine speed and road speed go together in every gear of your car, as in a real one: half the speed is half the revs. The game's own gears don't work that way, so the revs in a gear are different from before. Each gear keeps its top speed. NPC cars aren't changed, and with the manual gearbox off neither is yours.
- **Breaking, stalling:** every gear stalls when its engine speed drops to idle, with or without **Strict clutch**. Before, it was a share of the gear's minimum speed, so some gears stalled well over idle. **Stall: highest share of the gear's minimum speed** (Dryverpunk: Advanced) is gone.
- **Pulling away in 2nd:** works if you give it enough revs as the clutch comes up, and takes fewer the faster the car already rolls. From 3rd up it stalls.
- **Strict clutch** is only for the H-shifter now. The paddles always work like a dual-clutch gearbox: they never stall and keep every assist.
- **Breaking:** **Game's own gear change (experimental)** is gone.
- **Paddles:** a downshift that is too fast for the gear is refused, and you pull again once the car is slower. Before, it waited and went in by itself.
- **Engine start:** an engine you switched off only starts with the start input, whatever the throttle settings. With **Clutch slip**, the starter needs the clutch pressed all the way or neutral.
- **PRND:** the handbrake stops the creep.
- **HUD:** shows when the engine is stalling, off or starting, when a gear is refused and why (clutch, speed or rolling the other way), and when **Strict clutch** is on.
- **New: 7-gear H-shifters.** **H-shifter forward gears** (Dryverpunk: Advanced, Custom wheel overrides) set to 7 makes the button after 6th 7th gear. Not tried with a real one: if you have one, please tell us how it goes.
- **Your settings follow updates:** a setting that is renamed or moves to the other page keeps your value, and ones that are gone are removed from Mod Settings' file. The file is backed up next to it first (`red4ext/plugins/mod_settings/user.ini.dryverpunk.*.bak`). This starts with settings from 0.13.1.
- **Not experimental any more:** **Clutch slip**, **Clutch pulls the engine up**, and the **Rev lights**, now labeled "Logitech only". All but **Clutch pulls the engine up** are still off by default.
- **Air drag from the car's size (experimental)** is on the main page now, under Car physics, still off by default. It was about 10% too strong, so cars are a little faster with it.
- **Breaking, for bug reports:** `.drvp` recordings have a new layout, and record what the game's engine does and the speed on the dash. The decoder in this version doesn't read older ones.
- Driven on a G923 with an H-shifter and a PXN handbrake, game 2.51. Not driven on other wheels or on game 2.50.

## v0.13.1-alpha.0 — Smoother driving, and a wheel connection fix (2026-12-27)

- **Smoother driving:** Dryverpunk no longer slows the game down above about 20 mph. It took about 15 ms of every game tick there and now takes about 0.3 ms (measured with a G923 on game 2.51). Versions back to at least 0.11 had this.
- **Wheel and handbrake:** with a USB handbrake or another bound controller plugged in, the wheel or the handbrake could fail to connect at game start, with nothing in the log. They now connect one after the other.
- **Handbrake lever:** pulling a USB handbrake lever on foot no longer makes V jump, and in menus it no longer presses A.
- **redscript 1.0:** the HUD scripts use its syntax, so redscript 1.0 no longer has to convert them. They still compile with 0.5.32.
- Driven on a G923 with a PXN handbrake, game 2.51, with the automatic (PRND). Not driven with the manual gearbox, and the handbrake lever change is not checked in game yet.

## v0.13.0-alpha.0 — An ignition and a parking brake (2026-12-20)

- **Breaking, manual gearbox:** the throttle no longer starts a stalled engine when a start input is bound (**Engine start**, or the game's own **Engine on/off** bind). Start it with that input, with the clutch in or in neutral, or push start it. The new **Throttle starts a stalled engine** switch (Mod Settings, Dryverpunk, Transmission; off) brings the throttle start back. With no start input bound at all, the throttle still starts it.
- **Ignition:** the **Engine start** input now switches the engine off too: hold it for 0.7 seconds with the engine running. A press starts it again; a switched-off engine doesn't push start. The game's **Engine on/off** bind does the same, and the two on one button act as one.
- **Parking brake:** hold the handbrake for a second at a standstill and it latches, like a car's electric parking brake, so the car stays put when you let go. It lets go when you pull away (in gear, clutch up, on the throttle), or on the next handbrake press. While moving, the handbrake only holds while pressed. The **Parking brake** switch (Mod Settings, Dryverpunk, Transmission; on) turns it off.
- **Automatic clutch (without Strict clutch):** after braking below the selected gear's stall speed, the clutch stays open when you let go of the brake, until you press the throttle. Before, a high gear came back in at low speed and stalled the engine.
- **Status text:** an engine that is off says "press the start button" when the throttle doesn't start it.
- Driven on a G29 with the Driving Force Shifter, game 2.50. Not driven on a G923.

## v0.12.0-alpha.0 — A real stall, rolling resistance and air drag (2026-12-19)

- **Breaking, manual gearbox:** a stall now keeps the engine off until you start it again. Before, it ended as soon as the gear came out, so shifting down or pressing the clutch was enough. Without **Strict clutch**, press the throttle (from 1.5 seconds after the stall, so you feel it): the starter turns for a moment and the engine runs. With the H-shifter in a gear, only one that pulls at your speed starts it (4th not from a stop, but at 40 mph, as do 3rd, 2nd and 1st), and it starts in that gear; in neutral or on the paddles the gearbox picks the gear for your speed. With **Strict clutch**, 1st or R let in with the clutch up while the car can't move (against a wall) stalls after a moment, whatever the throttle. To start, press the clutch (or go to neutral) and press **Engine start** (the dial press on the G29 and G923). Rolling in gear at 10 mph or more, letting the clutch pedal up starts it too, as a push start. While the stall shudder plays (one second, half a second with **Strict clutch**), pressing the clutch or going to neutral saves the engine, so it keeps running. While stalled the throttle does nothing, and the game's own engine is turned off too. Known issue: a stalled car that has come to a stop stays put, even in neutral, until you start it again.
- **Breaking, G29 and G923:** the dial press (the G923's red accept button) is now **Engine start**, and the handbrake moves to A (Cross on the G29), the game's own handbrake button. A rebound **Handbrake** or **Engine start** row keeps your choice.
- **PXN handbrake:** a PXN handbrake lever (PXN-HB) works as the handbrake with nothing to set: plugged in at game start, it comes on a little under half way. Binding **Handbrake lever** still wins.
- **Autodrive** is now read from the car itself, so the manual gearbox, PRND and the wheel's self-steering switch over to autodrive even when the HUD scripts don't load (an out-of-date redscript). Before, the gearbox stayed on and could stall the car under autodrive.
- **New bind:** **Engine start** (Mod Settings, Dryverpunk, Controls), the wheel profile's button by default (the dial press on the G29 and G923). With it unset, or on a wheel whose profile has none, pressing the throttle past half starts the engine with **Strict clutch** (without it, any throttle does). While the engine is stalled, the game's own **Engine on/off** bind (Vehicle) starts it too, instead of switching the game's engine on by itself.
- **Manual gearbox:** an H-shifter gear the car rolls against now stalls the engine (1st while rolling backward, or R while rolling forward, over 1 m/s), instead of the car being pulled the other way. The paddles work like a dual-clutch gearbox and never stall: a gear too slow for the speed shifts down by itself (an upshift too high for the speed doesn't go in), and braking to a stop opens the clutch, with **Strict clutch** too. With **Strict clutch**, moving the H-shifter into a gear without the clutch stalls the engine too (the paddles still don't need it). A gear always goes in without the clutch if the engine's revs already fit it, within 5%, with or without **Strict clutch**.
- **Force feedback:** the stall shudder is now a slow sawtooth (stronger, 5 Hz) that plays for a second as the engine stalls (half a second with **Strict clutch**), instead of for as long as the stall lasted, and the starter has its own lighter, faster sawtooth while it cranks. The **Stall shudder** switch is now **Stall shudder and starter** and covers both. The rev limiter shudder is a sawtooth too. Every vibration now starts with a pull to the same side instead of wherever its wave happened to be.
- **For bug reports:** `.drvp` recordings and the plugin log show the engine's state (running, stalling, off, cranking) and what stalled it, now also a gear rolled against (`wrong_way`) or a shift without the clutch (`no_clutch`).
- **Stalled in gear with the clutch up**, the car is held once it's nearly stopped, as a dead engine holds a real car: on a 2% hill it crept back before. Neutral or the clutch lets it roll.
- **The G29 profile is verified** ([#31](https://github.com/adam-huganir/dryverpunk/issues/31)): a G29 with the Driving Force Shifter was driven on it throughout this release and the last ones, so it no longer says "(unverified)". The G923 PlayStation edition shares the profile and is still untested.
- **Coasting in a tall gear** with clutch slip on, the engine lugs on below idle and dies near half idle, as it already did with the throttle pressed. Before, a road speed cut it at idle.
- **Reverse while rolling forward:** the H-shifter's reverse is refused above walking pace, and stays out until you press the clutch again. Before, it went in at any speed and drove the car backward. The paddles and the PRND selector follow the same rule, so they now also go into R while the car rolls backward, at any speed.
- **Rolling resistance:** a car rolling free in neutral or with the clutch in is slowed by its tires, as a real one is, so it stays put on a nearly level road and rolls off a steeper one. Before, nothing but the air slowed it, and it rolled off by itself on a slope under 1%.
- **Air drag from the car's size (experimental, off by default):** the game's air drag is a balance value, about six times a real sports car's and lower for a van than for a supercar. With **Air drag from the car's size** (Dryverpunk: Advanced) on, the car you drive gets the drag of a body its width and height, and rolling resistance in gear too: it coasts much further and is faster at speed.

## v0.11.0-alpha.0 — Game 2.51 and clutch slip (2026-12-17)

- **Game 2.51:** one Dryverpunk for 2.50 and 2.51; it picks the game's version by itself. On 2.51 use RED4ext 1.32.0 or newer. Driven on 2.51 with a G923.
- **Safer on other game versions:** on a game version Dryverpunk doesn't know, it leaves the car alone (no steering, pedals or gearbox writes) and says so in the plugin log and the CET overlay, instead of writing memory that may have moved.
- **Linear steering lock** (the front wheels keep their full lock at every speed) finds the game's code on 2.51 as well as 2.50.
- **Read from the car itself:** the engine speed, the gears and the full steering lock are read straight from the game's car instead of through the CET scripts.
- **Road texture** for every surface in the game (84 of them), not only the common ones.
- **A car with its rear wheels in the air** is no longer taken for a motorcycle.
- **Manual gearbox holds the automatic** for as long as it's on, for your car only: alt-tab or a wheel dropout no longer lets the game shift under you, and NPC cars still shift. With manual off, the HUD and rev lights no longer flash N during the automatic's shifts.
- **Autodrive:** the manual gearbox and PRND step aside while autodrive drives, and pick the gear up again when it stops.
- **Too fast for a gear:** with the over-rev guard off, a gear is refused when it would turn the engine past its maximum, worked out from the car's own gear data. Before, 1st could still go in well past its limiter.
- **A refused gear stays out:** on the H-shifter it no longer goes in by itself as the car slows. Press the clutch again to take it. Until then the wheel grinds if you let the clutch up on it, and the HUD shows N.
- **Paddles:** holding the down paddle while the car slows gives one downshift, not several. With the clutch pressed, the down paddle takes 1st to N at any speed.
- **Gear-change sound:** with the manual gearbox the car plays its own gear-change sound, as it does in automatic.
- **Stalling:** without strict clutch a gear stalls where the engine would drop near idle, not at half the gear's minimum speed, and not while the driven wheels are spinning.
- **Rolling:** in neutral or with the clutch in, the car rolls on and down a slope instead of being braked by the game (**Roll freely out of gear** in Dryverpunk: Advanced). The throttle revs the engine while the car rolls back, instead of stopping the car.
- **Hill start assist (off by default):** stopped uphill with the clutch in, the car stays put for 2 seconds after you let go of the brake, or until the clutch pulls.
- **Clutch slip (experimental, off by default):** the clutch pedal slips around its bite point, so you can pull away on it, hold it half in, or kick it. A tall gear well under its speed lugs instead of stalling.
- **CET debug window:** a Gearbox settings section changes the manual gearbox's settings for the session, for testing without Mod Settings.
- **Breaking:** **Stall: highest share of the gear's minimum speed** (Dryverpunk: Advanced) changed meaning: a saved value is kept, now as the most a gear may stall at instead of where it stalls. Check it if you changed it.
- **For bug reports:** `.drvp` recordings also record the clutch, stalls and the throttle rolling back, and gears as labels (N, R, 1…). Older tools that read the gear numbers need updating.

## v0.10.0-alpha.0 — PRND automatic (2026-12-14)

- **New: PRND automatic** (Mod Settings, Dryverpunk, Transmission), on by default. With the manual gearbox off, you pick P, R, N or D and the game's automatic shifts the forward gears.
- **No more reversing at a stop:** in D, holding the brake at a stop no longer puts the car in reverse.
- **Creep:** with the brake released, D and R creep at walking pace like a real automatic. **PRND creep** (Dryverpunk: Advanced) sets how strongly, or turns it off.
- **R** drives backward on the throttle. **N** coasts. **P** holds the car with the handbrake.
- **Selecting a position:** the paddles (or a sequential shifter) step P, R, N, D; up goes toward D. On the H-shifter, the R gate is R, neutral is N and any other gate is D. **Shift with** picks which of them you use. You can only go into R or P near a stop.
- **HUD:** the HUD shows the letter.
- **Shift with** is now always on the settings page, since it serves both modes. With PRND on, the paddles select P/R/N/D instead of acting as the pad's RB (radio) and LB; set **Shift with** to H-shifter to get them back, or turn PRND off.

## v0.9.0-alpha.0 — Manual gearbox: downshifts that don't drag the wheels (2026-12-14)

- **Downshifts:** with **Rev matching** on, a short throttle blip brings the engine up toward the new gear's speed as the gear comes in, from neutral or straight from a higher gear with the paddles. A downshift off the throttle no longer drags or locks the driven wheels.
- **Clutch pedal:** the gear goes in the moment the pedal comes up, with no wait and no blip, so a difference in engine speed is felt as a tug, as in a real car. With the pedal down the engine idles unless you rev it.
- **Strict clutch** now also turns off rev matching's clutch assists: no throttle lift between gears, no blip or wait coming out of neutral, and the engine is yours with the clutch down. Paddle downshifts keep their blip.
- **Each car's own gears:** the engine speed a gear needs is worked out from that car's gear data (each gear's speed and engine-speed range), so it holds for every car, modded ones included, with nothing tuned per car.
- **Braking:** the automatic clutch stays open through a hard stop until the brake is released, so the gear no longer flickers in and out when the pedal hovers. With the throttle held, a hard brake no longer takes the gear out. After the stop the gear waits for the engine to fall to its speed, so the car isn't pushed forward.
- **Over-rev ceiling:** even with the over-rev guard off, a gear no longer goes in above 1.5 times its top speed (1st at motorway speed could throw the car).
- **Leaving reverse:** the up paddle takes the car out of reverse at any speed, and gives 1st only once the car has almost stopped rolling backward.
- **Known problem:** on motorcycles, downshifts can still lock the rear wheel.
- **For bug reports:** the plugin log has each car's gear table (`gear table:`).

## v0.8.0-alpha.0 — Tap, hold and double tap binds, and more car controls (2026-12-13)

- **New: tap, hold, double tap and a modifier.** One button can now do several things. While a bind row listens, a short press binds it as before, holding it binds a hold action, two quick taps bind a double tap, and holding the **Modifier** (Controls) first binds a second layer (click Apply after setting the modifier). A button with only one action still acts the moment it's pressed, so B held to exit the car keeps working. **Hold time** and **Double-tap window** are settings (Controls). Your binds carry over.
- **Double taps work like a keyboard's tap dance:** a single tap on a button that also has a double tap waits a quarter second, unless you press another bound button first; held down, it stays on until you let go. Pedals and the H-shifter never cut the wait short.
- **New car controls** (Vehicle group, unbound): radio volume up and down, Crystal Coat (the picker, and paint on/off), headlight flash, the driver's door and all doors, the driver's window and all windows, hood, trunk, spoiler, crystal dome, police lights and siren. Each does nothing on a car without that part.
- **Blinkers cancel themselves:** a blinker turned on by its bind goes off once the wheel has turned that way and come back, like a real car. The angles are settings (Vehicle), and it can be turned off.
- **With Enhanced Vehicle System:** leave Engine on/off and the door binds unset; EVS has its own.

## v0.7.1-alpha.0 — Force feedback for direct-drive wheels (2026-12-12)

- **Direct-drive wheels (Moza and others):** no more notch at center. The small extra push that gets a Logitech wheel's gears past their weak spot near center now applies on Logitech wheels only. The high-speed centering also builds up more gradually over the first turn of the wheel.
- **New setting:** **Parking weight** (Dryverpunk: Advanced, Force feedback tuning, 1 by default): makes the steering heavier or lighter while stopped and at walking pace. Up to 3 times as heavy; driving speeds are unchanged.
- **Softer stop at full lock:** the wall at the end of the steering range now soaks up the wheel's speed, so it no longer snaps or throws the wheel back. On direct-drive wheels it also builds up over 20 degrees instead of 10. Logitech wheels keep the firm 10 degrees.
- **New setting:** **Soft-lock wall strength** (Force feedback tuning, 1 by default): turn it down if the wall at full lock is too strong for your wheel.
- **Breaking:** **Minimum force** moved to Dryverpunk: Advanced, Custom wheel overrides, and only applies while the new **Custom minimum force** switch is on. Off, your wheel's profile decides: 0.04 on Logitech wheels, 0 on others. A value you set before isn't carried over.
- **Moza players:** if the wheel pulls into turns instead of back to center, turn on **Invert force direction** (Custom wheel overrides) and please tell us on GitHub or Nexus whether that fixes it.

## v0.7.0-alpha.0 — Every control is a bind, car controls and a USB sequential shifter (2026-12-11)

- **Breaking, set your controls again:** every control is now a bind. On the Mod Settings pages, click a row and press the input: a wheel button, a button or D-pad direction on any game controller, a key, or for pedals and the steering the axis you move. The old key rows, button and axis numbers, pedal invert switches, separate pedal and handbrake VID/PID settings are gone, and your old values for them aren't carried over. With the defaults ("Profile") a G923 works as before. Middle click a row to put its default back.
- **Any controller:** separate pedals, a handbrake lever, an H-shifter or a button box on its own USB port just work once a bind names them; no VID/PID to look up.
- **New: USB sequential shifter** (Controls: Sequential shifter up / down). It shifts like the paddles, which keep working.
- **New: car controls** (Dryverpunk, Vehicle group, unbound): engine on/off, horn, headlights, high beams, left and right blinkers, hazard lights, interior and utility light, radio on/off and next station. Blinkers, hazards and the interior and utility lights are new: the game has no control for them.
- **Game actions:** the wheel buttons the game uses (A, B, X, Y, D-pad, ...) are bind rows too, so each can move to another button or a key, or be turned off. If you bind a car control to a wheel button, unset that button's Game actions row so it doesn't do both.
- **New: HUD on/off and Strict clutch on/off** bind rows (Controls).
- **Dial clicks count:** a quick turn of the G923's dial is never missed, so it can be bound to anything.
- **Pause** stays the fixed force feedback kill key.

## v0.6.0-alpha.0 — H-shifter handbrake gate and debug recordings in one file (2026-12-11)

- **New setting:** **H-shifter handbrake gate** (Mod Settings, Dryverpunk, Transmission), unset by default: use the H-shifter as a handbrake lever. Click the row, move the lever into the gate you want, and Apply. That gate pulls the handbrake, neutral or any other gate releases it, and the paddles shift gears whatever **Shift with** says. Middle click on the row unsets it. It works only while driving and out of menus. Tried in game.
- **Settings page:** the UDP telemetry group is now called **Telemetry/Data Out (Forza)**, so it's easier to find. Your settings are kept.
- **Breaking, for bug reports:** the debug recording (`telemetry-<unix>.drvp`) has a new format, `.drvp` v3. Older `.drvp` files no longer decode, and the CET telemetry CSV and the device trace CSV are gone: everything they held is in the one recording. It is several times smaller and holds much more: every force feedback value, each update sent to the wheel, the car physics, the CET mod's readings, Dryverpunk's log lines, settings changed during the drive and its hotkeys.
- **Record key (F6, Debug tools):** now records a `.drvp` of the drive you're in, even with **Record telemetry binary per drive** off.
- **Recordings for the FFB video overlay:** each vibration's requested and played strength, frequency and wave shape, and the force before clipping.
- **More in recordings:** the manual gearbox's decisions, everything the force feedback model worked from, and timing for the game and the wheel's updates, so stutters and gearbox problems can be traced.
- **Finding the recording:** the Dryverpunk debug window (CET overlay) shows the last recording, with **Show in folder** and **Make bug report zip**, which puts the recording and the plugin log in one zip ready to drag into a GitHub issue.
- **New setting:** **Mark** (Dryverpunk: Advanced, Debug, unbound): adds a marker to the recording, for example where the problem happens.
- **For video makers:** `task overlay` (in the repo, not the mod download) renders a force feedback overlay for gameplay videos from a recording: a wheel dial with the forces and vibrations, and an 8-second chart. It writes a ProRes 4444 movie with alpha for a video editor, the dial and the chart as one panel or two movies, or burns the panel onto footage; the Mark key lines the recording up with the video. It needs ffmpeg.

## v0.5.3-alpha.0 — Wheel data at speed, grip from the tires, a steering lock switch and a smoother manual gearbox (2026-12-10)

- **Fixed:** the tire model, grip and road bumps lost their wheel data at speed on cars with a lot of downforce, and fell back to their no-data paths. The read was rejected when the four wheel loads summed to more than 1.1 times the car's weight, which downforce passes from about 65 km/h on some cars. It now checks each wheel's load on its own instead, which accepts every reading recorded so far (up to 144 km/h, and landings from up to 45 m/s). Unit tested; not yet driven in game.
- **Steering weight from the tires:** the wheel now goes light when the front tires themselves start to slide, read from each car's own wheel data, instead of at one fixed cornering force for every car. So each car reaches its limit where its tires do. Two new settings under Dryverpunk: Advanced, Force feedback tuning set the slip angle where the weight starts to fall (12 degrees) and where it is lightest (22 degrees). When the wheel data can't be read the steering keeps its full weight.
- **New setting:** **Full steering lock at speed** (Mod Settings, Dryverpunk: Advanced, Steering & gearbox tuning), on by default as before. Turn it off to get the game's own steering curve back, which cuts the steering lock as speed rises. Try off if the game crashes a few seconds into hard acceleration: on one PC with other vehicle physics mods, the crash came only with it on.
- **Smoother manual shifts:** paddle shifts go straight from gear to gear with no neutral gap, the engine speed is matched to the new gear (**Rev matching**, on), and switching the manual gearbox on while driving keeps the current gear.
- **H-shifter without the clutch:** the throttle lifts for a moment between gears (at most half a second), so the engine no longer revs up in neutral and spins the wheels as the next gear goes in.
- **Over-rev guard** (optional, off): with it on, a gear that would put the engine far past its limit doesn't go in; a paddle downshift waits and the H-shifter's gear stays out.
- **Paddles in menus:** with the manual gearbox on, the paddles are the pad's bumpers again in menus and photo mode, and don't shift there. They still shift in slow motion.
- **H-shifter:** 7th gear no longer misses after brushing another gear on the way, and the clutch pedal no longer flickers in and out at the bite point. Getting into a car, the gear starts in neutral whichever gate the lever was left in, until you move it.
- **New optional settings** (Dryverpunk: Advanced, Steering & gearbox tuning), all off by default: **H-shifter needs the clutch**, **Refuse gears that would over-rev** and **Free revving with the clutch in** (experimental: with a gear selected and the clutch pedal in, the engine follows the throttle).
- **Motorcycles** shift with the paddles only, whatever **Shift with** is set to.

## v0.5.2-alpha.0 — Simpler CET window (2026-12-07)

- **Simpler CET window:** the Dryverpunk window in the CET overlay now shows only what a player needs, in plain words: the wheel, whether force feedback is on (or why it's paused), the steering range and the gearbox. The developer tools and raw status moved to a separate **Dryverpunk debug** window, shown with **Debug** on (Mod Settings, Dryverpunk: Advanced).

## v0.5.1-alpha.0 — Curbs and slow hits (2026-12-05)

- **Fixed:** curbs taken at walking pace and slow hits (a pole at about 5 km/h) gave no force feedback (#40). The road texture now fades in from 0.3 m/s instead of 2 m/s and reads the rear wheels too, and any hit gives at least a light thump. Light touches the game reports as collisions (`GetCollisionForce`) now give a light thump too, and a nudge toward a side hit.
- **For developers:** Merging a version-bump PR now tags and releases it (the Release workflow runs on `main`); pull requests that change shipped files must carry a new version and pass the release checks (CI job `version`), and `task release` checks or tags by hand as a fallback. `task probe:slots` lists the wheel's effect types and plays periodic shapes on the bench. Release pages get a facts table (game, wheels, requirements, download SHA-256), grouped commits and the issues closed, and each release is marked Latest.

## v0.5.0-alpha.0 — More wheels (2026-12-05)

- **Moza wheel bases are found:** a Moza base without a matching profile was never opened, because it doesn't report itself as a "driving" device to Windows. Unknown wheels reporting "first person" are opened now too, and the R3, R5, R9, R12 and R16 / R21 / R25 Ultra bases get a Moza profile (unverified: report how the force direction, pedals and paddles behave). Set Pit House's maximum steering angle to 900°, or set **Rotation** under Custom wheel overrides to match it.
- **More Logitech profiles (unverified):** G29 and G923 PlayStation, G920, and G25 / G27, each with its own axes and buttons. On the G29 and G923 PlayStation, the Driving Force Shifter's reverse now works: it sits after the gears (1–6 on buttons 12–17, reverse on 18), and before, these wheels got the G923 Xbox layout, where reverse never engaged.
- **Shifter 1st gear button setting:** **Shifter 1st gear button** under Custom wheel overrides sets where gears 1–6 start, separately from reverse. **Breaking:** **Shifter reverse button** now moves only reverse. If you had set it on a wheel whose profile has a shifter, set the 1st gear button too.
- **Rev lights** are sent only to Logitech wheels.
- **Troubleshooting:** the plugin log, `task probe -- --list` and the `.drvp` capture show each controller's DirectInput type and whether its profile is verified, and the CET Dryverpunk window marks an unverified profile.
- **For developers:** wheel profiles live in `src/profile/`, one file per vendor, with per-model product IDs and a `verified` flag; [Adding hardware support](https://adam-huganir.github.io/dryverpunk/contributing/hardware.html) has the steps. Releases now also update the Nexus mod page's summary and description through the v3 API (`scripts/nexus_mod_page.py`, `task nexus:page`), and warn when `nexus/credits.bbcode` changed, since the API can't set the credits. The docs site's top bar links to the GitHub repository.

## v0.4.1-alpha.0 — VR dash HUD per car (2026-12-05)

- **VR dash HUD per car:** the dash panel sits at a position, tilt and size tuned for each car, with the Herrera Outlaw's as the default for cars; motorcycles keep their own default above the bars.
- **Fixed:** the VR dash HUD never attached to the car and always fell back to the corner HUD.
- **For developers:** debug builds have a numpad editor that moves, tilts and resizes the panel live and saves each car's mount into `plugin/data/vr-dash-mounts.txt` (see `docs/contributing/development.md`).

## v0.4.0-alpha.0 — Two-page Mod Settings & troubleshooting telemetry dumps (2026-12-04)

- **Breaking — Two-page Mod Settings layout:** split the 86 settings across **Dryverpunk** (everyday driving, transmission, HUD, wheel preferences, keys, VR and UDP telemetry) and **Dryverpunk: Advanced** (FFB and driving feel tuning, all 16 always-visible FFB effect switches, custom wheel overrides, separate pedals, external handbrake, VR overrides and debug tools), with feature-level conditional visibility (`ModSettings.dependency`). Added `telemetry.enabled` (`Bool`, off by default), removed `input.mode` (direct wheel input now follows `general.enabled`), removed `dryverpunk_debug` from UDP `telemetry.protocol` (UDP is now Forza Data Out only), and moved `keys.record` into Debug.
- **Legacy `user.ini` warning & backup:** if pre-split keys are detected under `[DryverpunkSettings]` in `red4ext/plugins/mod_settings/user.ini`, Dryverpunk backs it up once to `user.ini.dryverpunk.bak` and, in that session, asks you to set your values again or click **Defaults** on both Mod Settings pages (in the plugin log, the CET Dryverpunk window and an in-game notification). Later sessions only log leftover keys. If the backup can't be made, the warning says so, asks you to note your values first, and repeats each session.
- **Troubleshooting-ready `.drvp` v2 captures (`debug.telemetry_dump`):** moved per-drive captures to a compact file-only `DRVL` v2 format (240 B/record; v1 deprecated). Headers now include `Cyberpunk2077.exe` version, zero-PII PC specs (OS/CPU/RAM/GPU), active installed mods (PE/manifest versions; skips Vortex-disabled leftover folders), DirectInput controller list, resolved wheel mapping, VR/XInput state, and sanitized settings (redacting non-loopback `telemetry.target` IPs). Records now capture all 16 FFB effect magnitudes, FFB gate/fade/force, raw DirectInput wheel/pedal inputs, real + injected XInput state and rumble, and the game's own driving input: its `Accelerate`/`Decelerate`/`TurnX` values (read in the input hook before the wheel's are written) and vehicle actions such as handbrake, horn and lights (from a redscript input listener), plus Dryverpunk's own hotkeys acting. No keyboard state is read, so text typed into Steam, Discord, CET or other overlays can't end up in a capture; game input is captured only while driving with the game focused and no menu or overlay open, after a 500 ms settle delay. Upgraded `scripts/drvp_decode.py` (`task telemetry:decode`) for v2 troubleshooting reports.
- **For developers:** `debug.enabled` and `debug.telemetry_dump` now default to `true` in debug builds (`cfg!(debug_assertions)`), and `task deploy` defaults to `PROFILE=debug` (`PROFILE=release` still available). Debug builds optimize the mod's own crates (`opt-level = 2`) so timing stays close to release. The environment scan and controller list for dump headers run on a background thread at load instead of on the game thread at the first drive.

## v0.3.1-alpha.0 — Telemetry out for dashboards (2026-12-04)

- **Telemetry out (new Mod Settings group):** streams the car's telemetry over UDP to dashboard apps such as SIM Dashboard and SimHub, in Forza Data Out format (`forza_dash` for Motorsport 7 / 2023, `forza_horizon` for Horizon 4 / 5) or Dryverpunk's own `dryverpunk-debug` format. Set the target `IP:port` (default `127.0.0.1:5300`) and the send rate (default 60 Hz). Off by default. Forza fields Cyberpunk doesn't have (tire temperature, boost and the like) are sent as 0.
- **Telemetry recording (debug tools):** with the debug tools on, **Record telemetry binary per drive** saves each drive to a `telemetry-<unix>.drvp` file in the CET mod folder, with the car's details at the start. `scripts/drvp_decode.py` (`task telemetry:decode`) turns a capture into a summary, JSON or CSV.
- **For developers:** `task probe:telemetry` streams made-up telemetry to test a dashboard without the game.

## v0.3.0-alpha.0 — CyberpunkVR Port support, linear steering & HUD in the bottom right (2026-12-03)

- **CyberpunkVR Port:** Dryverpunk detects the VR Port at runtime and works alongside it. In VR, losing the desktop window's focus no longer turns force feedback off, and the VR menu and world map close the safety gate. The VR Port's own steering curve is turned off while the wheel is active and restored afterwards. An option matches the in-cabin wheel's 325° lock. The HUD can show on the car's dashboard in 3D.
- **Linear steering:** every car uses the game's linear steering branch, so the wheel maps 1:1 to the car's steering (`steer.curve` defaults to 1.0). The game's reduction of steering lock at speed is cancelled for the player's car.
- **Breaking: the XInput input mode is removed.** `input.mode` is off or direct, and `steer.xinput_deadzone` is gone. The wheel's buttons still reach the game as pad buttons.
- **HUD:** it now sits in the bottom right, left of the weapon panel, clear of the driving key hints, and **Show the HUD** is on by default.
- **Breaking: the HUD is smaller by default.** `hud.scale` defaults to 0.75 (was 1), on the flat HUD and the VR dash. Mod Settings keeps saved values, so reset **Show the HUD** and **Widget scale** on the page to get the new defaults.
- **Keys:** the keyboard keys can be changed on the Mod Settings page (new Keys group): recording (F6), the force feedback kill switch (**Pause**, was F8) and a new manual gearbox toggle (unbound). The F10/F11 test pushes are removed. Mod Settings can't clear a key that has a default (clearing restores it): to stop using one, bind it to a key you never press.
- **Under the hood:** the plugin, the CET mod and the HUD script are split into smaller modules, with the FFB model, gearbox logic and steering math in a core library tested without the game (no change in game; checked in a drive). Small fixes on the way: the rev lights also go dark when the plugin unloads, and the pedals and car speed are read once per tick. `windows` crate 0.101; contributor guide, issue forms and linting for the CET Lua and Python scripts.

## v0.2.0-alpha.1 — Fix Nexus Mods upload action (2026-12-01)

- **CI / release workflow:** pinned `Nexus-Mods/upload-action@v1.0.0-beta.11` (replacing the nonexistent `v1` tag) and bumped `astral-sh/setup-uv` to `v10.4.1`.
- Includes all `v0.2.0-alpha.0` changes (HUD stack, autodrive follow, master switches, separate pedals, driver rev lights, and runtime physics search), which did not publish to Nexus Mods due to the workflow tag error.

## v0.2.0-alpha.0 — HUD stack, autodrive follow & separate pedals (2026-12-01)

- **Separate pedals:** read throttle, brake and clutch from a pedal set on its own USB device (`wheel.pedals_*`), with per-pedal inversion and clutch-as-brake. Untested on real hardware.
- **Rev lights through the Logitech driver:** the lights are lit by a DirectInput escape on the wheel device (G HUB running) and blinked by the plugin over the red line. It passed the force feedback bench test and a drive. The HID++ way, which broke force feedback, and its `wheel.rev_lights_hidpp` setting are removed.
- **Physics pointers found at runtime:** if the vehicle's physics pointers aren't at the known offsets, the plugin searches for them by their back-pointer.
- **HUD overhaul:** removed the FFB meter and drivetrain panel (`hud.ffb`, `hud.drivetrain`). The HUD is now a stack against the right edge of the screen, in the middle, starting with the game's own autodrive steering wheel icon (`hud.wheel`).
- **Autodrive:** the HUD's auto drive light now follows the game's autodrive state, and while autodrive steers the wheel turns itself to match the front tires (a capped, damped spring toward the tires' angle; a hand can overpower it). Direct input mode only. Tested in game.
- **HUD sections:** the tachometer, pedals and force feedback cue can each be switched off (`hud.tach`, `hud.pedals`, `hud.cue`); the top row stays.
- **Master switches:** `general.enabled` turns every Dryverpunk feature off at once (the other settings are kept), and `ffb.enabled` turns off all force feedback while the wheel still steers.
- **Flat tires:** 40% stronger road and wheelspin vibration while a tire is flat. (There is no steering pull; the game reports only one flat tire so far, so a pull would be wrong with several.)
- Docs: comparison with the Moza / Logitech wheel mod, and attribution.

## v0.1.0-alpha.3 — 500 Hz FFB, high-speed centering & per-car feel (2026-12-01)

### Highlights
- **500 Hz FFB device thread:** Force feedback reading, gating, shaping, and DirectInput output now run on a dedicated 500 Hz thread (`plugin/src/device.rs`) instead of game-frame rate, with a 100 ms stale-frame watchdog and unchanged-force deduplication.
- **High-speed centering & steering feel:** Added rim-position centering on the device thread (fading in over 10–20 m/s, lighter near the grip limit; new `ffb.centering` and `ffb.fx.centering` settings), moved slew limiting ahead of minimum-force lift, and raised default `steer.curve` from `1.4` to `1.9`.
- **FFB stability fixes:** Fixed DirectInput constant-force sign handling by sending magnitude + explicit direction (`±1`, `DIEP_DIRECTION`), restarted effects automatically after re-acquiring the wheel, detoured controller 0 `XInputSetState` rumble (`input.game_rumble`), and disabled G923 rev lights by default (renamed `wheel.rev_lights_experimental`) after bench testing showed HID++ rev-light writes causing wheel drift/runaway.
- **Per-car steering weight & per-gear rev lights:** Aligning torque, spring, damper, and friction scale with vehicle mass from memory (`ffb.mass_weight`, default `0.5`, disabled on bikes); rev lights (when enabled) target each gear's TweakDB `maxEngineRPM` shift point.
- **H-shifter past 6 gears:** Supports 7th+ gears on cars that have them by wrapping sequential shifts past 6th when speed fits.
- **HUD & telemetry updates:** Driving HUD widgets (`hud.ffb`, `hud.drivetrain`, `hud.wheel`) now default to off; expanded telemetry CSV columns (`ffb centering`, game rumble, pedal/gearbox/steering/cue/handbrake/paddle state, and vehicle health/damage).
- **Reliability & tooling:** Guarded the CET Dryverpunk window against ImGui draw errors, logged pause signals only on change, added `task undeploy`, and added Nexus Mods release metadata and workflow scaffolding.

## v0.1.0-alpha.2 — Mod Settings page, wheel pad buttons & HUD widgets (2026-11-30)

- Moved all plugin settings to the in-game **Mod Settings -> Dryverpunk** page (generated from `plugin/src/settings.rs`) and consolidated the CET UI into a single Dryverpunk window.
- Mapped wheel buttons and D-pad to Xbox controller buttons through the `XInputGetState` hook, added paddle shifting (`gearbox.shift_mode`), G923 `+`/`−` FFB and manual gearbox toggles, and external USB handbrake support.
- Added optional redscript HUD widgets (FFB meter, steering wheel, drivetrain panel), G923 Xbox HID++ rev lights, motorcycle two-wheel chassis support, debug-tools toggle (`debug.enabled`), and GitHub Pages docs publishing.

## v0.1.0-alpha.1 — Manual gearbox, strict clutch & wheel profiles (2026-11-28)

- Added direct memory-driven manual gearbox with H-shifter support, standstill hold, stall detection, and optional strict clutch.
- Added engine buzz, gear-shift kick, rev-limiter shudder, and surface-based road texture FFB effects.
- Added wheel profiles (Logitech G923, vendor-wide Logitech, generic FFB fallback) with per-setting overrides.

## v0.1.0-alpha.0 — Initial alpha (2026-11-25)

- Initial RED4ext + CET release with direct steering injection, analog pedals, and first-draft telemetry-driven force feedback for the Logitech G923 on Cyberpunk 2077 2.50.
