# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Decode Dryverpunk `DRVL` v2 binary troubleshooting captures (`.drvp`).

Library usage:
    from scripts.drvp_decode import load, summarize, decode_record

    dump = load("telemetry-1796340000.drvp")
    print(dump.metadata)
    print(summarize(dump))
    for pkt in dump.packets:
        ...

CLI usage:
    uv run scripts/drvp_decode.py [FILE] [--format summary|json|jsonl|csv]
                                         [--every N] [--limit N] [--samples N]
                                         [--all-mods] [--dir CET_MOD_DIR]

If FILE is omitted, loads the newest `telemetry-*.drvp` in `--dir` (default: current
directory; `task telemetry:decode` passes the game's CET mod folder).
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import struct
import sys
from collections import Counter
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

FILE_MAGIC = b"DRVL"
CONTAINER_VERSION = 2
RECORD_LEN = 240

GRAVITY = 9.81
WHEELS = ("fl", "fr", "rl", "rr")
AXES = ("X", "Y", "Z", "Rx", "Ry", "Rz", "S0", "S1")

FFB_CUES = {
    0: "none",
    1: "front_buzz",
    2: "rear_rumble",
    3: "wheelspin",
    4: "thump",
    5: "stall",
    6: "limiter",
    7: "road",
    8: "shift",
    9: "engine",
}

FFB_GATES = {
    0: "open",
    1: "no_wheel",
    2: "unfocused",
    3: "not_driving",
    4: "watchdog",
    5: "killed",
    6: "paused",
}

# Bit order matches `dryverpunk_core::ffb::Category`.
FFB_CATEGORIES = (
    "aligning",
    "soft_lock",
    "impact",
    "spring",
    "damper",
    "friction",
    "front_buzz",
    "rear_rumble",
    "wheelspin",
    "thump",
    "road",
    "stall",
    "engine",
    "shift",
    "limiter",
    "centering",
)

# Bit order matches `XINPUT_GAMEPAD_*`.
PAD_BUTTONS = (
    (0x0001, "DPadUp"),
    (0x0002, "DPadDown"),
    (0x0004, "DPadLeft"),
    (0x0008, "DPadRight"),
    (0x0010, "Start"),
    (0x0020, "Back"),
    (0x0040, "LThumb"),
    (0x0080, "RThumb"),
    (0x0100, "LB"),
    (0x0200, "RB"),
    (0x1000, "A"),
    (0x2000, "B"),
    (0x4000, "X"),
    (0x8000, "Y"),
)

# Bit order matches `dryverpunk_core::telemetry_export::dump_format::game_action`: the game's
# own input actions (bits 0..10) and Dryverpunk's hotkeys acting (bits 13..15).
GAME_ACTIONS = (
    (0, "Handbrake"),
    (1, "VehicleHorn"),
    (2, "CycleLights"),
    (3, "Exit"),
    (4, "ToggleVehCamera"),
    (5, "VehicleCameraReset"),
    (6, "VehicleInverseCameraToggle"),
    (7, "HoldAutodrive"),
    (8, "EnterCombatMode"),
    (9, "VehicleSiren"),
    (10, "VehicleInsideWheel"),
    (13, "Dryverpunk:FfbKill"),
    (14, "Dryverpunk:GearboxToggle"),
    (15, "Dryverpunk:Record"),
)

_HEADER_STRUCT = struct.Struct("<4sHHI")
_RECORD_STRUCT = struct.Struct(
    "<IHBBBbbB"  # 0..12: timestamp_ms, flags, flat_tires, ffb_cue, ffb_gate, gear, shifter_gear, reserved
    "fff"  # 12..24: speed, rpm, distance_m
    "fff"  # 24..36: accel_local[right, up, forward]
    "fff"  # 36..48: vel_local[right, up, forward]
    "f"  # 48..52: yaw_rate
    "fff"  # 52..64: yaw, pitch, roll
    "fff"  # 64..76: world_pos[x, y, z]
    "ff"  # 76..84: wheel_slip, body_slip
    "ff"  # 84..92: steer_deg, road_wheel_deg
    "ffff"  # 92..108: damper_force[4]
    "HHHH"  # 108..116: suspension_01mm[4]
    "BBBB"  # 116..120: surface_rumble[4]
    "HHHH"  # 120..128: throttle, brake, clutch, handbrake
    "hHHH"  # 128..136: steer, wheel_pov, pad_buttons, xinput_buttons
    "HHHH"  # 136..144: ffb_active_mask, ffb_fade, ffb_vib_hz_x10, ffb_vibration
    "hhhhhh"  # 144..156: ffb_force, aligning, impact, soft_lock, centering, speed_damper
    "HHH"  # 156..162: ffb_spring, damper, friction
    "HHHHHHHHH"  # 162..180: ffb_front_buzz..ffb_limiter (9 cues)
    "IIII"  # 180..196: wheel_buttons[4]
    "hhhhhhhh"  # 196..212: wheel_axes[8]
    "BBhhhhHH"  # 212..226: xinput_lt, rt, lx, ly, rx, ry, rumble_l, rumble_r
    "hhh"  # 226..232: ext_pedal_axes[3]
    "HHhH"  # 232..240: game_accelerate, game_decelerate, game_turn, game_actions
)

assert _RECORD_STRUCT.size == RECORD_LEN


@dataclass
class Dump:
    """Decoded contents of a `.drvp` v2 troubleshooting capture."""

    path: Path | None
    container_version: int
    metadata: dict[str, Any]
    packets: list[dict[str, Any]]
    trailing_bytes: int = 0


def gear_label(gear: int) -> str:
    """Format Dryverpunk gear (`0`=R, `-1`=N, `-2`=none, `1..`=forward) for humans."""
    if gear == -2:
        return "none"
    if gear == 0:
        return "R"
    if gear < 0:
        return "N"
    return str(gear)


def _wheel_dict(values: tuple[float, ...] | list[float], digits: int = 4) -> dict[str, float]:
    return {w: round(v, digits) for w, v in zip(WHEELS, values, strict=True)}


def _decode_pad_mask(mask: int) -> list[str]:
    return [name for bit, name in PAD_BUTTONS if mask & bit]


def _decode_wheel_buttons(words: tuple[int, int, int, int]) -> list[int]:
    held: list[int] = []
    for wi, word in enumerate(words):
        if word == 0:
            continue
        base = wi * 32
        for bit in range(32):
            if word & (1 << bit):
                held.append(base + bit)
    return held


def _decode_game_actions(mask: int) -> list[str]:
    if mask == 0:
        return []
    return [name for bit, name in GAME_ACTIONS if mask & (1 << bit)]


def _decode_ffb_active(mask: int) -> list[str]:
    return [name for i, name in enumerate(FFB_CATEGORIES) if mask & (1 << i)]


def decode_record(data: bytes | memoryview, vehicle_meta: dict[str, Any] | None = None) -> dict[str, Any]:
    """Decode one 240-byte `DRVL` v2 record into a dict."""
    if len(data) != RECORD_LEN:
        raise ValueError(f"expected {RECORD_LEN} bytes for DRVL v2 record, got {len(data)}")
    u = _RECORD_STRUCT.unpack(data)
    veh = vehicle_meta or {}
    rpm_idle = float(veh.get("rpm_idle", 0.0) or 0.0)
    rpm_max = float(veh.get("rpm_max", 0.0) or 0.0)
    gear_count = int(veh.get("gear_count", 0) or 0)
    mass_kg = float(veh.get("mass_kg", 0.0) or 0.0)
    # Non-finite values are written as JSON null, for a whole list or one entry.
    tire_radius = [float(x or 0.0) for x in (veh.get("tire_radius_m") or [0.0, 0.0, 0.0, 0.0])]
    susp_max = [float(x or 0.0) for x in (veh.get("suspension_max_travel_m") or [0.0, 0.0, 0.0, 0.0])]

    timestamp_ms = u[0]
    flags = u[1]
    flat_tires = u[2]
    ffb_cue = u[3]
    ffb_gate = u[4]
    gear = u[5]
    shifter_gear = u[6]
    # u[7] reserved

    speed, rpm, distance_m = u[8], u[9], u[10]
    ax, ay, az = u[11], u[12], u[13]
    vx, vy, vz = u[14], u[15], u[16]
    yaw_rate = u[17]
    yaw, pitch, roll = u[18], u[19], u[20]
    wx, wy, wz = u[21], u[22], u[23]
    wheel_slip, body_slip = u[24], u[25]
    steer_deg, road_wheel_deg = u[26], u[27]
    damper_force = u[28:32]
    susp_m = [v / 10_000.0 for v in u[32:36]]
    susp_norm = [(m / mx if mx > 0.0 else 0.0) for m, mx in zip(susp_m, susp_max, strict=True)]
    wheel_rad_s = [(speed / r if r > 0.0 else 0.0) for r in tire_radius]
    surface_rumble = [v / 255.0 for v in u[36:40]]

    throttle, brake, clutch, handbrake = (v / 65535.0 for v in u[40:44])
    steer = u[44] / 32767.0
    wheel_pov = u[45]
    pad_buttons = u[46]
    xinput_buttons = u[47]

    ffb_active_mask = u[48]
    ffb_fade = u[49] / 65535.0
    ffb_vib_hz = u[50] / 10.0
    ffb_vibration = u[51] / 65535.0
    ffb_force, ffb_aligning, ffb_impact, ffb_soft_lock, ffb_centering, ffb_speed_damper = (
        v / 32767.0 for v in u[52:58]
    )
    ffb_spring, ffb_damper, ffb_friction = (v / 65535.0 for v in u[58:61])
    (
        ffb_front_buzz,
        ffb_rear_rumble,
        ffb_wheelspin,
        ffb_thump,
        ffb_road,
        ffb_stall,
        ffb_engine,
        ffb_shift,
        ffb_limiter,
    ) = (v / 65535.0 for v in u[61:70])

    wheel_buttons_words = u[70:74]
    wheel_axes = u[74:82]
    xinput_lt, xinput_rt = u[82], u[83]
    xinput_lx, xinput_ly, xinput_rx, xinput_ry = u[84], u[85], u[86], u[87]
    xinput_rumble_l, xinput_rumble_r = u[88], u[89]
    ext_pedal_axes = u[90:93]
    game_accelerate, game_decelerate = u[93] / 65535.0, u[94] / 65535.0
    game_turn = u[95] / 32767.0
    game_actions_mask = u[96]

    ffb_effects = {
        "aligning": round(ffb_aligning, 4),
        "soft_lock": round(ffb_soft_lock, 4),
        "impact": round(ffb_impact, 4),
        "centering": round(ffb_centering, 4),
        "speed_damper": round(ffb_speed_damper, 4),
        "spring": round(ffb_spring, 4),
        "damper": round(ffb_damper, 4),
        "friction": round(ffb_friction, 4),
        "front_buzz": round(ffb_front_buzz, 4),
        "rear_rumble": round(ffb_rear_rumble, 4),
        "wheelspin": round(ffb_wheelspin, 4),
        "thump": round(ffb_thump, 4),
        "road": round(ffb_road, 4),
        "stall": round(ffb_stall, 4),
        "engine": round(ffb_engine, 4),
        "shift": round(ffb_shift, 4),
        "limiter": round(ffb_limiter, 4),
    }

    return {
        "active": bool(flags & (1 << 0)),
        "in_air": bool(flags & (1 << 1)),
        "stalled": bool(flags & (1 << 2)),
        "bike": bool(flags & (1 << 3)),
        "contact": {w: bool(flags & (1 << (4 + i))) for i, w in enumerate(WHEELS)},
        "window_focused": bool(flags & (1 << 8)),
        "input_captured": bool(flags & (1 << 9)),
        "ffb_clipped": bool(flags & (1 << 10)),
        "xinput_real_pad": bool(flags & (1 << 11)),
        "ext_handbrake_active": bool(flags & (1 << 12)),
        "game_input_valid": bool(flags & (1 << 13)),
        "timestamp_ms": timestamp_ms,
        "rpm": round(rpm, 1),
        "rpm_idle": round(rpm_idle, 1),
        "rpm_max": round(rpm_max, 1),
        "gear": gear,
        "gear_label": gear_label(gear),
        "shifter_gear": shifter_gear,
        "shifter_gear_label": gear_label(shifter_gear),
        "gear_count": gear_count,
        "speed_mps": round(speed, 3),
        "speed_kmh": round(speed * 3.6, 2),
        "distance_m": round(distance_m, 2),
        "throttle": round(throttle, 4),
        "brake": round(brake, 4),
        "clutch": round(clutch, 4),
        "handbrake": round(handbrake, 4),
        "steer": round(steer, 4),
        "steer_deg": round(steer_deg, 2),
        "road_wheel_deg": round(road_wheel_deg, 2),
        "accel_mps2": {"right": round(ax, 3), "up": round(ay, 3), "forward": round(az, 3)},
        "g_force": {"lat": round(ax / GRAVITY, 3), "vert": round(ay / GRAVITY, 3), "long": round(az / GRAVITY, 3)},
        "vel_mps": {"right": round(vx, 3), "up": round(vy, 3), "forward": round(vz, 3)},
        "yaw_rate_rad_s": round(yaw_rate, 4),
        "yaw_rate_deg_s": round(math.degrees(yaw_rate), 2),
        "orientation_rad": {"yaw": round(yaw, 4), "pitch": round(pitch, 4), "roll": round(roll, 4)},
        "world_pos_m": {"x": round(wx, 3), "y": round(wy, 3), "z": round(wz, 3)},
        "wheel_slip": round(wheel_slip, 3),
        "body_slip_deg": round(math.degrees(body_slip), 2),
        "suspension_norm": _wheel_dict(susp_norm, 4),
        "suspension_m": _wheel_dict(susp_m, 4),
        "wheel_rad_s": _wheel_dict(wheel_rad_s, 2),
        "surface_rumble": _wheel_dict(surface_rumble, 3),
        "tire_radius_m": _wheel_dict(tire_radius, 4),
        "damper_force_n": _wheel_dict(damper_force, 1),
        "mass_kg": round(mass_kg, 1),
        "flat_tires": flat_tires,
        "ffb_gate": ffb_gate,
        "ffb_gate_name": FFB_GATES.get(ffb_gate, f"unknown({ffb_gate})"),
        "ffb_cue": ffb_cue,
        "ffb_cue_name": FFB_CUES.get(ffb_cue, f"unknown({ffb_cue})"),
        "ffb_fade": round(ffb_fade, 4),
        "ffb_force": round(ffb_force, 4),
        "ffb_vibration": round(ffb_vibration, 4),
        "ffb_vibration_hz": round(ffb_vib_hz, 1),
        "ffb_active_mask": ffb_active_mask,
        "ffb_active_effects": _decode_ffb_active(ffb_active_mask),
        "ffb_effects": ffb_effects,
        "wheel_buttons": _decode_wheel_buttons(wheel_buttons_words),
        "wheel_axes": dict(zip(AXES, wheel_axes, strict=True)),
        "wheel_pov": None if wheel_pov == 0xFFFF else round(wheel_pov / 100.0, 1),
        "ext_pedal_axes": {
            "throttle": ext_pedal_axes[0],
            "brake": ext_pedal_axes[1],
            "clutch": ext_pedal_axes[2],
        },
        "pad_buttons": _decode_pad_mask(pad_buttons),
        "xinput": {
            "buttons": _decode_pad_mask(xinput_buttons),
            "lt": xinput_lt,
            "rt": xinput_rt,
            "lx": xinput_lx,
            "ly": xinput_ly,
            "rx": xinput_rx,
            "ry": xinput_ry,
            "rumble_l": round(xinput_rumble_l / 65535.0, 4),
            "rumble_r": round(xinput_rumble_r / 65535.0, 4),
        },
        "game_input": {
            "accelerate": round(game_accelerate, 4),
            "decelerate": round(game_decelerate, 4),
            "turn": round(game_turn, 4),
        },
        "game_actions": _decode_game_actions(game_actions_mask),
    }


def load_bytes(raw: bytes, path: Path | None = None) -> Dump:
    """Parse a `.drvp` v2 capture from raw bytes."""
    if len(raw) < _HEADER_STRUCT.size:
        raise ValueError(f"file too short ({len(raw)} bytes) for DRVL header")
    magic, container_version, record_bytes, meta_len = _HEADER_STRUCT.unpack_from(raw, 0)
    if magic != FILE_MAGIC:
        raise ValueError(f"bad file magic {magic!r} (expected {FILE_MAGIC!r})")
    if container_version != CONTAINER_VERSION:
        raise ValueError(f"unsupported container version {container_version} (expected {CONTAINER_VERSION})")
    if record_bytes != RECORD_LEN:
        raise ValueError(f"unexpected record_bytes {record_bytes} (expected {RECORD_LEN})")
    body_start = _HEADER_STRUCT.size + meta_len
    if len(raw) < body_start:
        raise ValueError(f"truncated metadata: expected {meta_len} bytes, have {len(raw) - _HEADER_STRUCT.size}")

    metadata = json.loads(raw[_HEADER_STRUCT.size : body_start].decode("utf-8"))
    vehicle_meta = metadata.get("vehicle", {})
    view = memoryview(raw)[body_start:]
    count, trailing = divmod(len(view), record_bytes)
    packets = [decode_record(view[i * record_bytes : (i + 1) * record_bytes], vehicle_meta) for i in range(count)]
    return Dump(
        path=path,
        container_version=container_version,
        metadata=metadata,
        packets=packets,
        trailing_bytes=trailing,
    )


def load(path: str | Path) -> Dump:
    """Load and decode a `.drvp` v2 capture file from disk."""
    p = Path(path)
    return load_bytes(p.read_bytes(), path=p)


def summarize(dump: Dump) -> dict[str, Any]:
    """Compute a structured troubleshooting summary of a decoded drive."""
    pkts = dump.packets
    if not pkts:
        return {"packets": 0, "duration_s": 0.0, "trailing_bytes": dump.trailing_bytes}

    t0 = pkts[0]["timestamp_ms"]
    t1 = pkts[-1]["timestamp_ms"]
    duration_s = max(0.0, (t1 - t0) / 1000.0)
    actual_hz = (len(pkts) - 1) / duration_s if duration_s > 0 and len(pkts) > 1 else 0.0

    active_pkts = [p for p in pkts if p["active"]]
    drive = active_pkts or pkts

    speeds_kmh = [abs(p["speed_kmh"]) for p in drive]
    rpms = [p["rpm"] for p in drive]
    lat_g = [p["g_force"]["lat"] for p in drive]
    long_g = [p["g_force"]["long"] for p in drive]
    slips = [p["wheel_slip"] for p in drive]

    gears = Counter(p["gear_label"] for p in drive)
    shifter_gears = Counter(p["shifter_gear_label"] for p in drive)
    cues = Counter(p["ffb_cue_name"] for p in drive)
    gates = Counter(p["ffb_gate_name"] for p in drive)

    wheel_btn_counts: Counter[int] = Counter()
    pad_btn_counts: Counter[str] = Counter()
    xinput_btn_counts: Counter[str] = Counter()
    action_counts: Counter[str] = Counter()
    for p in drive:
        wheel_btn_counts.update(p["wheel_buttons"])
        pad_btn_counts.update(p["pad_buttons"])
        xinput_btn_counts.update(p["xinput"]["buttons"])
        action_counts.update(p["game_actions"])

    wheel_axis_ranges = {
        axis: {
            "min": min(p["wheel_axes"][axis] for p in drive),
            "max": max(p["wheel_axes"][axis] for p in drive),
        }
        for axis in AXES
    }

    effect_names = list(drive[0]["ffb_effects"].keys())
    ffb_effects_summary = {}
    for name in effect_names:
        vals = [p["ffb_effects"][name] for p in drive]
        nonzero = sum(1 for v in vals if abs(v) > 1e-4)
        peak = max(vals, key=abs)
        ffb_effects_summary[name] = {
            "active_packets": nonzero,
            "peak": round(peak, 4),
        }

    susp_m = {
        w: {
            "min": round(min(p["suspension_m"][w] for p in drive), 4),
            "avg": round(sum(p["suspension_m"][w] for p in drive) / len(drive), 4),
            "max": round(max(p["suspension_m"][w] for p in drive), 4),
        }
        for w in WHEELS
    }

    return {
        "packets": len(pkts),
        "active_packets": len(active_pkts),
        "duration_s": round(duration_s, 2),
        "effective_hz": round(actual_hz, 1),
        "distance_m": round(max(p["distance_m"] for p in drive), 1),
        "speed_kmh": {
            "max": round(max(speeds_kmh), 1),
            "avg": round(sum(speeds_kmh) / len(speeds_kmh), 1),
        },
        "rpm": {"min": round(min(rpms), 0), "max": round(max(rpms), 0)},
        "g_force": {
            "lat_min": round(min(lat_g), 2),
            "lat_max": round(max(lat_g), 2),
            "long_min": round(min(long_g), 2),
            "long_max": round(max(long_g), 2),
        },
        "wheel_slip_max": round(max(slips), 2),
        "gear_packet_counts": dict(sorted(gears.items())),
        "shifter_gear_packet_counts": dict(sorted(shifter_gears.items())),
        "in_air_packets": sum(1 for p in drive if p["in_air"]),
        "stalled_packets": sum(1 for p in drive if p["stalled"]),
        "ffb_gate_packet_counts": dict(gates.most_common()),
        "ffb_cue_packet_counts": dict(cues.most_common()),
        "ffb_force_peak": round(max((p["ffb_force"] for p in drive), key=abs), 4),
        "ffb_clipped_packets": sum(1 for p in drive if p["ffb_clipped"]),
        "ffb_effects": ffb_effects_summary,
        "wheel_button_packet_counts": {str(k): v for k, v in sorted(wheel_btn_counts.items())},
        "wheel_axis_ranges": wheel_axis_ranges,
        "pad_button_packet_counts": dict(pad_btn_counts.most_common()),
        "xinput_real_pad_packets": sum(1 for p in drive if p["xinput_real_pad"]),
        "xinput_button_packet_counts": dict(xinput_btn_counts.most_common()),
        "xinput_rumble_peak": {
            "left": round(max(p["xinput"]["rumble_l"] for p in drive), 4),
            "right": round(max(p["xinput"]["rumble_r"] for p in drive), 4),
        },
        "game_action_packet_counts": dict(action_counts.most_common()),
        "input_captured_packets": sum(1 for p in drive if p["input_captured"]),
        "game_input_peak": {
            "accelerate": round(max(p["game_input"]["accelerate"] for p in drive), 4),
            "decelerate": round(max(p["game_input"]["decelerate"] for p in drive), 4),
            "turn": round(max(abs(p["game_input"]["turn"]) for p in drive), 4),
        },
        "suspension_m": susp_m,
        "trailing_bytes": dump.trailing_bytes,
    }


def _dev_type(device: dict[str, Any]) -> str:
    """DirectInput device type (0x16 driving, 0x18 first person); older dumps have only `driving`."""
    if "dev_type" in device:
        return f", type=0x{device['dev_type']:02X}"
    if "driving" in device:
        return f", driving={device['driving']}"
    return ""


def _fmt_mod_list(entries: list[dict[str, Any]]) -> str:
    if not entries:
        return "none"
    parts = []
    for e in entries:
        ver = e.get("version")
        parts.append(f"{e['name']} ({ver})" if ver else str(e["name"]))
    return ", ".join(parts)


def format_markdown(dump: Dump, sample_rows: int = 10, all_mods: bool = False) -> str:
    """Render a troubleshooting Markdown report of system, mods, hardware, inputs, FFB and frames."""
    meta = dump.metadata
    veh = meta.get("vehicle", {})
    env = meta.get("environment") or {}
    sys_info = env.get("system") or {}
    mods = env.get("mods") or {}
    hw = meta.get("hardware") or {}
    settings = meta.get("settings") or {}
    stats = summarize(dump)
    started = meta.get("started_unix", 0)
    started_iso = datetime.fromtimestamp(started, tz=UTC).strftime("%Y-%m-%d %H:%M:%S UTC") if started else "unknown"

    lines = [
        f"# Dryverpunk Troubleshooting Capture ({dump.path.name if dump.path else 'memory'})",
        "",
        "## Game & System",
        (
            f"- **Recorded:** {started_iso} | Dryverpunk `{meta.get('dryverpunk_version', 'unknown')}` "
            f"(DRVL v{dump.container_version}, {meta.get('record_bytes', RECORD_LEN)} B/rec, target {meta.get('rate_hz')} Hz)"
        ),
    ]
    if env:
        exe_ver = env.get("exe_product_version") or env.get("exe_file_version") or "unknown"
        if (
            env.get("exe_file_version")
            and env.get("exe_product_version")
            and env["exe_file_version"] != env["exe_product_version"]
        ):
            exe_ver = f"{env['exe_product_version']} (file {env['exe_file_version']})"
        lines.append(f"- **Game:** `{env.get('exe_name', 'unknown')}` `{exe_ver}`")
        gpus = sys_info.get("gpus") or []
        gpu_str = (
            ", ".join(f"{g['name']} ({g['vram_mb']} MiB, {g['vendor_id']}:{g['device_id']})" for g in gpus)
            if gpus
            else "unknown"
        )
        ram_gb = round((sys_info.get("ram_mb", 0) or 0) / 1024.0, 1)
        lines.append(
            f"- **System:** {sys_info.get('os', 'unknown')} | {sys_info.get('cpu', 'unknown')} "
            f"({sys_info.get('logical_cores', 0)} threads) | {ram_gb} GiB RAM"
        )
        lines.append(f"- **GPU:** {gpu_str}")

    if mods:
        lines.extend(
            [
                "",
                "## Installed Mods",
                f"- **RED4ext ({len(mods.get('red4ext', []))}):** {_fmt_mod_list(mods.get('red4ext', []))}",
                f"- **ASI ({len(mods.get('asi', []))}):** {_fmt_mod_list(mods.get('asi', []))}",
                f"- **CET ({len(mods.get('cet', []))}):** {_fmt_mod_list(mods.get('cet', []))}",
                f"- **Redscript ({len(mods.get('redscript', []))}):** {', '.join(mods.get('redscript', [])) or 'none'}",
                f"- **TweakXL ({len(mods.get('tweaks', []))}):** {', '.join(mods.get('tweaks', [])) or 'none'}",
                f"- **REDmod ({len(mods.get('redmod', []))}):** {_fmt_mod_list(mods.get('redmod', []))}",
            ]
        )
        archives = mods.get("archives", [])
        archives_total = mods.get("archives_total", len(archives))
        if archives:
            shown = archives if all_mods else archives[:30]
            extra = (
                ""
                if len(shown) >= archives_total
                else f" ... (+{archives_total - len(shown)} more; use --all-mods or --format json)"
            )
            lines.append(f"- **Archives ({archives_total}):** {', '.join(shown)}{extra}")
        else:
            lines.append("- **Archives (0):** none")

    if hw:
        lines.extend(["", "## Hardware & Mapping"])
        wheel = hw.get("wheel")
        if wheel:
            lines.append(
                f"- **Wheel:** {wheel['name']} (`{wheel['vid']}:{wheel['pid']}`, FFB={wheel['force_feedback']}"
                f"{_dev_type(wheel)})"
            )
        else:
            lines.append("- **Wheel:** none")
        mapping = hw.get("mapping")
        if mapping:
            lines.append(
                f"- **Mapping ({mapping.get('profile')}"
                f"{' (unverified)' if mapping.get('verified') is False else ''}):** {mapping.get('rotation_deg')} deg, "
                f"axes steer={mapping.get('steer_axis')} thr={mapping.get('throttle_axis')} "
                f"brk={mapping.get('brake_axis')} clu={mapping.get('clutch_axis')}, "
                f"force_sign={mapping.get('force_sign')}, "
                f"shifter_rev_btn={mapping.get('shifter_reverse_button')}, "
                f"shifter_1st_btn={mapping.get('shifter_first_gear_button')}, "
                f"handbrake_btn={mapping.get('handbrake_button')}, "
                f"paddles={mapping.get('upshift_button')}/{mapping.get('downshift_button')}"
            )
        if hw.get("separate_pedals"):
            sp = hw["separate_pedals"]
            lines.append(f"- **Separate pedals:** {sp['name']} (`{sp['vid']}:{sp['pid']}`)")
        if hw.get("external_handbrake"):
            hb = hw["external_handbrake"]
            lines.append(f"- **External handbrake:** {hb['name']} (`{hb['vid']}:{hb['pid']}`)")
        vr = hw.get("vr") or {}
        xi = hw.get("xinput") or {}
        lines.append(
            f"- **VR:** detected={vr.get('detected')} stereo={vr.get('stereo_active')} "
            f"cabin_lock={vr.get('cabin_lock_active')} | "
            f"**XInput:** hooked={xi.get('hooked')} real_pad={xi.get('real_pad_connected')}"
        )
        devices = hw.get("devices") or []
        if devices:
            dev_list = ", ".join(
                f"{d['name']} ({d['vid']}:{d['pid']}{' FFB' if d['force_feedback'] else ''}{_dev_type(d)})"
                for d in devices
            )
            lines.append(f"- **All DirectInput devices ({len(devices)}):** {dev_list}")

    if settings:
        key_highlights = (
            "general.enabled",
            "ffb.enabled",
            "ffb.gain",
            "steer.range_deg",
            "gearbox.manual",
            "gearbox.shift_mode",
            "gearbox.strict_clutch",
            "wheel.shifter_reverse_button",
            "wheel.shifter_first_gear_button",
            "wheel.clutch_as_brake",
            "pedals.enabled",
            "handbrake.enabled",
            "vr.enabled",
            "debug.enabled",
        )
        summary_pairs = [f"`{k}={settings[k]}`" for k in key_highlights if k in settings]
        fx_off = [k.removeprefix("ffb.fx.") for k, v in settings.items() if k.startswith("ffb.fx.") and v == "0"]
        lines.extend(["", "## Key Settings"])
        lines.append(f"- {', '.join(summary_pairs)}")
        if fx_off:
            lines.append(f"- **Disabled FFB effects:** {', '.join(sorted(fx_off))}")

    lines.extend(
        [
            "",
            "## Vehicle & Drive Summary",
            f"- **Vehicle:** {veh.get('name') or '(unnamed)'} (`{veh.get('record') or 'unknown'}`)"
            + (" [motorcycle]" if veh.get("bike") else ""),
            (
                f"- **Mass / RPM / Gears:** {veh.get('mass_kg')} kg | RPM {veh.get('rpm_idle')}–{veh.get('rpm_max')} | "
                f"{veh.get('gear_count')} forward gears | max lock {veh.get('max_wheel_turn_deg')} deg"
            ),
            (
                f"- **Frames:** {stats['packets']} total ({stats.get('active_packets', 0)} active), "
                f"{stats['duration_s']} s (~{stats.get('effective_hz', 0)} Hz), {stats.get('distance_m', 0)} m"
            ),
        ]
    )

    if stats["packets"] > 0:
        susp_parts = [f"{w.upper()} {v['min']}/{v['avg']}/{v['max']}" for w, v in stats["suspension_m"].items()]
        lines.extend(
            [
                f"- **Speed:** max {stats['speed_kmh']['max']} km/h, avg {stats['speed_kmh']['avg']} km/h | **RPM:** {stats['rpm']['min']:.0f}–{stats['rpm']['max']:.0f}",
                (
                    f"- **G-force:** lat [{stats['g_force']['lat_min']}, {stats['g_force']['lat_max']}] g, "
                    f"long [{stats['g_force']['long_min']}, {stats['g_force']['long_max']}] g | **Max slip:** {stats['wheel_slip_max']}"
                ),
                f"- **Game gears:** {stats['gear_packet_counts']} | **Raw H-shifter:** {stats['shifter_gear_packet_counts']}",
                f"- **Airborne / Stalled:** {stats['in_air_packets']} / {stats['stalled_packets']} pkts",
                f"- **Suspension min/avg/max (m):** {', '.join(susp_parts)}",
                "",
                "## Input Activity (DirectInput / XInput / Keys)",
                f"- **DirectInput wheel buttons held:** {stats['wheel_button_packet_counts'] or 'none'}",
                "- **DirectInput wheel axis ranges:** "
                + (
                    ", ".join(
                        f"{a} [{r['min']}..{r['max']}]"
                        for a, r in stats["wheel_axis_ranges"].items()
                        if r["min"] != 0 or r["max"] != 0
                    )
                    or "none"
                ),
                f"- **Injected pad buttons:** {stats['pad_button_packet_counts'] or 'none'}",
                (
                    f"- **Real XInput pad:** {stats['xinput_real_pad_packets']} pkts | buttons: {stats['xinput_button_packet_counts'] or 'none'} | "
                    f"rumble peak L={stats['xinput_rumble_peak']['left']:.3f} R={stats['xinput_rumble_peak']['right']:.3f}"
                ),
                (
                    f"- **Game input ({stats['input_captured_packets']} captured pkts):** actions: "
                    f"{stats['game_action_packet_counts'] or 'none'} | peaks accel={stats['game_input_peak']['accelerate']:.2f} "
                    f"decel={stats['game_input_peak']['decelerate']:.2f} |turn|={stats['game_input_peak']['turn']:.2f}"
                ),
                "",
                "## Force Feedback Breakdown",
                (
                    f"- **Gate:** {stats['ffb_gate_packet_counts']} | **Peak output force:** {stats['ffb_force_peak']:+.3f} | "
                    f"**Clipped:** {stats['ffb_clipped_packets']} pkts"
                ),
                f"- **Winning vibration cues:** {stats['ffb_cue_packet_counts']}",
                "| Effect | Active pkts | Peak value |",
                "| --- | ---: | ---: |",
            ]
        )
        for name, info in stats["ffb_effects"].items():
            if info["active_packets"] > 0:
                lines.append(f"| `{name}` | {info['active_packets']} | {info['peak']:+.4f} |")

    if dump.trailing_bytes:
        lines.append(f"- **Warning:** {dump.trailing_bytes} trailing bytes at EOF (incomplete final record)")

    if sample_rows > 0 and dump.packets:
        step = max(1, len(dump.packets) // sample_rows)
        picked = dump.packets[::step][:sample_rows]
        lines.extend(
            [
                "",
                f"## Sample Frames (every {step} pkts, showing {len(picked)})",
                "| t (s) | gear | shf | km/h | thr | brk | steer | ffb | cue | btns | actions |",
                "| ---: | :---: | :---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |",
            ]
        )
        t0 = dump.packets[0]["timestamp_ms"]
        for p in picked:
            t_s = (p["timestamp_ms"] - t0) / 1000.0
            btns = ",".join(str(b) for b in p["wheel_buttons"]) or "-"
            actions = ",".join(p["game_actions"]) or "-"
            lines.append(
                f"| {t_s:.2f} | {p['gear_label']} | {p['shifter_gear_label']} | {p['speed_kmh']:.1f} | "
                f"{p['throttle']:.2f} | {p['brake']:.2f} | {p['steer']:+.2f} | "
                f"{p['ffb_force']:+.2f} | {p['ffb_cue_name']} | {btns} | {actions} |"
            )

    return "\n".join(lines) + "\n"


def _flatten_packet(pkt: dict[str, Any]) -> dict[str, Any]:
    """Flatten nested dicts and lists into CSV columns."""
    flat: dict[str, Any] = {}
    for k, v in pkt.items():
        if isinstance(v, dict):
            for sub_k, sub_v in v.items():
                if isinstance(sub_v, list):
                    flat[f"{k}_{sub_k}"] = ";".join(str(x) for x in sub_v)
                else:
                    flat[f"{k}_{sub_k}"] = sub_v
        elif isinstance(v, list):
            flat[k] = ";".join(str(x) for x in v)
        else:
            flat[k] = v
    return flat


def _find_latest(search_dir: Path) -> Path:
    candidates = sorted(search_dir.glob("telemetry-*.drvp"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not candidates:
        raise FileNotFoundError(f"no telemetry-*.drvp files found in {search_dir}")
    return candidates[0]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Decode Dryverpunk DRVL v2 .drvp troubleshooting captures.")
    parser.add_argument("file", nargs="?", type=Path, help="Path to a .drvp file (default: newest in --dir)")
    parser.add_argument("--dir", type=Path, default=Path("."), help="Directory to search when FILE is omitted")
    parser.add_argument(
        "--format",
        choices=("summary", "json", "jsonl", "csv"),
        default="summary",
        help="Output format (default: summary)",
    )
    parser.add_argument("--every", type=int, default=1, help="Keep every Nth record (for json/jsonl/csv)")
    parser.add_argument("--limit", type=int, default=0, help="Max records to emit (0 = all, for json/jsonl/csv)")
    parser.add_argument("--samples", type=int, default=12, help="Number of sample rows in summary table")
    parser.add_argument("--all-mods", action="store_true", help="List every .archive filename in summary format")
    parser.add_argument("-o", "--output", type=Path, help="Write output to file instead of stdout")
    args = parser.parse_args(argv)

    try:
        path = args.file if args.file is not None else _find_latest(args.dir)
        dump = load(path)
    except (OSError, ValueError, KeyError, json.JSONDecodeError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    step = max(1, args.every)
    pkts = dump.packets[::step]
    if args.limit > 0:
        pkts = pkts[: args.limit]

    out_stream = args.output.open("w", encoding="utf-8", newline="") if args.output else sys.stdout
    try:
        if args.format == "summary":
            out_stream.write(format_markdown(dump, sample_rows=args.samples, all_mods=args.all_mods))
        elif args.format == "json":
            payload = {
                "file": str(dump.path) if dump.path else None,
                "container_version": dump.container_version,
                "metadata": dump.metadata,
                "summary": summarize(dump),
                "packets": pkts,
            }
            json.dump(payload, out_stream, indent=2)
            out_stream.write("\n")
        elif args.format == "jsonl":
            out_stream.write(json.dumps({"type": "metadata", **dump.metadata}) + "\n")
            for idx, pkt in enumerate(pkts):
                out_stream.write(json.dumps({"type": "packet", "index": idx * step, **pkt}) + "\n")
        elif args.format == "csv" and pkts:
            rows = [_flatten_packet(p) for p in pkts]
            writer = csv.DictWriter(out_stream, fieldnames=list(rows[0].keys()), lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    finally:
        if args.output:
            out_stream.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
