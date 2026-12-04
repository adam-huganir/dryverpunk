# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Decode Dryverpunk `dryverpunk-debug` binary telemetry captures (`.drvp`).

Library usage:
    from scripts.drvp_decode import load, summarize, decode_packet

    dump = load("telemetry-1796340000.drvp")
    print(dump.metadata)
    print(summarize(dump))
    for pkt in dump.packets:
        ...

CLI usage:
    uv run scripts/drvp_decode.py [FILE] [--format summary|json|jsonl|csv]
                                         [--every N] [--limit N] [--samples N]
                                         [--dir CET_MOD_DIR]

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
CONTAINER_VERSION = 1
PACKET_MAGIC = b"DRVP"
PROTOCOL_NAME = "dryverpunk-debug"
PROTOCOL_VERSION = 1
PACKET_LEN = 236

GRAVITY = 9.81
WHEELS = ("fl", "fr", "rl", "rr")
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

_HEADER_STRUCT = struct.Struct("<4sHHI")
_PACKET_STRUCT = struct.Struct(
    "<4sHH"  # magic, version, packet_len
    "II"  # flags, timestamp_ms
    "fff"  # rpm_max, rpm_idle, rpm
    "fff"  # accel_local[right, up, forward]
    "fff"  # vel_local[right, up, forward]
    "f"  # yaw_rate
    "fff"  # yaw, pitch, roll
    "ffff"  # suspension_norm[4]
    "ffff"  # suspension_meters[4]
    "ffff"  # wheel_rotation_rad_s[4]
    "ffff"  # surface_rumble[4]
    "ff"  # wheel_slip, body_slip
    "fff"  # world_pos[x, y, z]
    "ff"  # speed, distance_m
    "fffff"  # throttle, brake, clutch, handbrake, steer
    "i"  # gear
    "i"  # gear_count
    "fff"  # steer_deg, road_wheel_deg, mass
    "ffff"  # tire_radius[4]
    "ffff"  # damper_force[4]
    "BBH"  # flat_tires, ffb_cue, reserved
)

assert _PACKET_STRUCT.size == PACKET_LEN


@dataclass
class Dump:
    """Decoded contents of a `.drvp` telemetry capture."""

    path: Path | None
    container_version: int
    metadata: dict[str, Any]
    packets: list[dict[str, Any]]
    trailing_bytes: int = 0


def gear_label(gear: int) -> str:
    """Format Dryverpunk gear (`0`=R, `-1`=N, `1..`=forward) for humans."""
    if gear == 0:
        return "R"
    if gear < 0:
        return "N"
    return str(gear)


def _wheel_dict(values: tuple[float, ...], digits: int = 4) -> dict[str, float]:
    return {w: round(v, digits) for w, v in zip(WHEELS, values, strict=True)}


def decode_packet(data: bytes | memoryview) -> dict[str, Any]:
    """Decode one 236-byte `dryverpunk-debug` v1 (`DRVP`) packet into a dict."""
    if len(data) != PACKET_LEN:
        raise ValueError(f"expected {PACKET_LEN} bytes for {PROTOCOL_NAME} packet, got {len(data)}")
    u = _PACKET_STRUCT.unpack(data)
    magic, version, pkt_len = u[0], u[1], u[2]
    if magic != PACKET_MAGIC:
        raise ValueError(f"bad packet magic {magic!r} (expected {PACKET_MAGIC!r})")
    if version != PROTOCOL_VERSION:
        raise ValueError(f"unsupported packet version {version} (expected {PROTOCOL_VERSION})")
    if pkt_len != PACKET_LEN:
        raise ValueError(f"packet_len mismatch: header says {pkt_len}, buffer is {len(data)}")

    flags = u[3]
    timestamp_ms = u[4]
    rpm_max, rpm_idle, rpm = u[5], u[6], u[7]
    ax, ay, az = u[8], u[9], u[10]
    vx, vy, vz = u[11], u[12], u[13]
    yaw_rate = u[14]
    yaw, pitch, roll = u[15], u[16], u[17]
    susp_norm = u[18:22]
    susp_m = u[22:26]
    wheel_rad_s = u[26:30]
    surface_rumble = u[30:34]
    wheel_slip, body_slip = u[34], u[35]
    wx, wy, wz = u[36], u[37], u[38]
    speed, distance_m = u[39], u[40]
    throttle, brake, clutch, handbrake, steer = u[41], u[42], u[43], u[44], u[45]
    gear, gear_count = u[46], u[47]
    steer_deg, road_wheel_deg, mass = u[48], u[49], u[50]
    tire_radius = u[51:55]
    damper_force = u[55:59]
    flat_tires, ffb_cue = u[59], u[60]

    return {
        "protocol": PROTOCOL_NAME,
        "active": bool(flags & (1 << 0)),
        "in_air": bool(flags & (1 << 1)),
        "stalled": bool(flags & (1 << 2)),
        "bike": bool(flags & (1 << 3)),
        "contact": {w: bool(flags & (1 << (4 + i))) for i, w in enumerate(WHEELS)},
        "timestamp_ms": timestamp_ms,
        "rpm": round(rpm, 1),
        "rpm_idle": round(rpm_idle, 1),
        "rpm_max": round(rpm_max, 1),
        "gear": gear,
        "gear_label": gear_label(gear),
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
        "mass_kg": round(mass, 1),
        "flat_tires": flat_tires,
        "ffb_cue": ffb_cue,
        "ffb_cue_name": FFB_CUES.get(ffb_cue, f"unknown({ffb_cue})"),
    }


def load_bytes(raw: bytes, path: Path | None = None) -> Dump:
    """Parse a `.drvp` capture from raw bytes."""
    if len(raw) < _HEADER_STRUCT.size:
        raise ValueError(f"file too short ({len(raw)} bytes) for DRVL header")
    magic, container_version, _reserved, meta_len = _HEADER_STRUCT.unpack_from(raw, 0)
    if magic != FILE_MAGIC:
        raise ValueError(f"bad file magic {magic!r} (expected {FILE_MAGIC!r})")
    if container_version != CONTAINER_VERSION:
        raise ValueError(f"unsupported container version {container_version} (expected {CONTAINER_VERSION})")
    body_start = _HEADER_STRUCT.size + meta_len
    if len(raw) < body_start:
        raise ValueError(f"truncated metadata: expected {meta_len} bytes, have {len(raw) - _HEADER_STRUCT.size}")

    metadata = json.loads(raw[_HEADER_STRUCT.size : body_start].decode("utf-8"))
    protocol = str(metadata.get("protocol", ""))
    if protocol not in (PROTOCOL_NAME, "dryverpunk_debug"):
        raise ValueError(f"unsupported protocol {protocol!r} (expected {PROTOCOL_NAME!r})")
    packet_bytes = int(metadata.get("packet_bytes", PACKET_LEN))
    if packet_bytes != PACKET_LEN:
        raise ValueError(f"unexpected packet_bytes {packet_bytes} (expected {PACKET_LEN})")

    view = memoryview(raw)[body_start:]
    count, trailing = divmod(len(view), packet_bytes)
    packets = [decode_packet(view[i * packet_bytes : (i + 1) * packet_bytes]) for i in range(count)]
    return Dump(
        path=path,
        container_version=container_version,
        metadata=metadata,
        packets=packets,
        trailing_bytes=trailing,
    )


def load(path: str | Path) -> Dump:
    """Load and decode a `.drvp` capture file from disk."""
    p = Path(path)
    return load_bytes(p.read_bytes(), path=p)


def summarize(dump: Dump) -> dict[str, Any]:
    """Compute a structured summary of a decoded drive (ideal for humans and LLMs)."""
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
    cues = Counter(p["ffb_cue_name"] for p in drive)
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
        "rpm": {
            "min": round(min(rpms), 0),
            "max": round(max(rpms), 0),
        },
        "g_force": {
            "lat_min": round(min(lat_g), 2),
            "lat_max": round(max(lat_g), 2),
            "long_min": round(min(long_g), 2),
            "long_max": round(max(long_g), 2),
        },
        "wheel_slip_max": round(max(slips), 2),
        "gear_packet_counts": dict(sorted(gears.items())),
        "in_air_packets": sum(1 for p in drive if p["in_air"]),
        "stalled_packets": sum(1 for p in drive if p["stalled"]),
        "ffb_cue_packet_counts": dict(cues.most_common()),
        "suspension_m": susp_m,
        "trailing_bytes": dump.trailing_bytes,
    }


def format_markdown(dump: Dump, sample_rows: int = 10) -> str:
    """Render a concise Markdown report of car metadata, drive statistics and sample frames."""
    meta = dump.metadata
    veh = meta.get("vehicle", {})
    stats = summarize(dump)
    started = meta.get("started_unix", 0)
    started_iso = datetime.fromtimestamp(started, tz=UTC).strftime("%Y-%m-%d %H:%M:%S UTC") if started else "unknown"

    lines = [
        f"# Dryverpunk Telemetry Capture ({dump.path.name if dump.path else 'memory'})",
        "",
        "## Capture & Vehicle",
        f"- **Vehicle:** {veh.get('name') or '(unnamed)'} (`{veh.get('record') or 'unknown'}`)"
        + (" [motorcycle]" if veh.get("bike") else ""),
        f"- **Recorded:** {started_iso} | Dryverpunk `{meta.get('dryverpunk_version', 'unknown')}`",
        (
            f"- **Protocol:** `{meta.get('protocol')}` v{meta.get('protocol_version')} "
            f"({meta.get('packet_bytes')} B/pkt, target {meta.get('rate_hz')} Hz)"
        ),
        (
            f"- **Mass / RPM / Gears:** {veh.get('mass_kg')} kg | RPM {veh.get('rpm_idle')}–{veh.get('rpm_max')} | "
            f"{veh.get('gear_count')} forward gears | max lock {veh.get('max_wheel_turn_deg')} deg"
        ),
        f"- **Axles (front, rear m):** {veh.get('axles_m')}",
        f"- **Tire radius (FL/FR/RL/RR m):** {veh.get('tire_radius_m')}",
        f"- **Suspension max travel (FL/FR/RL/RR m):** {veh.get('suspension_max_travel_m')}",
        "",
        "## Drive Summary",
        (
            f"- **Frames:** {stats['packets']} total ({stats.get('active_packets', 0)} active), "
            f"{stats['duration_s']} s (~{stats.get('effective_hz', 0)} Hz), {stats.get('distance_m', 0)} m"
        ),
    ]
    if stats["packets"] > 0:
        susp_parts = [f"{w.upper()} {v['min']}/{v['avg']}/{v['max']}" for w, v in stats["suspension_m"].items()]
        lines.extend(
            [
                f"- **Speed:** max {stats['speed_kmh']['max']} km/h, avg {stats['speed_kmh']['avg']} km/h",
                f"- **RPM:** {stats['rpm']['min']:.0f}–{stats['rpm']['max']:.0f}",
                (
                    f"- **G-force:** lat [{stats['g_force']['lat_min']}, {stats['g_force']['lat_max']}] g, "
                    f"long [{stats['g_force']['long_min']}, {stats['g_force']['long_max']}] g"
                ),
                f"- **Max wheel slip:** {stats['wheel_slip_max']} | **Gears:** {stats['gear_packet_counts']}",
                f"- **Airborne / Stalled:** {stats['in_air_packets']} / {stats['stalled_packets']} pkts",
                f"- **FFB cues:** {stats['ffb_cue_packet_counts']}",
                f"- **Suspension travel min/avg/max (m):** {', '.join(susp_parts)}",
            ]
        )
    if dump.trailing_bytes:
        lines.append(f"- **Warning:** {dump.trailing_bytes} trailing bytes at EOF (incomplete final packet)")

    if sample_rows > 0 and dump.packets:
        step = max(1, len(dump.packets) // sample_rows)
        picked = dump.packets[::step][:sample_rows]
        lines.extend(
            [
                "",
                f"## Sample Frames (every {step} pkts, showing {len(picked)})",
                "| t (s) | gear | km/h | rpm | thr | brk | steer | lat g | long g | slip | cue |",
                "| ---: | :---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |",
            ]
        )
        t0 = dump.packets[0]["timestamp_ms"]
        for p in picked:
            t_s = (p["timestamp_ms"] - t0) / 1000.0
            lines.append(
                f"| {t_s:.2f} | {p['gear_label']} | {p['speed_kmh']:.1f} | {p['rpm']:.0f} | "
                f"{p['throttle']:.2f} | {p['brake']:.2f} | {p['steer']:+.2f} | "
                f"{p['g_force']['lat']:+.2f} | {p['g_force']['long']:+.2f} | "
                f"{p['wheel_slip']:.2f} | {p['ffb_cue_name']} |"
            )

    return "\n".join(lines) + "\n"


def _flatten_packet(pkt: dict[str, Any]) -> dict[str, Any]:
    """Flatten nested dicts (wheels, vectors) into `key_subkey` columns for CSV export."""
    flat: dict[str, Any] = {}
    for k, v in pkt.items():
        if isinstance(v, dict):
            for sub_k, sub_v in v.items():
                flat[f"{k}_{sub_k}"] = sub_v
        else:
            flat[k] = v
    return flat


def _find_latest(search_dir: Path) -> Path:
    candidates = sorted(search_dir.glob("telemetry-*.drvp"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not candidates:
        raise FileNotFoundError(f"no telemetry-*.drvp files found in {search_dir}")
    return candidates[0]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Decode Dryverpunk dryverpunk-debug .drvp captures.")
    parser.add_argument("file", nargs="?", type=Path, help="Path to a .drvp file (default: newest in --dir)")
    parser.add_argument("--dir", type=Path, default=Path("."), help="Directory to search when FILE is omitted")
    parser.add_argument(
        "--format",
        choices=("summary", "json", "jsonl", "csv"),
        default="summary",
        help="Output format (default: summary)",
    )
    parser.add_argument("--every", type=int, default=1, help="Keep every Nth packet (for json/jsonl/csv)")
    parser.add_argument("--limit", type=int, default=0, help="Max packets to emit (0 = all, for json/jsonl/csv)")
    parser.add_argument("--samples", type=int, default=12, help="Number of sample rows in summary table")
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
            out_stream.write(format_markdown(dump, sample_rows=args.samples))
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
