"""Aggregate SPARTACUS daily grids to the elevation bands of a catchment, and convert the
gauge record to runoff depth.

Each terrain-model cell inside the catchment is mapped to the SPARTACUS 1 km cell that
contains it, so a band's forcing is the area-weighted mean over its own cells.

Writes to OUT_DIR:
- spartacus_bands.csv: date, band, precipitation_mm, t_min_c, t_max_c
- bands.csv: band, fraction, mean_elevation_m
- discharge.csv: date, q_m3s, runoff_mm (observed, from the eHYD daily file)

Usage: uv run --project pipeline python -I pipeline/forcing_bands.py CATCHMENT_DIR
       SPARTACUS_DIR EHYD_Q_FILE OUT_DIR
"""

import argparse
import csv
import datetime as dt
import json
import pathlib

import numpy as np
import rasterio
import xarray as xr
from pyproj import Transformer


def band_weights(catchment: pathlib.Path, grid: xr.Dataset) -> dict[int, tuple[np.ndarray, np.ndarray, np.ndarray]]:
    """Return per band the SPARTACUS (row, col) indices and their area weights."""
    with rasterio.open(catchment / "bands.tif") as src:
        band = src.read(1)
        transform = src.transform
        crs = src.crs
    rows, cols = np.nonzero(band != 255)
    xs, ys = rasterio.transform.xy(transform, rows, cols)
    to_grid = Transformer.from_crs(crs, grid.attrs["crs"], always_xy=True)
    gx, gy = to_grid.transform(np.asarray(xs), np.asarray(ys))
    x0, dx = float(grid.x[0]), float(grid.x[1] - grid.x[0])
    y0, dy = float(grid.y[0]), float(grid.y[1] - grid.y[0])
    ix = np.rint((gx - x0) / dx).astype(int)
    iy = np.rint((gy - y0) / dy).astype(int)
    if ix.min() < 0 or iy.min() < 0 or ix.max() >= grid.sizes["x"] or iy.max() >= grid.sizes["y"]:
        raise SystemExit("catchment extends beyond the SPARTACUS download box")
    weights = {}
    for b in np.unique(band[rows, cols]):
        sel = band[rows, cols] == b
        flat = iy[sel] * grid.sizes["x"] + ix[sel]
        cells, counts = np.unique(flat, return_counts=True)
        weights[int(b)] = (cells // grid.sizes["x"], cells % grid.sizes["x"], counts / counts.sum())
    return weights


def read_discharge(path: pathlib.Path) -> list[tuple[dt.date, float]]:
    lines = path.read_text(encoding="latin-1").splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith("Werte:")) + 1
    series = []
    for line in lines[start:]:
        stamp, _, value = line.partition(";")
        try:
            q = float(value.strip().replace(",", "."))
        except ValueError:
            continue
        series.append((dt.datetime.strptime(stamp.strip(), "%d.%m.%Y %H:%M:%S").date(), q))
    return series


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catchment", type=pathlib.Path)
    parser.add_argument("spartacus", type=pathlib.Path)
    parser.add_argument("discharge", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary = json.loads((args.catchment / "catchment.json").read_text())

    files = sorted(args.spartacus.glob("spartacus-*.nc"))
    weights = None
    with open(args.out / "spartacus_bands.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["date", "band", "precipitation_mm", "t_min_c", "t_max_c"])
        for path in files:
            with xr.open_dataset(path) as grid:
                if weights is None:
                    weights = band_weights(args.catchment, grid)
                data = {v: grid[v].values for v in ("RR", "TN", "TX")}
                dates = grid.time.values.astype("datetime64[D]").astype(str)
            for t, date in enumerate(dates):
                for b, (iy, ix, w) in weights.items():
                    values = [float(np.sum(data[v][t, iy, ix] * w)) for v in ("RR", "TN", "TX")]
                    writer.writerow([date, b, *(f"{v:.2f}" for v in values)])
            print(path.name, flush=True)

    with open(args.out / "bands.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["band", "fraction", "mean_elevation_m"])
        for band in summary["bands"]:
            writer.writerow([band["index"], f"{band['fraction']:.6f}", f"{band['mean_elevation_m']:.1f}"])

    area = summary["published_area_km2"]
    with open(args.out / "discharge.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["date", "q_m3s", "runoff_mm"])
        for date, q in read_discharge(args.discharge):
            writer.writerow([date.isoformat(), f"{q:.3f}", f"{q * 86.4 / area:.4f}"])


if __name__ == "__main__":
    main()
