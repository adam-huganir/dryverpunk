# /// script
# requires-python = ">=3.11"
# dependencies = ["matplotlib"]
# ///
"""Draw each driven car's gears, engine speed over road speed: the game's lines and real ratios.

Real ratios are what the setting `debug.real_gear_ratios` gives the car
(`crates/plugin/src/game/gear_ratios.rs`). The cars and their gear tables come from the `.drvp`
recordings.

    uv run scripts/gear_chart.py --dir CET_MOD_DIR [--car NAME] [--latest N] [-o target/gears.png]
"""

import argparse
import json
from dataclasses import dataclass
from pathlib import Path

import matplotlib
from drvp_decode import CHUNK_META, chunks

matplotlib.use("Agg")
import matplotlib.pyplot as plt

MPH_PER_M_S = 2.23694
SURFACE, INK, MUTED, GRID = "#ffffff", "#191919", "#666666", "#e6e6e6"
GAME_COLOR, REAL_COLOR = "#f47230", "#257de0"


@dataclass
class Gear:
    min_mph: float
    max_mph: float
    max_rpm: float
    # The line: rpm at a standstill, and per mph.
    game: tuple[float, float]


@dataclass
class Car:
    name: str
    idle_rpm: float
    max_rpm: float
    gears: list[Gear]

    def real_lines(self) -> list[tuple[float, float]]:
        """Through 0. The top gear gets the engine speed of the one before."""
        max_rpms = [gear.max_rpm for gear in self.gears]
        max_rpms[-1] = min(max_rpms[-2:])
        return [(0.0, rpm / gear.max_mph) for gear, rpm in zip(self.gears, max_rpms, strict=True)]


def read_car(path: Path) -> Car | None:
    """The car of a recording. `None` for one that isn't readable or has no gears."""
    metadata = {}
    try:
        for kind, payload in chunks(path.read_bytes()):
            if kind == CHUNK_META:
                metadata = json.loads(bytes(payload))
        car = metadata["car"]
        engine = car["spec"]["engine"]
        gears = [read_gear(gear) for gear in car["spec"]["gears"]]
    except (KeyError, TypeError, ValueError):
        return None
    return Car(car["name"], engine["idle_rpm"], engine["max_rpm"], gears) if gears else None


def read_gear(gear: dict[str, float]) -> Gear:
    min_mph, max_mph = (gear[key] * MPH_PER_M_S for key in ("min_speed_m_s", "max_speed_m_s"))
    slope = (gear["max_rpm"] - gear["min_rpm"]) / (max_mph - min_mph)
    return Gear(min_mph, max_mph, gear["max_rpm"], (gear["min_rpm"] - slope * min_mph, slope))


def draw(ax: plt.Axes, car: Car, lines: list[tuple[float, float]], color: str) -> None:
    """Each gear up to its top speed, where the next one goes in."""
    shift_mph, shift_rpm = 0.0, None
    for number, (gear, (standstill_rpm, slope)) in enumerate(zip(car.gears, lines, strict=True), 1):

        def rpm(mph: float, standstill_rpm: float = standstill_rpm, slope: float = slope) -> float:
            return standstill_rpm + slope * mph

        # Below the shift, down to idle or a standstill.
        idle_mph = max(0.0, (car.idle_rpm - standstill_rpm) / slope)
        if idle_mph < shift_mph:
            ax.plot(
                [idle_mph, shift_mph], [rpm(idle_mph), rpm(shift_mph)], color=color, lw=1, alpha=0.45, ls=(0, (4, 3))
            )
        start = max(shift_mph, idle_mph)
        if shift_rpm is not None:
            ax.plot([shift_mph, shift_mph], [shift_rpm, max(rpm(shift_mph), car.idle_rpm)], color=MUTED, lw=0.8)
        ax.plot([start, gear.max_mph], [rpm(start), rpm(gear.max_mph)], color=color, lw=2, solid_capstyle="round")
        # Left of the shift line, which goes up into a gear that turns the engine faster.
        ax.annotate(
            str(number),
            (gear.max_mph, rpm(gear.max_mph)),
            (-5, 3),
            textcoords="offset points",
            ha="right",
            color=INK,
            fontsize=9,
            fontweight="bold",
        )
        shift_mph, shift_rpm = gear.max_mph, rpm(gear.max_mph)


def style(ax: plt.Axes, car: Car) -> None:
    ax.set_xlim(0, car.gears[-1].max_mph * 1.04)
    ax.set_ylim(0, car.max_rpm * 1.1)
    ax.axhline(car.idle_rpm, color=MUTED, lw=0.8, ls=":")
    ax.annotate(
        "idle",
        (1, car.idle_rpm),
        (0, -3),
        xycoords=("axes fraction", "data"),
        textcoords="offset points",
        ha="right",
        va="top",
        color=MUTED,
        fontsize=8,
    )
    ax.axhline(car.max_rpm, color=MUTED, lw=0.8, ls=":")
    ax.annotate(
        "max",
        (0, car.max_rpm),
        (3, 3),
        xycoords=("axes fraction", "data"),
        textcoords="offset points",
        color=MUTED,
        fontsize=8,
    )
    ax.grid(color=GRID, lw=0.6)
    ax.set_axisbelow(True)
    ax.spines[:].set_visible(False)
    ax.tick_params(colors=MUTED, length=0, labelsize=8)
    ax.yaxis.set_major_formatter("{x:,.0f}")


def chart(cars: list[Car]) -> plt.Figure:
    fig, axes = plt.subplots(
        len(cars), 2, figsize=(13, 3.6 * len(cars)), squeeze=False, layout="constrained", facecolor=SURFACE
    )
    for (left, right), car in zip(axes, cars, strict=True):
        for ax, title, lines, color in [
            (left, "the game's gears", [gear.game for gear in car.gears], GAME_COLOR),
            (right, "real ratios", car.real_lines(), REAL_COLOR),
        ]:
            draw(ax, car, lines, color)
            style(ax, car)
            ax.set_title(f"{car.name}: {title}", loc="left", color=INK, fontsize=11)
        left.set_ylabel("engine rpm", color=MUTED, fontsize=9)
    for ax in axes[-1]:
        ax.set_xlabel("mph", color=MUTED, fontsize=9)
    fig.suptitle(
        "Shifting up at each gear's top speed. Dashed: the same gear at lower speeds, down to idle.",
        x=0.01,
        ha="left",
        color=MUTED,
        fontsize=10,
    )
    return fig


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dir", type=Path, default=Path(), help="folder with the recordings")
    parser.add_argument("--car", help="only cars with this in their name")
    parser.add_argument("--latest", type=int, default=0, help="only the last N cars driven")
    parser.add_argument("-o", "--output", type=Path, default=Path("target/gears.png"))
    args = parser.parse_args()

    # Recordings are named by their time.
    cars: dict[str, Car] = {}
    for path in sorted(args.dir.glob("telemetry-*.drvp"), reverse=True):
        if car := read_car(path):
            cars.setdefault(car.name, car)
    driven = [car for car in cars.values() if (args.car or "").lower() in car.name.lower()]
    driven = driven[: args.latest or None]
    if not driven:
        parser.error(f"no recordings with a car's gears in {args.dir}")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    chart(driven).savefig(args.output, dpi=110)
    print(f"{args.output}: {', '.join(car.name for car in driven)}")


if __name__ == "__main__":
    main()
