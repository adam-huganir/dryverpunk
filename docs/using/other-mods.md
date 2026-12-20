---
type: Guide
title: Other driving mods
description: Driving mods Dryverpunk finds on the player's car, what of each overlaps with Dryverpunk, the HUD warning and the settings for them.
tags: [compatibility, physics, settings]
status: draft
---

# Other driving mods

Some mods change the cars' driving setup (TweakDB drive model, engine and drive helper records), so a car may not drive as Dryverpunk expects, and many players don't know what each mod's options do. Dryverpunk looks at the records the player's car actually uses on entering it, and recognises a mod by its own record names (a mod that adds its own copies of the records names them with its own prefix). File names aren't used.

For each mod found, the plugin log has a line for every car, `other mod: <mod> on <vehicle record>: <what overlaps>`. Once a session per mod, the HUD says the same with **Warn about other driving mods** (`physics.other_mods_warning`, Advanced, on). Each car's records are in the log too, on its `car data:` line.

The list is in `src/other_mods.rs` (`KNOWN`). To add a mod: its record prefixes and what overlaps.

| Mod | Found by | Overlaps | Dryverpunk's setting |
| --- | --- | --- | --- |
| Authentic Shift (Nexus, "Gear Shifting Fix - Realistic Gearbox RPM and Sound - Car Tuning") | Records `AuthenticShift.*`, `AuthenticShiftShared.*` (its tuned drive models, e.g. `AuthenticShiftShared.2078211515_1205939886_vehDriveModelData_tuned` on the Avenger) | Its tuned drive models carry the game's uphill assist (`UphillDriveHelper`, `slopeCompensationFactor` 0.5 up to 20°, G29 2026-12-18). Its gear and engine changes are still to be listed against the manual gearbox, clutch and rev matching. | **Game's uphill assist** (`physics.uphill_assist`, off): every drive helper's slope push is set to 0 at game start, the mod's records included |

General Vehicle Fixes changes the game's own records in place, so it can't be found this way.
