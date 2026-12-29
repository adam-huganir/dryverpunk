# /// script
# requires-python = ">=3.11"
# dependencies = ["matplotlib"]
# ///
"""Draw a dyno chart of the car in a `.drvp` recording, from the torque the game's engine makes.

Uses only full throttle in gear with the clutch closed, so drive a gear or two from low revs to
the limit with the pedal floored. Torque is the engine's, less its own drag, before the gears. The
car's top gear is left out: on some cars the game takes torque away in its upper half.

The second chart is the power that reaches the road, per gear, against the engine's at the same
moment: what the car gained in speed and height plus what the air took, from its mass. The game's
air drag is about 1.15 N per unit of the car's factor and (m/s)^2 (docs/internals/memory-layout.md).
Climbs are left out: the game helps some cars up them (TweakDB `UphillDriveHelper`).

Also prints, per gear, how far past its listed top speed the car went and what the game's engine
did there: less torque than at the same revs under that speed, or less throttle than the pedal,
means the game holds the car back.

    uv run scripts/dyno.py [FILE] [--dir CET_MOD_DIR] [-o target/dyno.png]

Without FILE, the newest recording in `--dir`.
"""

import argparse
import re
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from statistics import median

import matplotlib
from drvp_decode import Recording, load

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.colors import LinearSegmentedColormap

MPH_PER_M_S = 2.23694
LB_FT_PER_NM = 0.737562
# Horsepower from lb-ft and rpm.
HP_DIVISOR = 5252.0
FULL = 0.98
# `name : parent { ... }` in a .tweak file, and in a car's: its own power, or its `VehicleUIData`,
# by name or as the parent of one written in place.
RECORD = re.compile(r"^(\w+)[ \t]*:[ \t]*(\w+)\s*\n\{(.*?)^\}", re.MULTILINE | re.DOTALL)
HORSEPOWER = re.compile(r"\bhorsepower\s*=\s*([\d.]+)")
UI_DATA = re.compile(r'\bvehicleUIData\s*=\s*(?:"Vehicle\.(\w+)"|\{[^{}]*\}\s*:\s*(\w+))')
WATTS_PER_HP = 745.7
GRAVITY = 9.81
# The game's air drag, N per unit of the car's factor and (m/s)^2, from two cars coasting.
DRAG_FORCE = 1.15
# The road power at a moment is from the speed and height this long before and after (s).
HALF_WINDOW = 0.2
MPH_STEP = 2
# A steeper climb than this (rise over run) is left out: the game's uphill helper pushes some cars.
STEEPEST_CLIMB = 0.03
RPM_STEP = 100
# Fewer samples than this in an rpm step are left out.
MIN_SAMPLES = 3
SURFACE, INK, MUTED, GRID = "#ffffff", "#191919", "#666666", "#e6e6e6"
TORQUE_COLOR, POWER_COLOR = "#257de0", "#f47230"
# The gears, light to dark.
GEARS_FROM, GEARS_TO = "#8fbdf0", "#0b3a75"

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


@dataclass
class RoadSample:
    mph: float
    gear: str
    engine_hp: float
    road_hp: float


def road_samples(rec: Recording) -> list[RoadSample]:
    """Full throttle in one gear for the whole window, all wheels on the ground, no climbs."""
    frame = rec.streams["frame"]
    column = frame.columns
    labels = frame.channel("gearbox_game_engaged").labels
    mass = rec.metadata["car"]["spec"]["mass_kg"]
    times = [t / 1e6 for t in frame.t_us]
    wheels = [column[f"contact_{wheel}"] for wheel in ("fl", "fr", "rl", "rr")]
    gears = [labels[gear] for gear in column["gearbox_game_engaged"]]
    floored = [
        gears[i].isdigit()
        and column["drive_throttle"][i] > FULL
        and column["drive_clutch"][i] > FULL
        and column["drive_torque"][i] > 0
        and column["brake"][i] < 1 - FULL
        and column["handbrake"][i] < 1 - FULL
        and all(contact[i] for contact in wheels)
        for i in range(len(times))
    ]
    found = []
    start = 0
    while start < len(times):
        end = start
        while floored[start] and end + 1 < len(times) and floored[end + 1] and gears[end + 1] == gears[start]:
            end += 1
        if floored[start]:
            first = last = start
            for i in range(start, end + 1):
                while times[i] - times[first] > HALF_WINDOW:
                    first += 1
                while last < end and times[last] - times[i] < HALF_WINDOW:
                    last += 1
                if times[i] - times[start] < HALF_WINDOW or times[last] - times[i] < HALF_WINDOW:
                    continue
                span = times[last] - times[first]
                speed = column["speed"][i]
                gained = (column["speed"][last] ** 2 - column["speed"][first] ** 2) / 2 / span
                climbing = (column["world_pos_z"][last] - column["world_pos_z"][first]) / span
                if climbing > STEEPEST_CLIMB * speed:
                    continue
                air = DRAG_FORCE * column["drive_air_drag"][i] * speed**3
                torque = column["drive_torque"][i] / column["drive_gear_torque_multiplier"][i] * LB_FT_PER_NM
                found.append(
                    RoadSample(
                        speed * MPH_PER_M_S,
                        gears[i],
                        torque * column["rpm"][i] / HP_DIVISOR,
                        (mass * (gained + GRAVITY * climbing) + air) / WATTS_PER_HP,
                    )
                )
        start = end + 1
    return found


def road_curve(points: list[RoadSample], value: str) -> dict[int, float]:
    """The median power (`road_hp` or `engine_hp`) of each speed step."""
    steps = defaultdict(list)
    for s in points:
        steps[round(s.mph / MPH_STEP) * MPH_STEP].append(getattr(s, value))
    return {mph: median(steps[mph]) for mph in sorted(steps) if len(steps[mph]) >= MIN_SAMPLES}


def with_gaps(curve: dict[int, float]) -> tuple[list[float], list[float]]:
    """The curve to plot, broken where speeds weren't driven."""
    speeds, powers = [], []
    for mph, power in curve.items():
        if speeds and mph - speeds[-1] > 2 * MPH_STEP:
            speeds.append(float("nan"))
            powers.append(float("nan"))
        speeds.append(mph)
        powers.append(power)
    return speeds, powers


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
    """Torque on the left axis and power on the right, on the same scale: they cross at 5,252 rpm."""
    fig, left = plt.subplots(figsize=(10, 6), layout="constrained", facecolor=SURFACE)
    right = left.twinx()
    rpms = [s.rpm for s in pulls]
    power = {rpm: torque * rpm / HP_DIVISOR for rpm, torque in curve.items()}
    top = max(*curve.values(), *power.values()) * 1.15
    for ax, title, unit, color, points, line in [
        (left, "torque", "lb-ft", TORQUE_COLOR, [s.torque_lb_ft for s in pulls], curve),
        (right, "power", "hp", POWER_COLOR, [s.torque_lb_ft * s.rpm / HP_DIVISOR for s in pulls], power),
    ]:
        peak = max(line, key=lambda rpm: line[rpm])
        ax.scatter(rpms, points, s=5, color=color, alpha=0.15, linewidths=0)
        ax.plot(list(line), list(line.values()), color=color, lw=2, label=f"{title} ({unit})")
        ax.scatter([peak], [line[peak]], s=64, color=color, edgecolors=SURFACE, linewidths=2, zorder=3)
        near_right = peak > (min(line) + max(line)) / 2 and unit == "hp"
        ax.annotate(
            f"{line[peak]:,.0f} {unit} at {peak:,}",
            (peak, line[peak]),
            (0, 9),
            textcoords="offset points",
            ha="right" if near_right else "center",
            color=INK,
            fontsize=10,
            fontweight="bold",
        )
        ax.set_ylabel(f"{title} ({unit})", color=MUTED, fontsize=9)
        ax.set_ylim(0, top)
        ax.spines[:].set_visible(False)
        ax.tick_params(colors=MUTED, length=0, labelsize=8)
    left.set_title(name, loc="left", color=INK, fontsize=12)
    left.set_xlabel("engine rpm", color=MUTED, fontsize=9)
    left.xaxis.set_major_formatter("{x:,.0f}")
    left.grid(color=GRID, lw=0.6)
    left.set_axisbelow(True)
    fig.legend(loc="outside lower center", ncols=2, frameon=False, labelcolor=INK, fontsize=9)
    return fig


def road_chart(name: str, points: list[RoadSample]) -> plt.Figure:
    """The power at the road by speed, a line per gear, under the engine's own."""
    fig, ax = plt.subplots(figsize=(10, 6), layout="constrained", facecolor=SURFACE)
    gears = sorted({s.gear for s in points}, key=int)
    shades = LinearSegmentedColormap.from_list("gears", [GEARS_FROM, GEARS_TO])
    top = 0.0
    for i, gear in enumerate(gears):
        own = [s for s in points if s.gear == gear]
        road, engine = road_curve(own, "road_hp"), road_curve(own, "engine_hp")
        if not road:
            continue
        color = shades(i / max(len(gears) - 1, 1))
        ax.scatter([s.mph for s in own], [s.road_hp for s in own], s=5, color=color, alpha=0.12, linewidths=0)
        ax.plot(*with_gaps(engine), color=POWER_COLOR, lw=2)
        ax.plot(*with_gaps(road), color=color, lw=2, marker="o" if len(road) == 1 else None)
        peak = max(road, key=lambda mph: road[mph])
        ax.annotate(
            gear,
            (peak, road[peak]),
            (0, 8),
            textcoords="offset points",
            ha="center",
            color=INK,
            fontsize=10,
            fontweight="bold",
        )
        top = max(top, *road.values(), *engine.values())
    ax.plot([], [], color=POWER_COLOR, lw=2, label="engine")
    ax.plot([], [], color=shades(0.5), lw=2, label="at the road, by gear")
    ax.set_title(f"Power at the road: {name}", loc="left", color=INK, fontsize=12)
    ax.set_xlabel("speed (mph)", color=MUTED, fontsize=9)
    ax.set_ylabel("power (hp)", color=MUTED, fontsize=9)
    ax.set_ylim(0, top * 1.15)
    ax.spines[:].set_visible(False)
    ax.tick_params(colors=MUTED, length=0, labelsize=8)
    ax.grid(color=GRID, lw=0.6)
    ax.set_axisbelow(True)
    fig.legend(loc="outside lower center", ncols=2, frameon=False, labelcolor=INK, fontsize=9)
    return fig


def advertised_hp(record: str, recording: Path) -> float | None:
    """What the scanner shows, from the game's REDmod sources. None without them, or for a modded car."""
    tweaks = next(
        (folder for up in recording.resolve().parents if (folder := up / "tools/redmod/tweaks").is_dir()), None
    )
    if tweaks is None:
        return None
    records = {}
    for file in tweaks.glob("*/gameplay/static_data/database/vehicles/**/*.tweak"):
        for name, parent, body in RECORD.findall(file.read_text(encoding="utf-8", errors="replace")):
            records.setdefault(name, (parent, body))

    # A car has its own, names a shared one, or takes its parent's; so does the shared one.
    name = record.removeprefix("Vehicle.")
    while name in records:
        parent, body = records.pop(name)
        if found := HORSEPOWER.search(body):
            return float(found[1])
        shared = UI_DATA.search(body)
        name = (shared[1] or shared[2]) if shared else parent
    return None


def title(rec: Recording) -> str:
    """The car, and the power and torque the game lists for it."""
    car = rec.metadata["car"]
    torque_nm = car["spec"]["engine"]["max_torque_nm"]
    hp = advertised_hp(car["record"], rec.path)
    listed = [f"{hp:,.0f} hp"] if hp else []
    listed.append(f"{torque_nm * LB_FT_PER_NM:,.0f} lb-ft")
    return f"{car.get('name') or rec.path.stem} (game lists {', '.join(listed)})"


def print_road(points: list[RoadSample]) -> None:
    print("gear  at the road / engine, pedal floored, no climbs")
    for gear in sorted({s.gear for s in points}, key=int):
        own = [s for s in points if s.gear == gear]
        share = median(s.road_hp / s.engine_hp for s in own)
        print(f"{gear:>4}  {share:.0%}, up to {max(road_curve(own, 'road_hp').values(), default=0):,.0f} hp")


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
    top_gear = str(len(rec.metadata["car"]["spec"]["gears"]))
    # Over its greatest speed the engine is cut off.
    pulls = [s for s in floored if s.gear != top_gear and s.torque_lb_ft > 0]
    curve = torque_curve(pulls)
    print_top_speeds(driven, curve)
    if not curve:
        raise SystemExit(f"{path}: no full throttle in gear to draw")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    name = title(rec)
    chart(name, pulls, curve).savefig(args.output, dpi=110)
    print(f"{args.output}: {path.name}, {len(pulls)} samples")
    road = road_samples(rec)
    if road:
        print_road(road)
        output = args.output.with_stem(f"{args.output.stem}-road")
        road_chart(name, road).savefig(output, dpi=110)
        print(f"{output}: {len(road)} samples")


if __name__ == "__main__":
    main()
