"""Height bands of the units of a country model for snow and rain: equal areas, with their air temperature and rain.

Every unit is one column at its mean height. In the mountains rain and snow, melt and pack differ over the height of a unit;
the bands carry them (`upstream_sim::land::HeightBand`, docs/research/flood-peaks.md, sections 18 and 19). The bands of a unit
hold equal areas of the terrain grid; the temperature of a band is that of the unit less `--lapse` times its height above
the unit's mean, and the rain can rise with height (`--gradient`, 0: the same on all bands).

Usage: uv run --project pipeline python -I pipeline/height_bands.py UNITS_DIR DEM_BIN OUT [--bands 5] [--lapse 6.0] [--gradient 0.0]
  UNITS_DIR  units folder (labels.bin on the grid of DEM_BIN, units.csv)
  DEM_BIN    heights in m, float32, NaN outside
  OUT        table `unit,share,temperature_k,precipitation`
"""

import argparse
import pathlib

import numpy as np


def bands_of(height: np.ndarray, count: int, lapse_k_km: float, gradient_km: float) -> list:
    """(share, temperature less the unit's, relative rain) of the bands of one unit, from the lowest."""
    parts = np.array_split(np.sort(height.astype(float)), count)
    share = np.array([len(p) for p in parts]) / len(height)
    above_km = np.array([p.mean() for p in parts]) / 1000.0
    above_km -= (above_km * share).sum()
    rain = np.clip(1.0 + gradient_km * above_km, 0.4, 2.0)
    return list(zip(share, -lapse_k_km * above_km, rain / (rain * share).sum()))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("dem", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bands", type=int, default=5)
    parser.add_argument("--lapse", type=float, default=6.0, help="K per km")
    parser.add_argument("--gradient", type=float, default=0.0, help="relative rain per km")
    args = parser.parse_args()
    label = np.fromfile(args.units / "labels.bin", "<u4")
    height = np.fromfile(args.dem, "<f4")
    if label.size != height.size:
        raise SystemExit(f"{args.dem} is not on the grid of {args.units}/labels.bin")
    units = len((args.units / "units.csv").read_text().splitlines()) - 1
    cell = np.flatnonzero((label < units) & np.isfinite(height))
    cell = cell[np.argsort(label[cell], kind="stable")]
    start = np.searchsorted(label[cell], np.arange(units + 1))
    lines = ["unit,share,temperature_k,precipitation"]
    for unit in range(units):
        own = height[cell[start[unit]:start[unit + 1]]]
        if len(own) >= args.bands:
            lines += [f"{unit},{s:.5f},{t:.3f},{p:.4f}" for s, t, p in bands_of(own, args.bands, args.lapse, args.gradient)]
    args.out.write_text("\n".join(lines) + "\n")
    print(f"{args.out}: {args.bands} bands in {units} units")


if __name__ == "__main__":
    main()
