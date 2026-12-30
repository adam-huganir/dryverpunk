# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy"]
# ///
"""Rank memory offsets against a known value, from a Dryverpunk memory scan recording.

    uv run scripts/memscan.py [RECORDING] --ref gear [--top 25] [--types i32,u8,f32]

RECORDING is the path of a memscan-<time>.drvp; by default the newest one in --dir (the CET
mod's folder; `task memscan` passes it, found through Steam). --ref is one of the recorded
reference values (the meta's `refs`: gear, rpm, speed, throttle, brake, steer, handbrake,
shifter).

Three tests per offset and type (docs/internals/memory-scan.md):
- code: within each value of the reference the offset holds one value, and different
  reference values give different offset values (catches a gear stored as 0-based, or
  reverse as 7). For discrete references.
- changes: the offset changes in the same frames (+-1) as the reference.
- corr: |Pearson r| with the reference. For continuous references.
Each result prints a poke line (path;kind) to paste in game (Dryverpunk debug window -> Memory scan).
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from drvp_decode import CHUNK_EVENT, CHUNK_META, CHUNK_SCHEMA, _varint, chunks

np.seterr(invalid="ignore")

TYPES = {"i32": ("<i4", 4), "u32": ("<u4", 4), "f32": ("<f4", 4), "u8": ("u1", 1), "i8": ("i1", 1), "i16": ("<i2", 2)}


def load(path: Path):
    """The memscan meta, and per frame its time (s), reference values, and each region's valid
    flags and bytes."""
    meta, frames_id = {}, None
    times, ref_rows, memory = [], [], []
    for kind, payload in chunks(path.read_bytes()):
        if kind == CHUNK_META:
            meta = json.loads(bytes(payload))["memscan"]
        elif kind == CHUNK_SCHEMA:
            schema = json.loads(bytes(payload))
            if schema["name"] == "memscan":
                frames_id, n_refs = schema["id"], len(schema["channels"]) - 1
        elif kind == CHUNK_EVENT and frames_id is not None:
            sid, p = _varint(payload, 0)
            if sid != frames_id:
                continue
            t_us, p = _varint(payload, p)
            ref_rows.append(np.frombuffer(payload[p : p + 4 * n_refs], "<f4"))
            n, q = _varint(payload, p + 4 * n_refs)
            memory.append(np.frombuffer(payload[q : q + n], np.uint8))
            times.append(t_us / 1e6)
    if not memory:
        sys.exit(f"{path}: no memscan frames")
    frames, refs = np.stack(memory), np.stack(ref_rows)
    regions, pos = [], 0
    for r in meta["regions"]:
        valid = frames[:, pos] == 1
        data = frames[:, pos + 1 : pos + 1 + r["size"]]
        regions.append({**r, "valid": valid, "data": data})
        pos += 1 + r["size"]
    return meta, np.array(times), refs, regions


def columns(data: np.ndarray, kind: str):
    """All offsets of one type in a region (aligned to the type's size): (offsets, values)."""
    dtype, size = TYPES[kind]
    usable = data.shape[1] // size * size
    values = np.ascontiguousarray(data[:, :usable]).view(dtype).astype(np.float64)
    # Floats that aren't finite (or are denormal, usually an int read as float) never qualify.
    if kind == "f32":
        bad = ~np.isfinite(values) | ((values != 0) & (np.abs(values) < 1e-30))
        values[:, bad.any(axis=0)] = 0.0
    return np.arange(0, usable, size), values


def code_score(ref: np.ndarray, values: np.ndarray) -> np.ndarray:
    """Purity of a ref-level -> value mapping, halved unless it's one-to-one and varies."""
    levels = np.unique(ref)
    if len(levels) < 2:
        return np.zeros(values.shape[1])
    hits = np.zeros(values.shape[1])
    medians = []
    for level in levels:
        rows = values[ref == level]
        med = np.median(rows, axis=0)
        medians.append(med)
        hits += (np.abs(rows - med) < 1e-6).sum(axis=0)
    medians = np.array(medians)
    distinct = np.array([len(np.unique(medians[:, c])) for c in range(medians.shape[1])])
    purity = hits / len(ref)
    return np.where(distinct == len(levels), purity, purity * 0.5)


def change_score(ref: np.ndarray, values: np.ndarray) -> np.ndarray:
    """F1 of 'the offset changed' against 'the reference changed', +-1 frame tolerance."""
    r = np.diff(ref) != 0
    if r.sum() == 0:
        return np.zeros(values.shape[1])
    v = np.diff(values, axis=0) != 0

    def dilate(m):
        out = m.copy()
        out[1:] |= m[:-1]
        out[:-1] |= m[1:]
        return out

    rd = dilate(r)[:, None]
    precision = (v & rd).sum(axis=0) / np.maximum(v.sum(axis=0), 1)
    recall = (dilate(v) & r[:, None]).sum(axis=0) / r.sum()
    return np.where(precision + recall > 0, 2 * precision * recall / np.maximum(precision + recall, 1e-9), 0)


def corr_score(ref: np.ndarray, values: np.ndarray) -> np.ndarray:
    rc = ref - ref.mean()
    vc = values - values.mean(axis=0)
    denom = np.sqrt((rc**2).sum() * (vc**2).sum(axis=0))
    with np.errstate(invalid="ignore", divide="ignore"):
        r = (rc[:, None] * vc).sum(axis=0) / denom
    return np.nan_to_num(np.abs(r))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("recording", nargs="?", help="memscan-<time>.drvp (default: newest)")
    ap.add_argument("--dir", help="folder searched for the newest recording (the CET mod's folder)")
    ap.add_argument("--ref", default="gear")
    ap.add_argument("--top", type=int, default=25)
    ap.add_argument("--types", default="i32,u8,f32")
    args = ap.parse_args()

    if args.recording:
        path = Path(args.recording)
    else:
        found = list(Path(args.dir).glob("memscan-*.drvp")) if args.dir else []
        if not found:
            sys.exit(f"no memscan-*.drvp in {args.dir!r}: pass RECORDING or --dir (task memscan GAME_DIR=...)")
        path = max(found, key=lambda p: p.stat().st_mtime)
    meta, time, refs, regions = load(path)
    if args.ref not in meta["refs"]:
        sys.exit(f"--ref must be one of {meta['refs']}")
    ref = refs[:, meta["refs"].index(args.ref)].astype(np.float64)
    ok = np.isfinite(ref)
    levels = np.unique(ref[ok])
    discrete = len(levels) <= 12 and np.allclose(levels, np.round(levels))
    print(
        f"{path.name}: {len(time)} frames over {time[-1]:.1f} s, {len(regions)} regions; ref {args.ref}: "
        + (
            f"levels {levels.tolist()}, {int((np.diff(ref[ok]) != 0).sum())} changes"
            if discrete
            else f"range {ref[ok].min():.2f}..{ref[ok].max():.2f}"
        )
    )

    results = []
    for region in regions:
        rows = ok & region["valid"]
        if rows.sum() < 10:
            continue
        r = ref[rows]
        for kind in args.types.split(","):
            offsets, values = columns(region["data"][rows], kind)
            varies = values.std(axis=0) > 0
            if discrete:
                scores = {"code": code_score(r, values), "changes": change_score(r, values)}
            else:
                scores = {"corr": corr_score(r, values)}
            total = sum(scores.values()) / len(scores) * varies
            for i in np.argsort(total)[::-1][: args.top]:
                if total[i] <= 0:
                    break
                results.append(
                    (total[i], kind, region, offsets[i], {k: s[i] for k, s in scores.items()}, values[:, i], r)
                )

    # Best type per offset only (the same bytes read as i32, u8 and f32 score alike).
    results.sort(key=lambda x: x[0], reverse=True)
    seen, unique = set(), []
    for res in results:
        key = (res[2]["name"], int(res[3]) // 4)
        if key not in seen:
            seen.add(key)
            unique.append(res)
    results = unique
    for score, kind, region, offset, parts, values, r in results[: args.top]:
        # A watch line to paste into the poke box (add ";value" to hold a value).
        poke = " ".join(f"{o:#x}" for o in region["path"] + [int(offset)]) + f";{kind}"
        detail = "  ".join(f"{k} {v:.2f}" for k, v in parts.items())
        if discrete:
            sample = {f"{lv:g}": f"{np.median(values[r == lv]):g}" for lv in np.unique(r)}
        else:
            sample = {"min": f"{values.min():g}", "max": f"{values.max():g}"}
        print(f'{score:.3f}  {kind:<3}  {region["name"]} +{int(offset):#x}   poke "{poke}"   {detail}   {sample}')


if __name__ == "__main__":
    main()
