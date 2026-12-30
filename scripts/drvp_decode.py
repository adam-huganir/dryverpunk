# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Decode Dryverpunk `.drvp` v3 recordings (docs/design/drvp-format.md).

A recording holds streams that describe themselves: row streams (`frame`, the game tick; and
whatever else the plugin records) and event streams. This decoder reads any stream from its
schema; the summary knows the `frame` stream's channels by name and skips any it lacks.

Library usage:
    from scripts.drvp_decode import load

    rec = load("telemetry-1796340000.drvp")
    frame = rec.streams["frame"]
    print(rec.metadata, frame.columns["speed"][:10])

CLI usage:
    uv run scripts/drvp_decode.py [FILE] [--format summary|json|jsonl|csv] [--stream NAME]
                                         [--every N] [--limit N] [--samples N]
                                         [--all-mods] [--dir CET_MOD_DIR] [--self-test]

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
import zlib
from collections import Counter
from collections.abc import Iterator
from dataclasses import dataclass, field
from datetime import UTC, datetime
from itertools import accumulate
from operator import xor
from pathlib import Path
from typing import Any

FILE_MAGIC = b"DRVP"
VERSION = 3

CHUNK_META = 1
CHUNK_SCHEMA = 2
CHUNK_BLOCK = 3
CHUNK_EVENT = 4
CHUNK_END = 5

STRINGS_STREAM = 0
GRAVITY = 9.81
WHEELS = ("fl", "fr", "rl", "rr")

# Bytes per value in a row, by channel type.
WIDTHS = {
    "bool": 1,
    "u8": 1,
    "i8": 1,
    "q8": 1,
    "enum": 1,
    "u16": 2,
    "i16": 2,
    "q16": 2,
    "qs16": 2,
    "bits16": 2,
    "str": 2,
    "u32": 4,
    "i32": 4,
    "f32": 4,
    "bits32": 4,
    "u64": 8,
}
SIGNED = {"i8", "i16", "i32", "qs16"}


@dataclass
class Channel:
    name: str
    type: str
    unit: str = ""
    desc: str = ""
    scale: float = 1.0
    offset: float = 0.0
    labels: list[str] = field(default_factory=list)

    @property
    def width(self) -> int:
        return WIDTHS[self.type]

    @classmethod
    def from_json(cls, c: dict[str, Any]) -> Channel:
        return cls(
            name=c["name"],
            type=c["type"],
            unit=c.get("unit", ""),
            desc=c.get("desc", ""),
            scale=float(c.get("scale") or 1.0),
            offset=float(c.get("offset") or 0.0),
            labels=list(c.get("labels", [])),
        )


@dataclass
class Stream:
    id: int
    name: str
    kind: str
    desc: str
    channels: list[Channel]
    # Row streams: the row times (µs since the file opened) and one list per channel.
    t_us: list[int] = field(default_factory=list)
    columns: dict[str, list[Any]] = field(default_factory=dict)
    # Event streams: one dict per event, with `t_us`.
    events: list[dict[str, Any]] = field(default_factory=list)

    def __len__(self) -> int:
        return len(self.t_us) if self.kind == "rows" else len(self.events)

    def channel(self, name: str) -> Channel | None:
        return next((c for c in self.channels if c.name == name), None)

    def rows(self) -> list[dict[str, Any]]:
        """Row dicts (`t_s` first), with enums as labels and bitmasks as lists of names."""
        names = [c.name for c in self.channels]
        cols = [_present(c, self.columns[c.name]) for c in self.channels]
        return [
            {"t_s": round(t / 1e6, 6), **dict(zip(names, vals, strict=True))}
            for t, vals in zip(self.t_us, zip(*cols, strict=True) if cols else [()] * len(self.t_us), strict=True)
        ]


@dataclass
class Recording:
    path: Path | None
    metadata: dict[str, Any]
    streams: dict[str, Stream]
    end: dict[str, Any] | None
    unknown_chunks: int = 0

    @property
    def complete(self) -> bool:
        return self.end is not None


def _varint(data: bytes | memoryview, pos: int) -> tuple[int, int]:
    value = shift = 0
    while True:
        if pos >= len(data):
            raise ValueError("truncated varint")
        b = data[pos]
        pos += 1
        value |= (b & 0x7F) << shift
        if not b & 0x80:
            return value, pos
        shift += 7


def _to_signed(v: int, bits: int) -> int:
    return v - (1 << bits) if v >= 1 << (bits - 1) else v


def _typed(ch: Channel, raw: list[int]) -> list[Any]:
    """Raw unsigned values of a channel to its natural values (str ids stay ids)."""
    t = ch.type
    bits = ch.width * 8
    if t == "bool":
        return [bool(v) for v in raw]
    if t == "f32":
        return list(struct.unpack(f"<{len(raw)}f", struct.pack(f"<{len(raw)}I", *raw)))
    if t == "q8" or t == "q16":
        nan = (1 << bits) - 1
        return [math.nan if v == nan else v / ch.scale + ch.offset for v in raw]
    if t == "qs16":
        return [math.nan if v == 0x8000 else _to_signed(v, 16) / ch.scale for v in raw]
    if t in SIGNED:
        return [_to_signed(v, bits) for v in raw]
    return raw


def _present(ch: Channel, values: list[Any]) -> list[Any]:
    """Values for output: enum labels, bit name lists, NaN as None, rounded floats."""
    if ch.type == "enum":
        return [ch.labels[v] if v < len(ch.labels) else v for v in values]
    if ch.type in ("bits16", "bits32"):
        return [[ch.labels[i] if i < len(ch.labels) and ch.labels[i] else str(i) for i in _bits(v)] for v in values]
    if ch.type in ("f32", "q8", "q16", "qs16"):
        return [None if math.isnan(v) else round(v, 6) for v in values]
    return values


def _bits(mask: int) -> list[int]:
    return [i for i in range(mask.bit_length()) if mask >> i & 1]


def _decode_block(stream: Stream, payload: bytes, n: int) -> None:
    data = zlib.decompress(payload)
    pos = 0
    cols: list[tuple[str, int, Channel | None]] = [("t", 8, None)] + [(c.name, c.width, c) for c in stream.channels]
    for name, width, ch in cols:
        if ch is not None and ch.type == "bool":
            packed = data[pos : pos + (n + 7) // 8]
            pos += len(packed)
            deltas = [(packed[r >> 3] >> (r & 7)) & 1 for r in range(n)]
            raw = list(accumulate(deltas, xor))
        else:
            planes = [data[pos + b * n : pos + (b + 1) * n] for b in range(width)]
            if any(len(p) != n for p in planes):
                raise ValueError(f"block of stream {stream.name} is short")
            pos += width * n
            deltas = list(planes[0])
            for b in range(1, width):
                deltas = [d | (v << (8 * b)) for d, v in zip(deltas, planes[b], strict=True)]
            if ch is not None and ch.type == "f32":
                raw = list(accumulate(deltas, xor))
            else:
                mask = (1 << (8 * width)) - 1
                raw = list(accumulate(deltas, lambda a, d, m=mask: (a + d) & m))
        if ch is None:
            stream.t_us.extend(raw)
        else:
            stream.columns[name].extend(_typed(ch, raw))


def _decode_event(stream: Stream, t_us: int, data: bytes) -> dict[str, Any]:
    out: dict[str, Any] = {"t_us": t_us}
    pos = 0
    for ch in stream.channels:
        if ch.type in ("str", "bytes"):
            n, pos = _varint(data, pos)
            raw = bytes(data[pos : pos + n])
            pos += n
            out[ch.name] = raw.decode("utf-8", "replace") if ch.type == "str" else raw.hex()
            continue
        w = ch.width
        v = int.from_bytes(data[pos : pos + w], "little")
        pos += w
        value = _typed(ch, [v])[0]
        out[ch.name] = _present(ch, [value])[0]
    return out


def chunks(raw: bytes) -> Iterator[tuple[int, memoryview]]:
    """Each chunk's kind and payload. A file cut short ends at its last whole chunk."""
    if raw[:4] != FILE_MAGIC:
        raise ValueError(f"bad file magic {raw[:4]!r} (expected {FILE_MAGIC!r}; older captures need an older decoder)")
    version = struct.unpack_from("<H", raw, 4)[0]
    if version != VERSION:
        raise ValueError(f"unsupported .drvp version {version} (expected {VERSION})")
    pos = 6
    while pos < len(raw):
        kind = raw[pos]
        try:
            length, start = _varint(raw, pos + 1)
        except ValueError:
            return
        if start + length > len(raw):
            return
        yield kind, memoryview(raw)[start : start + length]
        pos = start + length


def load_bytes(raw: bytes, path: Path | None = None) -> Recording:
    """Parse a `.drvp` v3 recording. A file cut short decodes up to its last whole chunk."""
    by_id: dict[int, Stream] = {}
    metadata: dict[str, Any] = {}
    end = None
    unknown = 0
    strings: dict[int, str] = {0: ""}
    for kind, payload in chunks(raw):
        if kind == CHUNK_META:
            metadata = json.loads(bytes(payload).decode("utf-8"))
        elif kind == CHUNK_SCHEMA:
            s = json.loads(bytes(payload).decode("utf-8"))
            channels = [Channel.from_json(c) for c in s["channels"]]
            stream = Stream(s["id"], s["name"], s["kind"], s.get("desc", ""), channels)
            stream.columns = {c.name: [] for c in channels}
            by_id[stream.id] = stream
        elif kind == CHUNK_BLOCK:
            sid, p = _varint(payload, 0)
            n, p = _varint(payload, p)
            if sid in by_id:
                _decode_block(by_id[sid], bytes(payload[p:]), n)
        elif kind == CHUNK_EVENT:
            sid, p = _varint(payload, 0)
            t_us, p = _varint(payload, p)
            if sid == STRINGS_STREAM:
                sid_str = int.from_bytes(payload[p : p + 2], "little")
                n, q = _varint(payload, p + 2)
                strings[sid_str] = bytes(payload[q : q + n]).decode("utf-8", "replace")
            elif sid in by_id:
                by_id[sid].events.append(_decode_event(by_id[sid], t_us, bytes(payload[p:])))
        elif kind == CHUNK_END:
            end = json.loads(bytes(payload).decode("utf-8"))
        else:
            unknown += 1
    for stream in by_id.values():
        for ch in stream.channels:
            if ch.type == "str" and stream.kind == "rows":
                stream.columns[ch.name] = [strings.get(v, f"?{v}") for v in stream.columns[ch.name]]
    streams = {s.name: s for s in by_id.values() if s.id != STRINGS_STREAM}
    return Recording(path=path, metadata=metadata, streams=streams, end=end, unknown_chunks=unknown)


def load(path: str | Path) -> Recording:
    """Load and decode a `.drvp` recording from disk."""
    p = Path(path)
    return load_bytes(p.read_bytes(), path=p)


def gear_label(gear: int | str) -> str:
    """A gear for humans: a label as recorded, or an older file's number (`0`=R, `-1`=N,
    `-2`=none, `1..`=forward)."""
    if isinstance(gear, str):
        return gear
    if gear == -2:
        return "none"
    if gear == 0:
        return "R"
    if gear < 0:
        return "N"
    return str(gear)


def _finite(values: list[float]) -> list[float]:
    return [v for v in values if not math.isnan(v)]


def _median(values: list[float]) -> float:
    vals = sorted(values)
    return vals[len(vals) // 2] if vals else 0.0


def _peak(values: list[float]) -> float:
    vals = _finite(values)
    return max(vals, key=abs) if vals else 0.0


FFB_EFFECTS = (
    "aligning",
    "counter_steer",
    "pull",
    "wobble",
    "heave",
    "torque_steer",
    "soft_lock",
    "impact",
    "centering",
    "speed_damper",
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
    "brake",
    "lockup",
    "grind",
)


def summarize(rec: Recording) -> dict[str, Any]:
    """A structured troubleshooting summary: every stream's size, then the `frame` stream's drive."""
    out: dict[str, Any] = {
        "complete": rec.complete,
        "streams": {
            name: {"kind": s.kind, "count": len(s), "channels": len(s.channels)} for name, s in rec.streams.items()
        },
    }
    if rec.end:
        out["dropped"] = rec.end.get("dropped", 0)
    frame = rec.streams.get("frame")
    if frame is None or not frame.t_us:
        out["frames"] = 0
        return out
    cols = frame.columns
    n = len(frame.t_us)
    duration_s = (frame.t_us[-1] - frame.t_us[0]) / 1e6
    idx = [i for i in range(n) if cols.get("active", [True] * n)[i]] or list(range(n))

    def col(name: str, default: Any = 0.0) -> list[Any]:
        values = cols.get(name)
        return [values[i] for i in idx] if values is not None else [default] * len(idx)

    def gear_labels(name: str, default: int) -> list[str]:
        ch = frame.channel(name)
        values = _present(ch, col(name)) if ch is not None else col(name, default)
        return [gear_label(g) for g in values]

    def counts(name: str) -> dict[str, int]:
        ch = frame.channel(name)
        if ch is None:
            return {}
        return dict(Counter(_present(ch, col(name))).most_common())

    def bit_counts(name: str) -> dict[str, int]:
        ch = frame.channel(name)
        if ch is None:
            return {}
        c: Counter[str] = Counter()
        for names in _present(ch, col(name, 0)):
            c.update(names)
        return dict(c.most_common())

    speeds = [abs(v) * 3.6 for v in _finite(col("speed"))] or [0.0]
    rpms = _finite(col("rpm")) or [0.0]
    lat_g = [v / GRAVITY for v in _finite(col("accel_right"))] or [0.0]
    long_g = [v / GRAVITY for v in _finite(col("accel_forward"))] or [0.0]
    wheel_buttons: Counter[str] = Counter()
    for words in zip(*(col(f"wheel_buttons_{i}", 0) for i in range(4)), strict=True):
        for w, word in enumerate(words):
            wheel_buttons.update(str(w * 32 + b) for b in _bits(word))
    axes = {}
    for ch in frame.channels:
        if ch.name.startswith("wheel_axes_"):
            vals = col(ch.name, 0)
            if any(vals):
                axes[ch.name.removeprefix("wheel_axes_")] = {"min": min(vals), "max": max(vals)}
    susp = {}
    for w in WHEELS:
        vals = _finite(col(f"suspension_{w}")) or [0.0]
        susp[w] = {"min": round(min(vals), 4), "avg": round(sum(vals) / len(vals), 4), "max": round(max(vals), 4)}
    effects = {}
    for name in FFB_EFFECTS:
        vals = _finite(col(f"ffb_{name}"))
        active = sum(1 for v in vals if abs(v) > 1e-4)
        if active:
            effects[name] = {"active_frames": active, "peak": round(_peak(vals), 4)}

    out.update(
        {
            "frames": n,
            "active_frames": len(idx) if "active" in cols else n,
            "duration_s": round(duration_s, 2),
            "effective_hz": round((n - 1) / duration_s, 1) if duration_s > 0 else 0.0,
            "distance_m": round(max(_finite(col("distance_m")) or [0.0]), 1),
            "speed_kmh": {"max": round(max(speeds), 1), "avg": round(sum(speeds) / len(speeds), 1)},
            "rpm": {"min": round(min(rpms)), "max": round(max(rpms))},
            "g_force": {
                "lat_min": round(min(lat_g), 2),
                "lat_max": round(max(lat_g), 2),
                "long_min": round(min(long_g), 2),
                "long_max": round(max(long_g), 2),
            },
            "wheel_slip_max": round(max(_finite(col("wheel_slip")) or [0.0]), 2),
            "gear_frames": dict(sorted(Counter(gear_labels("gear", -1)).items())),
            "shifter_gear_frames": dict(sorted(Counter(gear_labels("shifter_gear", -2)).items())),
            "in_air_frames": sum(1 for v in col("in_air", False) if v),
            "stalled_frames": sum(1 for v in col("stalled", False) if v),
            "ffb_gate_frames": counts("ffb_gate"),
            "ffb_cue_frames": counts("ffb_cue"),
            "ffb_force_peak": round(_peak(col("ffb_force")), 4),
            "ffb_unclipped_peak": round(_peak(col("ffb_unclipped")), 4),
            "ffb_clipped_frames": sum(1 for v in col("ffb_clipped", False) if v),
            "ffb_effects": effects,
            "wheel_button_frames": dict(sorted(wheel_buttons.items(), key=lambda kv: int(kv[0]))),
            "wheel_axis_ranges": axes,
            "pad_button_frames": bit_counts("pad_buttons"),
            "xinput_real_pad_frames": sum(1 for v in col("xinput_real_pad", False) if v),
            "xinput_button_frames": bit_counts("xinput_buttons"),
            "xinput_rumble_peak": {
                "left": round(max(col("xinput_rumble_l", 0)) / 65535.0, 4),
                "right": round(max(col("xinput_rumble_r", 0)) / 65535.0, 4),
            },
            "game_action_frames": bit_counts("game_actions"),
            "input_captured_frames": sum(1 for v in col("input_captured", False) if v),
            "game_input_peak": {
                "accelerate": round(max(_finite(col("game_accelerate")) or [0.0]), 4),
                "decelerate": round(max(_finite(col("game_decelerate")) or [0.0]), 4),
                "turn": round(abs(_peak(col("game_turn"))), 4),
            },
            "suspension_m": susp,
        }
    )
    return out


def _dev_type(device: dict[str, Any]) -> str:
    """DirectInput device type (0x16 driving, 0x18 first person)."""
    return f", type=0x{device['dev_type']:02X}" if "dev_type" in device else ""


def _fmt_mod_list(entries: list[dict[str, Any]]) -> str:
    if not entries:
        return "none"
    return ", ".join(f"{e['name']} ({e['version']})" if e.get("version") else str(e["name"]) for e in entries)


def _md_environment(lines: list[str], rec: Recording, all_mods: bool) -> None:
    meta = rec.metadata
    env = meta.get("environment") or {}
    sys_info = env.get("system") or {}
    mods = env.get("mods") or {}
    recording = meta.get("recording") or {}
    started = recording.get("started_unix", 0)
    started_iso = datetime.fromtimestamp(started, tz=UTC).strftime("%Y-%m-%d %H:%M:%S UTC") if started else "unknown"
    lines += [
        "## Game & System",
        (
            f"- **Recorded:** {started_iso} | Dryverpunk `{recording.get('dryverpunk_version', 'unknown')}` "
            f"(.drvp v{VERSION}, frame target {recording.get('rate_hz')} Hz)"
        ),
    ]
    if not meta:
        lines.append("- **Metadata:** none (the recording closed before the car's data was ready)")
    if env:
        exe_ver = env.get("exe_product_version") or env.get("exe_file_version") or "unknown"
        if env.get("exe_file_version") and env.get("exe_product_version") != env.get("exe_file_version"):
            exe_ver = f"{env.get('exe_product_version')} (file {env['exe_file_version']})"
        lines.append(f"- **Game:** `{env.get('exe_name', 'unknown')}` `{exe_ver}`")
        gpus = sys_info.get("gpus") or []
        gpu_str = (
            ", ".join(f"{g['name']} ({g['vram_mb']} MiB, {g['vendor_id']}:{g['device_id']})" for g in gpus) or "unknown"
        )
        ram_gb = round((sys_info.get("ram_mb", 0) or 0) / 1024.0, 1)
        lines.append(
            f"- **System:** {sys_info.get('os', 'unknown')} | {sys_info.get('cpu', 'unknown')} "
            f"({sys_info.get('logical_cores', 0)} threads) | {ram_gb} GiB RAM"
        )
        lines.append(f"- **GPU:** {gpu_str}")
    if mods:
        lines += [
            "",
            "## Installed Mods",
            f"- **RED4ext ({len(mods.get('red4ext', []))}):** {_fmt_mod_list(mods.get('red4ext', []))}",
            f"- **ASI ({len(mods.get('asi', []))}):** {_fmt_mod_list(mods.get('asi', []))}",
            f"- **CET ({len(mods.get('cet', []))}):** {_fmt_mod_list(mods.get('cet', []))}",
            f"- **Redscript ({len(mods.get('redscript', []))}):** {', '.join(mods.get('redscript', [])) or 'none'}",
            f"- **TweakXL ({len(mods.get('tweaks', []))}):** {', '.join(mods.get('tweaks', [])) or 'none'}",
            f"- **REDmod ({len(mods.get('redmod', []))}):** {_fmt_mod_list(mods.get('redmod', []))}",
        ]
        archives = mods.get("archives", [])
        total = mods.get("archives_total", len(archives))
        shown = archives if all_mods else archives[:30]
        extra = "" if len(shown) >= total else f" ... (+{total - len(shown)} more; use --all-mods or --format json)"
        lines.append(f"- **Archives ({total}):** {', '.join(shown) or 'none'}{extra}")


def _md_hardware(lines: list[str], rec: Recording) -> None:
    hw = rec.metadata.get("hardware") or {}
    settings = rec.metadata.get("settings") or {}
    if hw:
        lines += ["", "## Hardware & Mapping"]
        wheel = hw.get("wheel")
        lines.append(
            f"- **Wheel:** {wheel['name']} (`{wheel['vid']}:{wheel['pid']}`, FFB={wheel['force_feedback']}"
            f"{_dev_type(wheel)})"
            if wheel
            else "- **Wheel:** none"
        )
        m = hw.get("mapping")
        if m:
            lines.append(
                f"- **Mapping ({m.get('profile')}{' (unverified)' if m.get('verified') is False else ''}):** "
                f"{m.get('rotation_deg')} deg, axes steer={m.get('steer_axis')} thr={m.get('throttle_axis')} "
                f"brk={m.get('brake_axis')} clu={m.get('clutch_axis')}, force_sign={m.get('force_sign')}, "
                f"shifter_rev_btn={m.get('shifter_reverse_button')}, "
                f"shifter_1st_btn={m.get('shifter_first_gear_button')}, handbrake_btn={m.get('handbrake_button')}, "
                f"paddles={m.get('upshift_button')}/{m.get('downshift_button')}"
            )
        for key, label in (("separate_pedals", "Separate pedals"), ("external_handbrake", "External handbrake")):
            if hw.get(key):
                d = hw[key]
                lines.append(f"- **{label}:** {d['name']} (`{d['vid']}:{d['pid']}`)")
        vr, xi = hw.get("vr") or {}, hw.get("xinput") or {}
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
        keys = (
            "general.enabled",
            "ffb.enabled",
            "ffb.gain",
            "steer.range_deg",
            "gearbox.manual",
            "gearbox.shift_mode",
            "gearbox.strict_clutch",
            "wheel.shifter_reverse",
            "wheel.shifter_first_gear",
            "wheel.throttle",
            "wheel.brake",
            "wheel.clutch",
            "wheel.clutch_as_brake",
            "handbrake.lever",
            "handbrake.gate",
            "vr.enabled",
            "debug.enabled",
        )
        pairs = [f"`{k}={settings[k]}`" for k in keys if k in settings]
        gearbox = [f"`{k}={v}`" for k, v in settings.items() if k.startswith("gearbox.") and k not in keys]
        fx_off = [k.removeprefix("ffb.fx.") for k, v in settings.items() if k.startswith("ffb.fx.") and v == "0"]
        lines += ["", "## Key Settings", f"- {', '.join(pairs)}"]
        if gearbox:
            lines.append(f"- **Gearbox:** {', '.join(gearbox)}")
        changes = rec.streams.get("setting")
        if changes is not None and changes.events:
            last = {e.get("key"): e.get("value") for e in changes.events}
            lines.append(
                "- **Changed during the drive (last value):** " + ", ".join(f"`{k}={v}`" for k, v in last.items())
            )
        if fx_off:
            lines.append(f"- **Disabled FFB effects:** {', '.join(sorted(fx_off))}")


def format_markdown(rec: Recording, sample_rows: int = 10, all_mods: bool = False) -> str:
    """A troubleshooting Markdown report: system, mods, hardware, streams, the drive, FFB and events."""
    name = rec.path.name if rec.path else "memory"
    lines = [f"# Dryverpunk Recording ({name})", ""]
    _md_environment(lines, rec, all_mods)
    _md_hardware(lines, rec)
    stats = summarize(rec)

    lines += ["", "## Streams"]
    for sname, s in stats["streams"].items():
        what = "rows" if s["kind"] == "rows" else "events"
        lines.append(f"- `{sname}`: {s['count']} {what}, {s['channels']} channels")
    if not rec.complete:
        lines.append("- **Warning:** no end chunk: the recording was cut short (decoded up to the cut)")
    if stats.get("dropped"):
        lines.append(f"- **Warning:** {stats['dropped']} rows or events dropped (the writer fell behind)")
    if rec.unknown_chunks:
        lines.append(f"- {rec.unknown_chunks} chunks of a kind this decoder doesn't know were skipped")

    car = rec.metadata.get("car") or {}
    spec = car.get("spec") or {}
    engine = spec.get("engine") or {}
    lines += [
        "",
        "## Vehicle & Drive Summary",
        f"- **Vehicle:** {car.get('name') or '(unnamed)'} (`{car.get('record') or 'unknown'}`)"
        + (" [motorcycle]" if car.get("layout") == "motorcycle" else ""),
        (
            f"- **Mass / RPM / Gears:** {spec.get('mass_kg')} kg | RPM {engine.get('idle_rpm')}–{engine.get('max_rpm')} | "
            f"{len(spec.get('gears') or [])} forward gears | max lock {spec.get('max_wheel_turn_deg')} deg"
            if spec
            else "- **Spec:** not read before the metadata was written"
        ),
    ]
    if stats["frames"]:
        s = stats
        susp = ", ".join(f"{w.upper()} {v['min']}/{v['avg']}/{v['max']}" for w, v in s["suspension_m"].items())
        axes = ", ".join(f"{a} [{r['min']}..{r['max']}]" for a, r in s["wheel_axis_ranges"].items()) or "none"
        lines += [
            (
                f"- **Frames:** {s['frames']} ({s['active_frames']} active), {s['duration_s']} s "
                f"(~{s['effective_hz']} Hz), {s['distance_m']} m"
            ),
            (
                f"- **Speed:** max {s['speed_kmh']['max']} km/h, avg {s['speed_kmh']['avg']} km/h | "
                f"**RPM:** {s['rpm']['min']}–{s['rpm']['max']}"
            ),
            (
                f"- **G-force:** lat [{s['g_force']['lat_min']}, {s['g_force']['lat_max']}] g, "
                f"long [{s['g_force']['long_min']}, {s['g_force']['long_max']}] g | **Max slip:** {s['wheel_slip_max']}"
            ),
            f"- **Game gears:** {s['gear_frames']} | **Raw H-shifter:** {s['shifter_gear_frames']}",
            f"- **Airborne / Stalled:** {s['in_air_frames']} / {s['stalled_frames']} frames",
            f"- **Suspension min/avg/max (m):** {susp}",
            "",
            "## Input Activity (DirectInput / XInput / game)",
            f"- **DirectInput wheel buttons held:** {s['wheel_button_frames'] or 'none'}",
            f"- **DirectInput wheel axis ranges:** {axes}",
            f"- **Injected pad buttons:** {s['pad_button_frames'] or 'none'}",
            (
                f"- **Real XInput pad:** {s['xinput_real_pad_frames']} frames | buttons: "
                f"{s['xinput_button_frames'] or 'none'} | rumble peak L={s['xinput_rumble_peak']['left']:.3f} "
                f"R={s['xinput_rumble_peak']['right']:.3f}"
            ),
            (
                f"- **Game input ({s['input_captured_frames']} captured frames):** actions: "
                f"{s['game_action_frames'] or 'none'} | peaks accel={s['game_input_peak']['accelerate']:.2f} "
                f"decel={s['game_input_peak']['decelerate']:.2f} |turn|={s['game_input_peak']['turn']:.2f}"
            ),
            "",
            "## Force Feedback Breakdown",
            (
                f"- **Gate:** {s['ffb_gate_frames']} | **Peak output force:** {s['ffb_force_peak']:+.3f} "
                f"(unclipped {s['ffb_unclipped_peak']:+.3f}) | **Clipped:** {s['ffb_clipped_frames']} frames"
            ),
            f"- **Winning vibration cues:** {s['ffb_cue_frames']}",
            "| Effect | Active frames | Peak value |",
            "| --- | ---: | ---: |",
        ]
        for effect, info in s["ffb_effects"].items():
            lines.append(f"| `{effect}` | {info['active_frames']} | {info['peak']:+.4f} |")

    device = rec.streams.get("device")
    if device is not None and len(device.t_us) > 1:
        d = device.columns
        span = (device.t_us[-1] - device.t_us[0]) / 1e6
        ages = _finite(d.get("frame_age_ms", []))
        lines += [
            "",
            "## Device Ticks",
            f"- **Ticks:** {len(device.t_us)} over {span:.2f} s (~{(len(device.t_us) - 1) / span:.0f}/s)"
            if span > 0
            else f"- **Ticks:** {len(device.t_us)}",
            (
                f"- **Peak force:** {_peak(d.get('force', [])):+.3f} | **Clipped:** "
                f"{sum(1 for v in d.get('clipped', []) if v)} ticks | **Max rim speed:** "
                f"{abs(_peak(d.get('rim_speed', []))):.0f} deg/s | **Oldest frame target:** "
                f"{max(ages) if ages else 0:.1f} ms"
            ),
        ]
        gaps = _finite(d.get("tick_gap_ms", []))
        writes = _finite(d.get("write_ms", []))
        if gaps or writes:
            lines.append(
                f"- **Tick gap:** median {_median(gaps):.2f} ms, max {max(gaps or [0.0]):.2f} ms | "
                f"**Write:** max {max(writes or [0.0]):.2f} ms | "
                f"**Failed:** {sum(1 for v in d.get('failed', []) if v)} ticks"
            )

    frame = rec.streams.get("frame")
    gaps = _finite(frame.columns.get("tick_gap_ms", [])) if frame is not None else []
    if gaps:
        costs = _finite(frame.columns.get("tick_cost_ms", []))
        lines += [
            "",
            "## Game Ticks",
            (
                f"- **Gap:** median {_median(gaps):.2f} ms, max {max(gaps or [0.0]):.2f} ms | "
                f"**Plugin cost:** median {_median(costs):.3f} ms, max {max(costs or [0.0]):.3f} ms"
            ),
        ]

    events = sorted(
        ((e["t_us"], sname, e) for sname, st in rec.streams.items() if st.kind == "events" for e in st.events),
        key=lambda x: x[0],
    )
    if events:
        lines += ["", f"## Events ({len(events)})"]
        for t_us, sname, e in events[:200]:
            fields = " ".join(f"{k}={v}" for k, v in e.items() if k != "t_us")
            lines.append(f"- {t_us / 1e6:.3f} s `{sname}` {fields}")
        if len(events) > 200:
            lines.append(f"- ... {len(events) - 200} more (use --format jsonl --stream NAME)")

    frame = rec.streams.get("frame")
    if sample_rows > 0 and frame is not None and frame.t_us:
        rows = frame.rows()
        step = max(1, len(rows) // sample_rows)
        picked = rows[::step][:sample_rows]
        lines += [
            "",
            f"## Sample Frames (every {step} frames, showing {len(picked)})",
            "| t (s) | gear | shf | km/h | thr | brk | steer | ffb | cue | actions |",
            "| ---: | :---: | :---: | ---: | ---: | ---: | ---: | ---: | --- | --- |",
        ]

        def num(v: Any) -> float:
            return 0.0 if v is None else float(v)

        for r in picked:
            lines.append(
                f"| {r['t_s']:.2f} | {gear_label(r.get('gear', -1))} | {gear_label(r.get('shifter_gear', -2))} | "
                f"{num(r.get('speed')) * 3.6:.1f} | {num(r.get('throttle')):.2f} | {num(r.get('brake')):.2f} | "
                f"{num(r.get('steer')):+.2f} | {num(r.get('ffb_force')):+.2f} | {r.get('ffb_cue', '-')} | "
                f"{','.join(r.get('game_actions') or []) or '-'} |"
            )
    return "\n".join(lines) + "\n"


def _csv_value(v: Any) -> Any:
    if isinstance(v, list):
        return ";".join(str(x) for x in v)
    if isinstance(v, bool):
        return int(v)
    return "" if v is None else v


def _find_latest(search_dir: Path) -> Path:
    candidates = sorted(search_dir.glob("telemetry-*.drvp"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not candidates:
        raise FileNotFoundError(f"no telemetry-*.drvp files found in {search_dir}")
    return candidates[0]


def self_test(path: Path) -> int:
    """Check the decoder against the fixture `cargo test` writes (`target/drvp-fixture.drvp`)."""
    rec = load(path)
    assert rec.complete, "fixture has no end chunk"
    assert rec.metadata["recording"]["dryverpunk_version"] == "fixture", rec.metadata
    report = format_markdown(rec)
    assert "Fixture (`Vehicle.fixture`)" in report, report
    assert "1500.0 kg | RPM 800.0–7000.0 | 3 forward gears | max lock 40.0 deg" in report, report
    s = rec.streams["fixture"]
    n = len(s.t_us)
    assert n == 300, n
    assert s.t_us == sorted(s.t_us)
    for i in range(n):
        assert s.columns["flag"][i] == (i % 3 == 0)
        assert s.columns["count"][i] == i % 256
        assert s.columns["neg"][i] == -i
        assert s.columns["big"][i] == i * 100_000
        assert s.columns["x"][i] == i * 0.25
        assert abs(s.columns["unit"][i] - (i % 11) / 10) < 1e-4
        assert abs(s.columns["signed"][i] - (-0.5 if i % 2 else 0.5)) < 1e-4
        assert (math.isnan(s.columns["maybe"][i])) == (i % 7 == 0)
        assert s.columns["mode"][i] == i % 3
        assert s.columns["mask"][i] == 1 << (i % 16)
        assert s.columns["surface"][i] == ("asphalt" if i < 150 else "gravel")
    assert s.rows()[1]["mode"] == "b"
    assert s.rows()[3]["mask"] == ["d"]
    log = rec.streams["log"]
    assert [e["msg"] for e in log.events] == ["hello", "wörld"], log.events
    assert log.events[1]["level"] == "warn"
    print(f"self-test passed ({path})")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Decode Dryverpunk .drvp v3 recordings.")
    parser.add_argument("file", nargs="?", type=Path, help="Path to a .drvp file (default: newest in --dir)")
    parser.add_argument("--dir", type=Path, default=Path("."), help="Directory to search when FILE is omitted")
    parser.add_argument(
        "--format", choices=("summary", "json", "jsonl", "csv"), default="summary", help="Output format"
    )
    parser.add_argument("--stream", default="frame", help="Stream for json/jsonl/csv rows or events (default: frame)")
    parser.add_argument("--every", type=int, default=1, help="Keep every Nth row (json/jsonl/csv)")
    parser.add_argument("--limit", type=int, default=0, help="Max rows to emit (0 = all, json/jsonl/csv)")
    parser.add_argument("--samples", type=int, default=12, help="Number of sample rows in the summary table")
    parser.add_argument("--all-mods", action="store_true", help="List every .archive filename in the summary")
    parser.add_argument("--self-test", action="store_true", help="Check FILE, the test fixture, decodes as expected")
    parser.add_argument("-o", "--output", type=Path, help="Write output to file instead of stdout")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test(args.file or Path("target/drvp-fixture.drvp"))

    try:
        path = args.file if args.file is not None else _find_latest(args.dir)
        rec = load(path)
    except (OSError, ValueError, KeyError, json.JSONDecodeError, zlib.error) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    stream = rec.streams.get(args.stream)
    if args.format != "summary" and stream is None:
        print(f"error: no stream {args.stream!r} (have: {', '.join(rec.streams)})", file=sys.stderr)
        return 1
    rows: list[dict[str, Any]] = []
    if stream is not None:
        rows = stream.rows() if stream.kind == "rows" else stream.events
        rows = rows[:: max(1, args.every)]
        if args.limit > 0:
            rows = rows[: args.limit]

    out = args.output.open("w", encoding="utf-8", newline="") if args.output else sys.stdout
    try:
        if args.format == "summary":
            out.write(format_markdown(rec, sample_rows=args.samples, all_mods=args.all_mods))
        elif args.format == "json":
            payload = {
                "file": str(rec.path) if rec.path else None,
                "metadata": rec.metadata,
                "end": rec.end,
                "summary": summarize(rec),
                "schemas": {
                    name: {"kind": s.kind, "desc": s.desc, "channels": [c.__dict__ for c in s.channels]}
                    for name, s in rec.streams.items()
                },
                "stream": args.stream,
                "rows": rows,
            }
            json.dump(payload, out, indent=2)
            out.write("\n")
        elif args.format == "jsonl":
            out.write(json.dumps({"type": "metadata", **rec.metadata}) + "\n")
            for row in rows:
                out.write(json.dumps({"type": args.stream, **row}) + "\n")
        elif args.format == "csv" and rows:
            writer = csv.DictWriter(out, fieldnames=list(rows[0].keys()), lineterminator="\n")
            writer.writeheader()
            writer.writerows({k: _csv_value(v) for k, v in r.items()} for r in rows)
    finally:
        if args.output:
            out.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
