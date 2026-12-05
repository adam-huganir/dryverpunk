---
type: Reference
title: Wheel source materials
description: "Every source behind the wheel reference tables: ID databases, kernel driver tables, vendor pages and community reports, with what each documented."
tags: [hardware, reference, sources, wheels]
status: draft
generated:
  by: omp/claude-opus-4.6
  at: 2026-12-05
---

The sources behind the [Wheel references](wheels.md) tables, one entry per source: what it is, what it documents, and the specs extracted from it. Confidence per fact (confirmed / community / unconfirmed) lives on the [Wheel references](wheels.md) page; this page is the bibliography. Compiled 2026-12-05.

# ID databases and kernel tables

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [usb.ids](https://fossies.org/linux/systemd/hwdb.d/usb.ids) (systemd hwdb mirror; [Debian usbutils](https://sources.debian.org/src/usbutils/1:005-3/usb.ids/); [Chromium's copy](https://chromium.googlesource.com/chromium/src.git/+/refs/tags/138.0.7204.93/third_party/usb_ids/usb.ids)) | The shared USB VID/PID database | Logitech: G29 `c24f`, G27 `c29b`, G25 `c299`, Driving Force Pro `c298`, Driving Force GT `c29a`, compat mode `c294`, MOMO Racing `ca03`, MOMO Force `c295`. Moza VID `346e` = Gudsen Technology (MOZA) — but only PIDs `0021`/`1000` listed, so it can't validate Moza wheelbase PIDs. Thrustmaster: no T598 entry ([devicehunt vendor page](https://devicehunt.com/view/type/usb/vendor/044F)) |
| [Linux kernel `drivers/hid/hid-ids.h`](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-ids.h) | Kernel USB device ID table | Moza: R3 `0005`/`0015` (V2), R5 `0004`/`0014`, R9 `0002`/`0012`, R12 `0006`/`0016`, R16/R21 `0000`/`0010` (V1/V2 constants `USB_DEVICE_ID_MOZA_*`) |
| [`hid-universal-pidff.c`](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-universal-pidff.c) | Kernel DirectInput-PID FF driver | Carries `HID_PIDFF_QUIRK_FIX_CONDITIONAL_DIRECTION` for every Moza PID (SDL direction bug, fixed upstream); in-kernel since 6.15, backported to 6.12.24/6.13.12/6.14.3 |
| [librecorsa wheel hardware reference](https://docs.librecorsa.org/porting/wheel-hardware/) | Gamepad-API reference for wheel hardware; its axis indices map 1:1 to DirectInput order | Logitech OEM axis mapping (X steering, Y throttle, Rz brake, slider 0 clutch; G25/G27 clutch on slider 1); pedals rest at +max released; compat mode `c294` = 2 axes, combined pedals, 13 buttons, swapped paddles; button tables for G29/G920/G923-PS/G25/G27/MOMO; raw-HID vs DirectInput difference; mode-switch pairs (`c294`→`c24f`, `c261`→`c262`, `c26d`→`c26e`, `c267`→`c266`) |
| [AZOM usb-ids](https://github.com/giantorth/AZOM/blob/main/docs/protocol/devices/usb-ids.md) | Community USB ID list with capture-confirmed entries | Moza: R9 variant `0012`, R12 variant `0016` (capture-confirmed); CRP/CRP2 pedals `0001`/`0011`; HGP `001e`, SGP `0023`, HBP `001f` — these conflict with OpenRacing (unresolved); AB9/AB6 shifters `1000`/`1002`; Universal HUB `0020` |
| [OpenRacing `ids.rs`](https://github.com/EffortlessMetrics/OpenRacing/blob/main/crates/hid-moza-protocol/src/ids.rs) and [DEVICE_CAPABILITIES.md](https://github.com/EffortlessMetrics/OpenRacing/blob/main/docs/DEVICE_CAPABILITIES.md) | Open-source racing sim's device support | Moza: R3/R5 V2 PIDs, SR-P pedals `0003`, HGP `0020`, SGP `0021`, HBP `0022` (conflict with AZOM); R16/R21 share a PID, disambiguate by torque query; rim IDs aggregated in the base report. Fanatec: CSR Elite `0011`, ClubSport DD+ `01e9`. Thrustmaster: T248 `b696`, T248X `b69a`, T500 `b65e`, TS-PC `b689`, TS-XW `b692`/`b691`, pre-init `b65d`, rotation table (T248 900°, rest 1080°). Simagic: EVO `3670:0500`–`0502`. VID-collision note: `0483` is STMicroelectronics, shared by Simagic and VRS DirectForce (`0483:a355`) |
| [MOZA_PROTOCOL.md](https://github.com/EffortlessMetrics/OpenRacing-swarm/blob/main/docs/protocols/MOZA_PROTOCOL.md) | Moza HID protocol write-up | Standard HID PID force feedback on bases; pedal topologies (base-aggregated vs standalone USB); SR-P Lite has no own USB identity; both pedal paths at once mutes the Lite channels; rim-ID byte aggregation |

# Wiki and hardware references

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [PCGamingWiki: Logitech G920 and G29](https://www.pcgamingwiki.com/wiki/Controller:Logitech_G920_and_G29) | Wheel hardware wiki page | G29 PS4 mode `046d:c260`; G920 PC mode `046d:c262` (with G HUB), start-up Xbox `046d:c261` (GIP, not DirectInput-visible); 900° rotation; G HUB/LGS required ("unusable without additional software"); axis list X/Y/Rz/slider |
| [PCGamingWiki: Logitech G923](https://www.pcgamingwiki.com/wiki/Controller:Logitech_G923) | Wheel hardware wiki page | Xbox/PC `046d:c26e`, PlayStation/PC `046d:c266`; 900°; G HUB required |
| [PCGamingWiki: Logitech MOMO](https://www.pcgamingwiki.com/wiki/Controller:Logitech_MOMO) | Wheel hardware wiki page | MOMO Racing `046d:ca03` (240°), MOMO Force `046d:c295` (270°); needs old LGS 5.10.127, conflicts with G HUB and HVCI |
| [PCGamingWiki: Fanatec CSL DD](https://www.pcgamingwiki.com/wiki/Controller:Fanatec_CSL_DD) | Wheel base wiki page | HWID `0eb7:0020` shared with GT DD Pro, ClubSport DD, Podium DD; Fanatec App required; power-button modes red = PC, yellow = PC Compatibility (emulates ClubSport V2.5, `0004`), green = Xbox; FullForce add-on protocol |
| [PCGamingWiki: Simagic Alpha](https://www.pcgamingwiki.com/wiki/Controller:Simagic_Alpha) | Wheel base wiki page | HWID `0483:0522` shared with M10; SimPro Manager required; 1080° electronic default |
| [PCGamingWiki: MOZA R3 / R5 / R9 / R12 / R16 / R21](https://www.pcgamingwiki.com/wiki/Controller:MOZA_R12) | Wheel base wiki pages | HWIDs `346e:0005`/`0004`/`0002`/`0006`/`0000`; "MOZA Pit House (which includes the driver package) installed to work"; 2000° electronic default; R25 Ultra shares `0000` |
| [linux-hardware.org](https://linux-hardware.org/?id=usb%3A346e-0006) | Crowdsourced hardware probe database | "Gudsen MOZA R12 Base" `346e:0006`; G920 `046d:c262` |
| [hwaddress.com USB VID 046D](https://hwaddress.com/usb/046d/) | USB ID lookup | Logitech product IDs cross-check |
| [Direct Wheel comparison](direct-wheel-comparison.md) (in-repo) | Dryverpunk vs Direct Wheel | Direct Wheel tested on Moza R5 and R3; natpoh's fork replaced the Logitech SDK with raw DirectInput8 for Moza |

# Logitech sources

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [Logitech G25 press release](https://news.logitech.com/press-releases/news-details/2006/Primed-for-Pole-Position-Logitech-G25-Racing-Wheel-Delivers-Ultimate-PC-Gaming-Experience-Companys-Most-Advanced-Wheel-Offers-Six-Speed-Shifter-and-Clutch-Dual-Motor-Force-Feedback-900-Degree-Wheel-Rotation-Premium-Materials/default.aspx) | Vendor announcement | G25: 900° rotation |
| [Driving Force Pro press coverage](https://www.gamesindustry.biz/get-the-most-out-of-gran-turismo-4-with-logitechrsquos-driving-force-pro-wheel) | 2005 press release | Driving Force Pro: 900° |
| [Wikipedia: Logitech G27](https://en.wikipedia.org/wiki/Logitech_G27), [B&H listing](https://www.bhphotovideo.com/c/product/612291-REG/Logitech_941_000045_G27_Racing_Wheel.html) | Retail/wiki specs | G27: 900° |
| [mescon/logitech-trueforce-linux-driver](https://github.com/mescon/logitech-trueforce-linux-driver) | Linux TrueForce driver | Mode-switch table: G923-Xbox `c26d`→`c26e`, G923-PS `c266`/`c267`; [issue #27](https://github.com/mescon/logitech-trueforce-linux-driver/issues/27) |
| [g29-mac protocol notes](https://github.com/karrvel/g29-mac/blob/main/_knowledge/reference/lg4ff-protocol.md) | G29 protocol reference | `c24f` native, `c260` PS4-native, `c294` compat mode |
| [Logitech Steering Wheel SDK](https://www.logitechg.com/en-us/programs/partner-developer-lab) | Vendor SDK page | SDK wraps the wheel's DirectInput controls; adds TrueForce and `LogiPlayLedsDInput`; requires G HUB + PC mode |
| [0xbiel/crossover-ffb](https://github.com/0xbiel/crossover-ffb) | Cross-platform FFB tool | "Any 64-bit game that reads its wheel through DirectInput 8"; ships a reverse-force-direction toggle (force sign matters) |
| [NWH Vehicle Physics DirectInputFFB](https://nwhcoding.com/VehiclePhysics/manual/DirectInputFFB.html) | Game-engine FFB docs | DirectInput FFB provider as an alternative to the Logitech SDK |

# Moza sources

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [MOZA-Racing/directInput_demo](https://github.com/MOZA-Racing/directInput_demo) | Moza's official DirectInput sample (MIT) | Bases enumerate with `DIEDFL_FORCEFEEDBACK`; matches R16 by `346e:0000`; drives `GUID_ConstantForce` on `DIJOFS_X` — steering on X, FFB via plain DirectInput, no SDK needed |
| [natpoh/cp2077-wheel-mod-moza](https://github.com/natpoh/cp2077-wheel-mod-moza) | Direct Wheel's Moza fork (Cyberpunk 2077) | Raw DirectInput8 instead of the Logitech SDK; tested on R5 and R3; throttle axis varies by setup (`lY` on some Moza vs Logitech's `lZ`); recommends 720° for Cyberpunk 2077 |
| [mikispike/DiRT5-MOZA-R5-Native-FFB-Fix](https://github.com/mikispike/DiRT5-MOZA-R5-Native-FFB-Fix) | DiRT 5 Moza FFB fix | Measured: R5 reports DirectInput type `0x18` (1STPERSON), not `0x16` (DRIVING); product GUID `{0004346E-...}`; with SR-P Lite on the base: throttle Z, brake Rz; native directional FFB works through plain DirectInput |
| [MOZA Racing SDK page](https://mozaracing.com/pages/sdk) | Vendor SDK | C++/C# SDK: six effectors (adds Inertia), 128-button HID data, steering angle/velocity/acceleration in degrees, device parameter control, calibration; supports R3–R25; docs in the ZIP (`docsEng/index.html`), [support thread](https://support.mozaracing.com/en/support/discussions/topics/70000509429) |
| [mozaracing.com/products/r12-wheelbase](https://mozaracing.com/products/r12-wheelbase), [wheel-base-r5](https://mozaracing.com/wheel-base-r5) | Vendor spec pages | R12 V2: max wheel rotation 90–2700°; R5 bundle: 2700°; USB 1000 Hz |
| [Pit House user manual](https://support.mozaracing.com/en/support/solutions/articles/70000625635-moza-pit-house-user-manual) | Vendor manual §3.1–3.2 | Mechanical centering strength, natural damping/friction/inertia are firmware-side and stack on top of game FFB |
| [Moza support: R5 Pro firmware](https://support.mozaracing.com/en/support/discussions/topics/70000509728) | User report | v1.2.10.13: persistent baseline resistance after repeated effect updates (soft restart fixes); v1.2.11.9: friction/damper magnitude ~10% of prior firmware |
| [fenbyra/MW05-MOZA-DirectDrive](https://github.com/fenbyra/MW05-MOZA-DirectDrive) | Moza MOD for My Summer Car | ES wheel button table (0-based, agrees with DiRT5 mapping): A=0–3, D-pad 4–7, paddles 12/13 (right = upshift), N=18…P=31; uses SDK for axes but system DirectInput for buttons |
| [Ememas07/AZOM_TrackMaps controlmapper](https://github.com/Ememas07/AZOM_TrackMaps/blob/main/docs/controlmapper.md) | SimHub-adjacent tooling | Moza base can enumerate as two DirectInput devices (one synthesized); deduplicated |
| [Forza forums: R5 reversed FFB](https://forums.forza.net/t/moza-r5-force-feedback-is-reversed-when-turning-left/765295), [openOMSI #2376](https://github.com/openOMSI-org/openOMSI/issues/2376) | User reports | Inverted FFB on Moza via DirectInput; fix: invert force direction |
| [r/moza: Pit House 2700°](https://www.reddit.com/r/moza/comments/1abi7ag/moza_pithouse_updated_steering_deegres_angle) | Community report | Pit House 1.2.4.17 raised the angle cap from 2000° to 2700° |
| [JacKeTUs/linux-steering-wheels](https://github.com/JacKeTUs/linux-steering-wheels), [JacKeTUs/universal-pidff #7](https://github.com/JacKeTUs/universal-pidff/issues/7) | Linux wheel support list | R9 (v1/v2/v3) = `346e:0002`; Moza devices can define >80 buttons; SDL may not whitelist the base (`SDL_JOYSTICK_WHEEL_DEVICES=0x346e/0x0004`) |

# Fanatec sources

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [gotzl/hid-fanatecff](https://github.com/gotzl/hid-fanatecff) | Linux Fanatec driver | Known devices: CSL Elite `0e03` (PC)/`0005` (PS4), ClubSport V2 `0001`, V2.5 `0004`, Podium DD1 `0006`/DD2 `0007`, CSL Elite Pedals `6204`, CSL Loadcell `6205`/`6206` (experimental), ClubSport Pedals V3 `183b`; "every wheel registers two IDs"; [issue #13](https://github.com/gotzl/hid-fanatecff/issues/13) (`0eb7:0004` for V1.1) |
| [jackhumbert/custom_game_controller](https://github.com/jackhumbert/custom_game_controller) | CP2077 wheel mod | Configures the *second* enumerated device for `0eb7:0020`; Windows.Gaming.Input axis example on a CSL DD: 0 steering, 1 clutch, 2 throttle, 5 brake, pedals released at max (not DirectInput order — measure) |
| [Fanatec help: SDK access](https://help.fanatec.com/hc/en-us/articles/30312122625553-How-do-I-activate-the-RevLEDs-or-flag-LEDs-on-my-wheel) | Vendor help | SDK exists but is developer-gated (LEDs/displays/telemetry use); [CSL Elite 1080° mechanical limit](https://help.fanatec.com/hc/en-us/articles/30312091294481) |
| [Fanatec CSL DD product page](https://www.fanatec.com/us/en/explorer/products/racing-wheels-wheel-bases/csl-dd-qr2l/) | Vendor spec | SEN 90°–2520°, default AUTO |
| [Fanatec forum: CSL DD not detected](https://forum.fanatec.com/topic/8476-fanatec-csl-dd-not-being-detected-no-fanatec-device-found/) | User thread | Mode colors: red PC, yellow PC Compatibility, green Xbox |
| [iRacing controller setup](https://support.iracing.com/support/solutions/articles/31000133335-controller-setup-and-calibration) | Vendor support doc | Fanatec bases visible as "Fanatec Wheel" in Windows game controllers (DirectInput path) |
| [padforge.org supported devices](https://padforge.org/docs/devices/supported/), [keymap.io BeamNG guide](https://keymap.io/guides/beamng-drive-wheel-settings/) | Pedal/tool references | `0eb7:6204` CSL Elite Pedals as its own device |
| [BongiornoTexas gist](https://gist.github.com/BuongiornoTexas/cdc2226a2b6b6caf5ed2f33ee44f02fc) | CP2077 user notes | Fanatec pedals PID `6205` in Device Manager hardware IDs |
| [eksimracing OpenSR](https://www.eksimracing.org/opensr/) | Community SDK mirror | Fanatec SDK version 4.06 in the wild |

# Thrustmaster sources

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [Kimplul/hid-tmff2](https://github.com/Kimplul/hid-tmff2) | Linux Thrustmaster FFB driver | T300 RS PS3 `b66e`/PS4 `b66d`/GT `b66f`; T-GT II reuses the T300 PID ([README](https://github.com/Kimplul/hid-tmff2), [issue #55](https://github.com/Kimplul/hid-tmff2/issues/55)); T598 listed as supported but no PID published; TM's FFB is a proprietary HID dialect on Linux |
| [FH1-ReImagined playing docs](https://github.com/FH1-ReImagined/ForzaHorizon1-ReImagined/blob/main/docs/playing.md) | Game mod docs | TX `044f:b669`, TS-PC `b689`, TS-XW `b692` |
| [Thrustmaster T598 setup guide](https://www.thrustmaster.com/en-us/news/setup-t598-the-complete-guide-to-mastering-your-steering-wheel/) | Vendor guide | T598 rotation user-selectable 180–1080° incl. Auto |
| [Thrustmaster support](https://support.thrustmaster.com/en/product/t598x-en) | Vendor support site | Only drivers/firmware/manuals — no public SDK found (absence, not a positive statement) |
| [techradar wheel comparison](https://www.techradar.com/news/best-racing-wheel-logitech-vs-thrustmaster-vs-fanatec-vs-hori), [simracerpro](https://simracerpro.net/the-best-xbox-series-x-s-steering-wheels/) | Retail comparisons | T300RS/TX/TS-PC/TS-XW/T818 1080°; T248 900° |

# Simagic and VNM sources

| Source | What it documents | Extracted specs |
| --- | --- | --- |
| [JacKeTUs/simagic-ff](https://github.com/JacKeTUs/simagic-ff) | Linux Simagic FFB driver | Post-firmware-159 bases dropped the PID descriptor, hence the out-of-tree driver; Alpha series `0483:0522` |
| [VNM Direct Drive Xtreme product page](https://vnmsimulation.com/product/vnm-direct-drive-xtreme-32-nm), [simline listing](https://simline.eu/en/vnm-direct-drive-bases/vnm-direct-drive-xtreme-32nm-wheelbase), [Boosted Media review](https://boostedmedia.net/sim-racing/hardware-reviews/vnm/vnm-direct-drive-wheelbase-review/) | Vendor/review specs | "DirectInput FFB" plus a telemetry-FFB API; TIC blends the two |
| [VNM SimCenter docs](https://docs.vnmsimulation.com/devices/latest/direct-drive-config.html) | Vendor config software | Configuration tool for VNM bases |

# Method for IDs no source lists

1. Windows Device Manager → device → Properties → Details → **Hardware Ids** (`USB\VID_XXXX&PID_XXXX`), in every mode/switch position.
2. `task probe -- --list` (prints VID:PID hex, force-feedback flag, profile per attached controller).
3. The plugin log, once per load (`task plugin:log`), hex and decimal.

Axis indices, button numbers and force sign per model need measuring with `task probe` regardless of what these sources say — see [Adding hardware support](../contributing/hardware.md).
