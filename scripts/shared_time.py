# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Print how long each pair of force feedback tracks played at the same time in a drive.

    uv run scripts/shared_time.py [FILE ...] [--dir CET_MOD_DIR] [--threshold N] [--asked]

Several files are added up; without one it reads the newest recording in `--dir`. Reads the
`device` stream, so it counts what reached the motor, decay included. A recording has one value
for rattle and the crash, landing and bump thumps together: `thump`.
"""

from __future__ import annotations

import argparse
from collections import Counter
from collections.abc import Callable
from concurrent.futures import ProcessPoolExecutor
from itertools import pairwise, repeat
from pathlib import Path

from drvp_decode import Recording, load

# A longer gap between ticks is a pause in the recording.
LONGEST_TICK_S = 0.1
# Recordings take a few hundred MB each while they are read.
MOST_AT_ONCE = 4


def newest(folder: Path) -> Path:
    found = max(folder.glob("telemetry-*.drvp"), key=lambda path: path.stat().st_mtime, default=None)
    if found is None:
        raise SystemExit(f"no telemetry-*.drvp in {folder}")
    return found


def strengths(rec: Recording, asked: bool) -> dict[str, list[float]]:
    """Each track's strength every device tick."""
    if "device" not in rec.streams:
        raise SystemExit(f"{rec.path}: no device stream")
    columns = rec.streams["device"].columns
    prefix = "level_" if asked else "played_"
    vibrations = {name.removeprefix(prefix): values for name, values in columns.items() if name.startswith(prefix)}
    if not vibrations:
        raise SystemExit(f"{rec.path}: no {prefix}* channels, recorded by an older version")
    wall = columns["soft_lock"]
    steering = [force - lock for force, lock in zip(columns["force"], wall, strict=True)]
    return {"steering": steering, "soft_lock": wall, "jolt": columns["impact"], **vibrations}


def time_together(path: Path, threshold: float, asked: bool) -> Counter[frozenset[str]]:
    """The seconds each set of tracks played together, while the force was on."""
    rec = load(path)
    tracks = strengths(rec, asked)
    device = rec.streams["device"]
    ticks = [min((after - before) / 1e6, LONGEST_TICK_S) for before, after in pairwise(device.t_us)]
    is_open = device.channel("gate").labels.index("open")
    together: Counter[frozenset[str]] = Counter()
    for seconds, gate, *now in zip(ticks, device.columns["gate"], *tracks.values(), strict=False):
        if gate == is_open:
            playing = frozenset(name for name, force in zip(tracks, now, strict=True) if abs(force) > threshold)
            together[playing] += seconds
    return together


def table(title: str, names: list[str], cell: Callable[[str, str], str]) -> None:
    width = max(map(len, names))
    print(f"\n{title}\n{'':{width}}" + "".join(f"{name:>12}" for name in names))
    for row in names:
        print(f"{row:{width}}" + "".join(f"{cell(row, column):>12}" for column in names))


def main() -> None:
    parser = argparse.ArgumentParser(description="How long force feedback tracks play at the same time.")
    parser.add_argument("files", nargs="*", type=Path, help=".drvp files (default: newest in --dir)")
    parser.add_argument("--dir", type=Path, default=Path("."), help="Where to look for the newest one")
    parser.add_argument("--threshold", type=float, default=0.01, help="Playing above this share of the motor")
    parser.add_argument(
        "--asked",
        action="store_true",
        help="Vibrations as the game frame asks for them, before volumes, mutes and decay",
    )
    args = parser.parse_args()

    together: Counter[frozenset[str]] = Counter()
    files = args.files or [newest(args.dir)]
    with ProcessPoolExecutor(min(len(files), MOST_AT_ONCE)) as pool:
        for path, drive in zip(
            files, pool.map(time_together, files, repeat(args.threshold), repeat(args.asked)), strict=True
        ):
            print(path.name)
            together.update(drive)

    def shared(*names: str) -> float:
        return sum(seconds for playing, seconds in together.items() if playing.issuperset(names))

    total = shared()
    own = {name: shared(name) for playing in together for name in playing}
    names = sorted(own, key=own.get, reverse=True)
    print(f"{total:.0f} s with the force on")
    if not names:
        return
    table("Seconds played together (own time on the diagonal)", names, lambda a, b: f"{shared(a, b):.1f}")
    table("Of the row's time, how much the column also played", names, lambda a, b: f"{shared(a, b) / own[a]:.0%}")


if __name__ == "__main__":
    main()
