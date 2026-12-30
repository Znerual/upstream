"""Late ground of the units of a country model: the share of a unit above a height, where soil and forest end and debris, moraine
and rock hold the water of ordinary storms and spill in great ones.

The rule is `upstream_sim::land::LateGround` (docs/research/flood-peaks.md, section 29). The share comes from the terrain grid; the other
columns are the same in all units.

Usage: uv run --project pipeline python -I pipeline/late_ground.py UNITS_DIR DEM_BIN OUT --above M --capacity MM --shape N --drainage DAYS [--melt MM_PER_K]
  UNITS_DIR  units folder (labels.bin on the grid of DEM_BIN, units.csv)
  DEM_BIN    heights in m, float32, NaN outside
  OUT        table `unit,share,capacity_mm,shape,drainage_days,degree_day_factor`; units without such ground have no row
"""

import argparse
import pathlib

import numpy as np


def shares_above(label: np.ndarray, height: np.ndarray, units: int, above_m: float) -> np.ndarray:
    """Share of the cells of every unit at or above a height; cells without a height do not count."""
    inside = (label < units) & np.isfinite(height)
    cells = np.bincount(label[inside], minlength=units)
    high = np.bincount(label[inside], weights=height[inside] >= above_m, minlength=units)
    return np.divide(high, cells, out=np.zeros(units), where=cells > 0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("dem", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--above", type=float, required=True, help="height, m")
    parser.add_argument("--capacity", type=float, required=True, help="mm")
    parser.add_argument("--shape", type=float, required=True, help="exponent of the share of full ground")
    parser.add_argument("--drainage", type=float, required=True, help="days")
    parser.add_argument("--melt", type=float, help="degree-day factor of the late ground, mm/K/day (default: that of the set)")
    args = parser.parse_args()
    label = np.fromfile(args.units / "labels.bin", "<u4")
    height = np.fromfile(args.dem, "<f4")
    if label.size != height.size:
        raise SystemExit(f"{args.dem} is not on the grid of {args.units}/labels.bin")
    units = len((args.units / "units.csv").read_text().splitlines()) - 1
    share = shares_above(label, height, units, args.above)
    rest = f"{args.capacity:g},{args.shape:g},{args.drainage:g},{'' if args.melt is None else format(args.melt, 'g')}"
    lines = ["unit,share,capacity_mm,shape,drainage_days,degree_day_factor"]
    lines += [f"{u},{s:.5f},{rest}" for u, s in enumerate(share) if s > 0]
    args.out.write_text("\n".join(lines) + "\n")
    print(f"{args.out}: late ground in {len(lines) - 1} of {units} units")


if __name__ == "__main__":
    main()
