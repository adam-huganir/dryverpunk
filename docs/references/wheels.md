---
type: Reference
title: Wheel references
description: VID:PID, DirectInput mapping and SDK notes for wheels reported or requested, gathered from outside sources and measured with task probe.
tags: [hardware, reference, wheels, directinput]
status: draft
generated:
  by: omp/claude-opus-4.6
  at: 2026-12-05
---

Reference data for wheels Dryverpunk hadn't measured: the IDs to match, the axes DirectInput presents, and what the vendor's software adds. Compiled 2026-12-05 from vendor docs, kernel/driver tables, PCGamingWiki, forum and issue reports, and the [Direct Wheel comparison](direct-wheel-comparison.md). Confidence: **confirmed** = primary source or measured in-repo; **community** = forum/wiki/issue-reported; **unconfirmed** = no source found, with the method to get it.

Each fact's source, with what the source documented, is on the [Wheel source materials](wheel-sources.md) page.

Unverified profiles built from this page (2026-12-05; [Wheels](../using/hardware/wheels.md#profiles)): Logitech G920, G29 / G923 PlayStation, G25 / G27, and the Moza bases. Fanatec, Thrustmaster, Simagic and VNM have none yet: their axis order and force sign are undocumented, so they get the generic profile until someone measures one.

VID:PID are hex as `task probe -- --list` and the plugin log print them; the device settings take decimal (the log shows both). Axis names are DirectInput order: X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. Measure before pinning anything with `task probe` and the guide in [Adding hardware support](../contributing/hardware.md).

# Logitech (VID `046D`)

| Wheel (mode) | VID:PID | Rotation | Confidence | Source |
| --- | --- | --- | --- | --- |
| G29, native PC mode | `046D:C24F` | 900° | confirmed | [usb.ids](https://fossies.org/linux/systemd/hwdb.d/usb.ids), [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Controller:Logitech_G920_and_G29), [librecorsa](https://docs.librecorsa.org/porting/wheel-hardware/) |
| G29, PS4 switch position | `046D:C260` | 900° | confirmed | PCGamingWiki, librecorsa |
| G29, compatibility mode (pre-driver switch) | `046D:C294` | 900° | confirmed | librecorsa (kernel); also Driving Force / DF-EX, and any classic wheel in compat mode |
| G920, PC (HID++) | `046D:C262` | 900° | confirmed | PCGamingWiki, [linux-hardware.org](https://linux-hardware.org/?id=usb%3A046d-c262), librecorsa |
| G920, start-up Xbox (GIP, not DirectInput-visible) | `046D:C261` | — | confirmed | PCGamingWiki, librecorsa |
| G923 Xbox/PC, PC mode | `046D:C26E` | 900° | confirmed (measured in-repo) | [G923 page](../using/hardware/g923.md), `crates/core/src/profile/logitech.rs`, PCGamingWiki |
| G923 Xbox/PC, start-up Xbox mode | `046D:C26D` | — | confirmed | librecorsa, [mescon driver](https://github.com/mescon/logitech-trueforce-linux-driver) |
| G923 PlayStation/PC, PC mode | `046D:C266` | 900° | confirmed | PCGamingWiki, librecorsa, mescon |
| G27, native | `046D:C29B` | 900° | confirmed | usb.ids, librecorsa |
| G25, native | `046D:C299` | 900° | confirmed | usb.ids, librecorsa, Logitech press release |
| Driving Force Pro | `046D:C298` | 900° | confirmed | usb.ids, librecorsa |
| Driving Force GT | `046D:C29A` | 900° | confirmed | usb.ids, librecorsa |
| MOMO Racing | `046D:CA03` | 240° | confirmed | usb.ids, PCGamingWiki |
| MOMO Force | `046D:C295` | 270° | confirmed | usb.ids, PCGamingWiki |

## DirectInput mapping (G-class)

The Logitech driver applies DirectInput's OEM axis mapping: X steering, Y throttle, Rz brake, slider 0 clutch; pedals rest at +max released (librecorsa, confirmed; matches the measured [G923 device map](../using/hardware/g923.md)).

- **G25 and G27 differ**: clutch on slider 1, not slider 0 (librecorsa).
- **Compatibility mode (`C294`) differs**: only 2 axes, pedals combined on one axis, 13 buttons with swapped paddles (librecorsa, single). A profile for a compat-mode device needs combined-pedal handling.
- **Raw HID and DirectInput differ**: browsers/Gamepad API read raw HID (throttle Z, clutch Y on some models); DirectInput's OEM remap is what Dryverpunk sees. Don't mix the two (librecorsa).

## Buttons (0-based, DirectInput)

From [librecorsa](https://docs.librecorsa.org/porting/wheel-hardware/); PCGamingWiki agrees modulo 1-based numbering.

- **G29 `C24F` / G923-PS `C266`** (25 buttons + hat): b0 Cross, b1 Square, b2 Circle, b3 Triangle, b4 right paddle, b5 left paddle, b6 R2, b7 L2, b8 Share, b9 Options, b10 R3, b11 L3, b12–17 shifter gears 1–6, b18 shifter reverse (Driving Force Shifter on the wheel's own device), b19 +, b20 −, b21/b22 dial, b23 dial push, b24 PS.
- **G920 `C262`**: b0–3 A/B/X/Y, b4/b5 paddles, b6/b7 Menu/View (order conflicts between captures; single), b8 RSB, b9 LSB, b10 Xbox, b11 shifter reverse, b12–17 gears 1–6.
- **G923 Xbox `C26E`**: measured in-repo ([G923 device map](../using/hardware/g923.md#device-map-to-measure)): b0–3 A/B/X/Y, b4/b5 paddles (right up), b6 Menu, b7 View, b8 RSB, b9 LSB, b10 Xbox, b11 reverse, b12–17 gears 1–6, b18 +, b19 −, b20/b21 dial, b22 accept. The G920 list above is the same layout without + / −, the dial and accept.
- **G25 `C299` / G27 `C29B`**: b4/b5 paddles confirmed; gear placement conflicts between sources (b8–13 vs b12–17 with reverse b14) — measure with `task probe` before pinning.
- **MOMO**: only b0 shift-down / b1 shift-up documented (single).

## Logitech behavior

- Wheel, pedals and Driving Force Shifter enumerate as **one** DirectInput device; the shifter has no USB of its own.
- Standard DirectInput effects work with **no Logitech SDK**: Dryverpunk already drives the G923 with constant force plus spring/damper/friction and a sine this way ([G923 page](../using/hardware/g923.md)). The [Steering Wheel SDK](https://www.logitechg.com/en-us/programs/partner-developer-lab) wraps the same controls and adds TrueForce and `LogiPlayLedsDInput`; Dryverpunk sends the LED escape itself, as a DirectInput escape on the wheel device it already holds (`Wheel::play_leds`, `crates/core/src/directinput/logitech.rs`).
- **G HUB (or the old Logitech Gaming Software) is required**: it performs the mode switch that turns the start-up/compat id into the native HID id (G29 `C294`→`C24F`, G920 `C261`→`C262`, G923 `C26D`→`C26E`, `C267`→`C266`), and its settings (operating range, sensitivity, centering spring) override what the game sees ([PCGamingWiki G920/G29](https://www.pcgamingwiki.com/wiki/Controller:Logitech_G920_and_G29), [G923](https://www.pcgamingwiki.com/wiki/Controller:Logitech_G923)). Dryverpunk recommends operating range 900°, sensitivity 50, centering spring off and allow game settings on ([G923 page](../using/hardware/g923.md)).
- **Force sign is −1 on the G923** (measured); a wrong sign pushes the wheel away from center (`crates/core/src/profile/logitech.rs`).
- HID++ rev-light writes broke FFB until replaced by the driver escape ([G923 rev lights](../using/hardware/g923.md#hid-removed-2026-12-01), measured).
- MOMO wheels need the old LGS 5.10.127 driver, which conflicts with G HUB and HVCI (PCGamingWiki MOMO page).

# Moza (VID `346E`)

VID `346E` is Gudsen Technology (MOZA), per [usb-ids](https://usb-ids.gowdy.us/read/UD/346E). The public usb.ids database lists only PIDs `0021` and `1000` for this VID — don't validate Moza PIDs against it; the base PIDs below come from the [Linux kernel's hid-ids.h](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-ids.h), [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Controller:MOZA_R12) and community captures.

| Base | VID:PID (hex) | Variant | Confidence | Source |
| --- | --- | --- | --- | --- |
| R3 | `346E:0005` | V1 | confirmed | kernel hid-ids.h, [PCGamingWiki R3](https://www.pcgamingwiki.com/wiki/Controller:MOZA_R3) |
| R3 | `346E:0015` | V2 | confirmed | kernel hid-ids.h (`MOZA_R3_2`), [OpenRacing ids.rs](https://github.com/EffortlessMetrics/OpenRacing/blob/main/crates/hid-moza-protocol/src/ids.rs) |
| R5 | `346E:0004` | V1 | confirmed | kernel hid-ids.h, [PCGamingWiki R5](https://www.pcgamingwiki.com/wiki/Controller:MOZA_R5) |
| R5 | `346E:0014` | V2 | confirmed | kernel hid-ids.h (`MOZA_R5_2`), OpenRacing |
| R9 | `346E:0002` | V1–V3 | confirmed | kernel hid-ids.h, [PCGamingWiki R9](https://www.pcgamingwiki.com/wiki/Controller:MOZA_R9), [linux-steering-wheels](https://github.com/JacKeTUs/linux-steering-wheels) |
| R9 | `346E:0012` | variant | confirmed | kernel hid-ids.h (`MOZA_R9_2`), [AZOM usb-ids](https://github.com/giantorth/AZOM/blob/main/docs/protocol/devices/usb-ids.md) (capture) |
| R12 | `346E:0006` | V1 | confirmed | kernel hid-ids.h, PCGamingWiki R12 ("MOZA R12 Base"), [linux-hardware.org](https://linux-hardware.org/?id=usb%3A346e-0006) |
| R12 | `346E:0016` | V2 | confirmed | kernel hid-ids.h (`MOZA_R12_2`), AZOM (capture), OpenRacing |
| R16 / R21 / R25 Ultra | `346E:0000` | V1 (shared) | confirmed | kernel hid-ids.h (`MOZA_R16_R21`), [PCGamingWiki R16](https://www.pcgamingwiki.com/wiki/Controller:MOZA_R16) — disambiguate R16 vs R21 by product string |
| R16 / R21 | `346E:0010` | V2 (shared) | confirmed | kernel hid-ids.h (`MOZA_R16_R21_2`) |
| R5 Pro | **unconfirmed** | — | — | not in kernel table or PCGW; get from Device Manager hardware IDs or `task probe` |

Peripheral PIDs (same VID `346E`): SR-P pedals `0003` (standalone USB), CRP/CRP2 pedals `0001`/`0011`, HGP shifter `0020` vs `001E` and SGP shifter `0021` vs `0023` and HBP handbrake `0022` vs `001F` — **conflicting** between [OpenRacing](https://github.com/EffortlessMetrics/OpenRacing/blob/main/crates/hid-moza-protocol/src/ids.rs) and [AZOM](https://github.com/giantorth/AZOM/blob/main/docs/protocol/devices/usb-ids.md), unresolved; obtain on-device. SR-P Lite has no USB identity of its own (base-port device).

## Moza behavior

- Bases enumerate as ordinary DirectInput8 force-feedback devices — proven by Moza's own [official demo](https://github.com/MOZA-Racing/directInput_demo), and by [natpoh's Direct Wheel fork](https://github.com/natpoh/cp2077-wheel-mod-moza) tested on R5 and R3 (see [Direct Wheel comparison](direct-wheel-comparison.md)).
- **Device type caveat**: a community measurement on an R5 ([DiRT5 fix](https://github.com/mikispike/DiRT5-MOZA-R5-Native-FFB-Fix)) found the base reports DirectInput type `0x18` (1STPERSON), **not** `0x16` (DRIVING). `Wheel::open`'s generic fallback checked only DRIVING, so a Moza without a profile never opened; since 2026-12-05 it accepts both (`DeviceInfo::wheel_type`, `crates/core/src/directinput/mod.rs`), and the Moza profile keys on the base PIDs anyway. The base can also enumerate as two DirectInput devices on some systems (one synthesized), which SimHub tooling deduplicated ([AZOM_TrackMaps](https://github.com/Ememas07/AZOM_TrackMaps/blob/main/docs/controlmapper.md)).
- **A `Products::Any` vendor-wide profile would be wrong**: VID `346E` also covers Moza pedals, shifters and handbrakes (`0001`–`0003`, `001E`–`0023`). Key on the exact base PIDs above.
- **Axes**: steering on X (confirmed: Moza's demo uses `DIJOFS_X`, DiRT5 tested mapping, natpoh default). With SR-P Lite on the base: throttle Z, brake Rz (DiRT5, community) — but natpoh's config reports some Moza setups put throttle on Y, so measure per device. Clutch axis unconfirmed.
- **Buttons** (ES wheel on R3/R5, 0-based, two independent sources agree): A=0–3, D-pad 4–7, paddles 12/13 (right paddle = upshift), N=18 … P=31. Rims are not separate USB devices — aggregated into the base's report, identified by a rim-ID byte.
- **Rotation is software-set**: no mechanical lock; Pit House "Maximum steering angle" 90–2700° on the R12 V2 (official spec), default 2000 electronically (PCGamingWiki). The axis always spans ±32767 over whatever range is set, so the rotation Dryverpunk uses must match the user's Pit House setting: the Moza profile assumes 900°, and `wheel.rotation_deg` overrides it. Direct Wheel recommends 720° for Cyberpunk 2077.
- **FFB**: standard DirectInput effects (constant/spring/damper/friction/sine) work without the SDK ([MOZA_PROTOCOL.md](https://github.com/EffortlessMetrics/OpenRacing-swarm/blob/main/docs/protocols/MOZA_PROTOCOL.md)); Pit House's mechanical centering, natural damping/friction/inertia stack on top of game FFB ([Pit House manual](https://support.mozaracing.com/en/support/solutions/articles/70000625635-moza-pit-house-user-manual) §3.1–3.2). Known firmware quirk: an R5 Pro user reported persistent baseline resistance after repeated effect updates on firmware v1.2.10.13, and friction/damper magnitude dropping to ~10% on v1.2.11.9 ([Moza support thread](https://support.mozaracing.com/en/support/discussions/topics/70000509728), community, unanswered).
- **Force direction**: community reports of inverted FFB on Moza via DirectInput ([Forza forums](https://forums.forza.net/t/moza-r5-force-feedback-is-reversed-when-turning-left/765295), [openOMSI #2376](https://github.com/openOMSI-org/openOMSI/issues/2376)) — `force_sign` matters; the Linux kernel carries a direction quirk for every Moza PID (SDL bug, fixed upstream).
- **SDK**: the official [MOZA Racing SDK](https://mozaracing.com/pages/sdk) (C++/C#) adds steering angle in degrees, 128-button HID data, two extra effect types (inertia, and one more), device parameter control and calibration. Plain DirectInput already provides axes, buttons and standard FFB — the SDK is not needed for input. **Pit House (which includes the driver package) must be installed**; whether the app must keep running is undocumented.
- **Pedal topologies**: base-aggregated (SR-P Lite, and anything plugged into the base) appears inside the base's device; standalone USB sets (SR-P, CRP/CRP2) are their own controllers whose names contain "pedals", so the `pedals.*` name matcher should find them. Connecting both paths at once may mute the base's Lite channels (MOZA_PROTOCOL.md).

# Fanatec (VID `0EB7`)

| Wheel / pedals | VID:PID | Confidence | Source |
| --- | --- | --- | --- |
| CSL DD / GT DD Pro / ClubSport DD (shared PID) | `0EB7:0020` | confirmed | [hid-fanatecff](https://github.com/gotzl/hid-fanatecff), [PCGamingWiki CSL DD](https://www.pcgamingwiki.com/wiki/Controller:Fanatec_CSL_DD) |
| CSL Elite Wheel Base | `0EB7:0E03` (PC) / `0EB7:0005` (PS4) | confirmed | hid-fanatecff |
| ClubSport Wheel Base V2 | `0EB7:0001` | confirmed | hid-fanatecff (experimental) |
| ClubSport Wheel Base V2.5 | `0EB7:0004` | confirmed | hid-fanatecff, [linux-steering-wheels](https://github.com/JacKeTUs/linux-steering-wheels) |
| Podium Wheel Base DD1 / DD2 | `0EB7:0006` / `0EB7:0007` | confirmed | hid-fanatecff |
| ClubSport DD+ | `0EB7:01E9` | community | [OpenRacing device capabilities](https://github.com/EffortlessMetrics/OpenRacing/blob/main/docs/DEVICE_CAPABILITIES.md); not in hid-fanatecff's current list — verify with Device Manager |
| CSL Elite Pedals (USB-attached) | `0EB7:6204` | confirmed | hid-fanatecff, [padforge](https://padforge.org/docs/devices/supported/) |
| CSL Pedals Loadcell / LC V2 | `0EB7:6205` / `0EB7:6206` | community | hid-fanatecff (experimental), a CP2077 user's Device Manager IDs |
| ClubSport Pedals V3 | `0EB7:183B` | confirmed | hid-fanatecff, padforge |

## Fanatec behavior

- On Windows the base enumerates as a standard HID game controller ("FANATEC Wheel") exposed through DirectInput, with the official Fanatec App/driver installed ([PCGamingWiki](https://www.pcgamingwiki.com/wiki/Controller:Fanatec_CSL_DD), [iRacing controller setup](https://support.iracing.com/support/solutions/articles/31000133335-controller-setup-and-calibration)).
- **Mode switching changes the identity**: the power button cycles red = PC mode, yellow = "PC Compatibility Mode" (emulates ClubSport V2.5, PID `0004`, different layout), green = Xbox (PCGamingWiki, [Fanatec forum](https://forum.fanatec.com/topic/8476-fanatec-csl-dd-not-being-detected-no-fanatec-device-found/)). A profile keyed on one PID must account for the others or document them.
- The base can appear as **two USB devices**; the CP2077 mod [custom_game_controller](https://github.com/jackhumbert/custom_game_controller) configures the second one for `0EB7:0020`. Not a DirectInput concern on Windows, but worth knowing when probing.
- **Axis order is unconfirmed for DirectInput**: the only documented example is Windows.Gaming.Input on a CSL DD (axis 0 steering, 1 clutch, 2 throttle, 5 brake; pedals released at max). Measure DirectInput indices with `task probe`.
- **Rotation**: set on the base, 90°–2520°, default AUTO; CSL Elite bases are mechanically limited to 1080° ([Fanatec CSL DD page](https://www.fanatec.com/us/en/explorer/products/racing-wheels-wheel-bases/csl-dd-qr2l/), [Fanatec help](https://help.fanatec.com/hc/en-us/articles/30312091294481)). `wheel.rotation_deg` should be whatever the user sets (commonly 1080).
- **SDK**: exists but is developer-gated (request via [Fanatec help](https://help.fanatec.com/hc/en-us/articles/30312122625553-How-do-I-activate-the-RevLEDs-or-flag-LEDs-on-my-wheel)); used for LEDs/displays/telemetry. Games work fine through plain input without it. For Dryverpunk, plain DirectInput is the right path.
- **FFB**: standard DirectInput effects on Windows (constant/spring/damper/friction). FullForce is an add-on DD protocol that DirectInput-visible games don't need. Force sign unconfirmed — check with `task probe`.
- **Pedals on their own USB device** (ClubSport USB adapter or direct): their own VID:PID; each pedal is bound by pressing it ([Binds](../using/settings.md#binds)). Maps onto the [separate pedals](../using/hardware/wheels.md#separate-pedals) path.

# Thrustmaster (VID `044F`)

| Wheel | VID:PID | Rotation | Confidence | Source |
| --- | --- | --- | --- | --- |
| T300 RS (PS3 mode) | `044F:B66E` | 1080° | confirmed | [linux-steering-wheels](https://github.com/JacKeTUs/linux-steering-wheels), [hid-tmff2](https://github.com/Kimplul/hid-tmff2) |
| T300 RS (PS4 mode) | `044F:B66D` | 1080° | confirmed | same |
| T300 RS GT (PS3 advanced) | `044F:B66F` | 1080° | confirmed | same |
| TX / TX Racing Wheel (Xbox) | `044F:B669` | 1080° | confirmed | linux-steering-wheels |
| T248 | `044F:B696` | 900° | confirmed | linux-steering-wheels, OpenRacing |
| T248 Xbox edition | `044F:B69A` | 900° | community | OpenRacing |
| T500 RS | `044F:B65E` | 1080° | community | OpenRacing |
| TS-PC Racer | `044F:B689` | 1080° | confirmed | OpenRacing |
| TS-XW | `044F:B692` | 1080° | confirmed | OpenRacing (Xbox GIP variant `044F:B691`, community) |
| T598 | **unconfirmed** | 180–1080° selectable | — | hid-tmff2 lists it as supported but no current list has its PID; get it from Device Manager hardware IDs or `task probe -- --list` |
| T-GT II | reuses the T300 RS PID (`B66E`/`B66D` family) | 1080° | community | [hid-tmff2 README](https://github.com/Kimplul/hid-tmff2) + [issue #55](https://github.com/Kimplul/hid-tmff2/issues/55) |
| Pre-mode-switch generic | `044F:B65D` | — | community | OpenRacing ("Generic FFB Wheel, before init") |

## Thrustmaster behavior

- Wheels enumerate as ordinary HID/DirectInput "driving" devices on Windows with the official driver; games read them through DirectInput like any wheel.
- **No public Thrustmaster SDK** exists (support site offers only drivers/firmware/manuals, e.g. [T598 support](https://support.thrustmaster.com/en/product/t598x-en)); plain DirectInput is the whole interface.
- **Modes change the PID**: T300RS has PS3 (`B66E`), PS4 (`B66D`) and PS3-advanced (`B66F`) identities; Xbox editions (`B669` TX, `B69A` T248X, `B691` TS-XW GIP) speak the Xbox GIP protocol instead of plain DirectInput. `B65D` appears pre-initialization.
- **Axis order and buttons are undocumented** in any primary source: pedals are on a cable into the base (one device), plus a hat switch for the D-pad. Measure with `task probe`.
- **Rotation differs per model**: 1080° for T300RS/TX/T-GT/TS-PC/TS-XW/T818, 900° for T248, T598 user-selectable 180–1080° ([T598 setup guide](https://www.thrustmaster.com/en-us/news/setup-t598-the-complete-guide-to-mastering-your-steering-wheel/), [techradar comparison](https://www.techradar.com/news/best-racing-wheel-logitech-vs-thrustmaster-vs-fanatec-vs-hori)). Exactly the case `WheelProfile.rotation_deg` exists for.
- **FFB**: plain DirectInput effects on Windows (constant/spring/damper/friction); the Linux side needs hid-tmff2 because TM's FFB is a proprietary HID dialect. Force sign unconfirmed — check with `task probe`.

# Simagic

| Wheel | VID:PID | Confidence | Source |
| --- | --- | --- | --- |
| Alpha / Alpha Mini / Alpha U / M10 (shared) | `0483:0522` | confirmed | [PCGamingWiki Simagic Alpha](https://www.pcgamingwiki.com/wiki/Controller:Simagic_Alpha), linux-steering-wheels, OpenRacing |
| EVO Sport / EVO / EVO Pro | `3670:0500` / `3670:0501` / `3670:0502` | confirmed / community | linux-steering-wheels, OpenRacing |

- On Windows the Alpha series detects through DirectInput but **requires SimPro Manager installed** (PCGamingWiki). Rotation is electronic, 1080° default.
- **No public SDK**; rev LEDs/OLED come from SimPro or third-party wrappers. FFB reaches games as standard DirectInput effects.
- **VID collision**: `0483` is an STMicroelectronics VID shared by Simagic, VRS DirectForce (`0483:A355`) and others (OpenRacing's VID-collision section). A vendor-wide `Products::Any` profile on `0483` would be wrong — key on the exact `0483:0522`.

# VNM / RX Racing

- VNM wheelbases advertise "DirectInput FFB" plus a telemetry-FFB API in their product specs ([VNM Direct Drive Xtreme page](https://vnmsimulation.com/product/vnm-direct-drive-xtreme-32-nm), [review](https://boostedmedia.net/sim-racing/hardware-reviews/vnm/vnm-direct-drive-wheelbase-review/)); config software is VNM SimCenter ([docs](https://docs.vnmsimulation.com/devices/latest/direct-drive-config.html)).
- **VID:PID unconfirmed** — no usb.ids entry, no Linux driver repo, no forum hardware IDs found. Obtain via Device Manager → Hardware Ids, or `task probe -- --list` on a unit.
- No distinct "RX Racing" brand found; if a report means a specific vendor by that name, it needs its own lookup the same way.

# IDs and layouts no source lists

[Adding hardware support](../contributing/hardware.md#measure-the-device) has how to read an ID (Device Manager, `task probe -- --list`, the plugin log) and how to measure the axes, buttons and force sign. Measure those on the device whatever the sources say: no source here documents them except where marked confirmed.
