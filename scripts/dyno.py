# /// script
# requires-python = ">=3.11"
# dependencies = ["matplotlib"]
# ///
"""Draw a dyno chart of the car in a `.drvp` recording, from the torque the game's engine makes.

Uses only full throttle in gear with the clutch closed, so drive a gear or two from low revs to
the limit with the pedal floored. Torque is the engine's, less its own drag, before the gears.

Also prints, per gear, how far past its listed top speed the car went and what the game's engine
did there: less torque than at the same revs under that speed, or less throttle than the pedal,
means the game holds the car back.

    uv run scripts/dyno.py [FILE] [--dir CET_MOD_DIR] [-o target/dyno.png]

Without FILE, the newest recording in `--dir`.
"""

import argparse
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from statistics import median

import matplotlib
from drvp_decode import Recording, load

matplotlib.use("Agg")
import matplotlib.pyplot as plt

MPH_PER_M_S = 2.23694
LB_FT_PER_NM = 0.737562
# Horsepower from lb-ft and rpm.
HP_DIVISOR = 5252.0
FULL = 0.98
RPM_STEP = 100
# Fewer samples than this in an rpm step are left out.
MIN_SAMPLES = 3
SURFACE, INK, MUTED, GRID, COLOR = "#ffffff", "#191919", "#666666", "#e6e6e6", "#257de0"

CHANNELS = [
    "speed",
    "rpm",
    "throttle",
    "gearbox_game_engaged",
    "drive_throttle",
    "drive_clutch",
    "drive_torque",
    "drive_gear_torque_multiplier",
    "drive_gear_max_speed",
]


@dataclass
class Sample:
    mph: float
    rpm: float
    pedal: float
    gear: str
    throttle: float
    clutch: float
    torque_lb_ft: float
    listed_top_mph: float

    @property
    def over_listed(self) -> bool:
        return self.mph > self.listed_top_mph


def samples(rec: Recording) -> list[Sample]:
    """In a forward gear, engine running."""
    frame = rec.streams["frame"]
    missing = [name for name in CHANNELS if name not in frame.columns]
    if missing:
        raise SystemExit(f"{rec.path}: no {', '.join(missing)}: recorded before the drive_ channels")
    labels = frame.channel("gearbox_game_engaged").labels
    found = []
    for speed, rpm, pedal, gear, throttle, clutch, torque, multiplier, top in zip(
        *(frame.columns[name] for name in CHANNELS), strict=True
    ):
        # NaN fails these too.
        if labels[gear].isdigit() and rpm > 0 and multiplier > 0:
            found.append(
                Sample(
                    speed * MPH_PER_M_S,
                    rpm,
                    pedal,
                    labels[gear],
                    throttle,
                    clutch,
                    torque / multiplier * LB_FT_PER_NM,
                    top * MPH_PER_M_S,
                )
            )
    return found


def torque_curve(pulls: list[Sample]) -> dict[int, float]:
    """The median torque of each rpm step."""
    steps = defaultdict(list)
    for s in pulls:
        steps[round(s.rpm / RPM_STEP) * RPM_STEP].append(s.torque_lb_ft)
    return {rpm: median(steps[rpm]) for rpm in sorted(steps) if len(steps[rpm]) >= MIN_SAMPLES}


def print_top_speeds(driven: list[Sample], curve: dict[int, float]) -> None:
    print("gear  listed top  fastest  over it, pedal floored")
    for gear in sorted({s.gear for s in driven}, key=int):
        own = [s for s in driven if s.gear == gear]
        over = [s for s in own if s.over_listed and s.pedal > FULL and s.clutch > FULL]
        steps = [(s.torque_lb_ft, curve.get(round(s.rpm / RPM_STEP) * RPM_STEP)) for s in over]
        shares = [torque / usual for torque, usual in steps if usual]
        if not over:
            text = "not driven"
        else:
            throttle = median(s.throttle for s in over)
            torque = (
                f"{median(shares):.0%} of the usual torque at its revs"
                if shares
                else "no torque to compare at its revs"
            )
            text = f"{torque}, throttle {throttle:.2f}, up to {max(s.rpm for s in over):,.0f} rpm"
        print(f"{gear:>4}  {median(s.listed_top_mph for s in own):6.1f} mph  {max(s.mph for s in own):5.1f}  {text}")


def chart(name: str, pulls: list[Sample], curve: dict[int, float]) -> plt.Figure:
    fig, axes = plt.subplots(2, 1, figsize=(9, 7.5), sharex=True, layout="constrained", facecolor=SURFACE)
    power = {rpm: torque * rpm / HP_DIVISOR for rpm, torque in curve.items()}
    rpms = [s.rpm for s in pulls]
    for ax, title, unit, points, line in [
        (axes[0], "torque", "lb-ft", [s.torque_lb_ft for s in pulls], curve),
        (axes[1], "power", "hp", [s.torque_lb_ft * s.rpm / HP_DIVISOR for s in pulls], power),
    ]:
        peak = max(line, key=lambda rpm: line[rpm])
        ax.scatter(rpms, points, s=5, color=MUTED, alpha=0.2, linewidths=0)
        ax.plot(list(line), list(line.values()), color=COLOR, lw=2)
        ax.scatter([peak], [line[peak]], s=64, color=COLOR, edgecolors=SURFACE, linewidths=2, zorder=3)
        ax.annotate(
            f"{line[peak]:,.0f} {unit} at {peak:,}",
            (peak, line[peak]),
            (0, 9),
            textcoords="offset points",
            ha="center",
            color=INK,
            fontsize=10,
            fontweight="bold",
        )
        ax.set_title(f"{name}: {title}", loc="left", color=INK, fontsize=11)
        ax.set_ylabel(unit, color=MUTED, fontsize=9)
        ax.set_ylim(0, max(line.values()) * 1.2)
        ax.grid(color=GRID, lw=0.6)
        ax.set_axisbelow(True)
        ax.spines[:].set_visible(False)
        ax.tick_params(colors=MUTED, length=0, labelsize=8)
    axes[1].xaxis.set_major_formatter("{x:,.0f}")
    axes[1].set_xlabel("engine rpm", color=MUTED, fontsize=9)
    return fig


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file", type=Path, nargs="?")
    parser.add_argument("--dir", type=Path, default=Path(), help="folder with the recordings")
    parser.add_argument("-o", "--output", type=Path, default=Path("target/dyno.png"))
    args = parser.parse_args()

    path = args.file or max(args.dir.glob("telemetry-*.drvp"), default=None)
    if path is None:
        parser.error(f"no recordings in {args.dir}")
    rec = load(path)
    driven = samples(rec)
    floored = [s for s in driven if s.throttle > FULL and s.clutch > FULL]
    # Past the listed top speed the game may take torque away.
    pulls = [s for s in floored if not s.over_listed]
    curve = torque_curve(pulls)
    print_top_speeds(driven, curve)
    if not curve:
        raise SystemExit(f"{path}: no full throttle in gear to draw")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    chart((rec.metadata.get("car") or {}).get("name") or path.stem, pulls, curve).savefig(args.output, dpi=110)
    print(f"{args.output}: {path.name}, {len(pulls)} samples")


if __name__ == "__main__":
    main()
