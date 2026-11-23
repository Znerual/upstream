"""Converts the ISIMIP3b cut-outs of `isimip_download.py` to the plain files read by the Rust command
`upstream-cli climate patterns`.

Output per model and scenario in OUT/<model>/<scenario>/:
  dates.txt   one YYYY-MM-DD per day (the calendar of the model; no day is added or dropped)
  daily.bin   float32 little endian, days x cells x 4: t_min [C], t_max [C], precipitation
              [mm per day], relative humidity [percent]; cells in the row-major order of the cut-out
  meta.json   cell latitudes and longitudes, units, source file names
  gmt.txt     one global (area-weighted) mean near-surface temperature per day, K

Only unit conversions and concatenation happen here (K to C, kg m-2 s-1 to mm per day); the aggregation
and the fit are Rust.

Usage: uv run --project pipeline --with cftime python -I pipeline/export_climate_patterns.py RAW_DIR OUT_DIR
(cftime is needed for the 365-day calendars of some models.)
"""

import argparse
import json
import pathlib

import numpy as np
import pandas as pd
import xarray as xr

VARIABLES = ["tasmin", "tasmax", "pr", "hurs"]
LAST_YEAR = 2100


def read_series(folder: pathlib.Path, variable: str):
    """Concatenated cut-out of one variable: (dates, data[time, cells], lat, lon, files)."""
    files = sorted(folder.rglob("*.nc"), key=lambda p: p.name.rsplit("_", 2)[-2:])
    if not files:
        raise SystemExit(f"no cut-out files in {folder}")
    dates, blocks, grid = [], [], None
    for f in files:
        with xr.open_dataset(f) as ds:
            data = ds[variable].transpose("time", "lat", "lon")
            lat, lon = ds["lat"].values, ds["lon"].values
            if grid is None:
                grid = (lat, lon)
            elif not (np.array_equal(grid[0], lat) and np.array_equal(grid[1], lon)):
                raise SystemExit(f"{f}: grid differs from the first file")
            stamps = list(ds.indexes["time"].strftime("%Y-%m-%d"))
            keep = [i for i, d in enumerate(stamps) if int(d[:4]) <= LAST_YEAR]  # some runs continue to 2300
            dates += [stamps[i] for i in keep]
            blocks.append(data.values.reshape(data.shape[0], -1).astype(np.float64)[keep])
    return dates, np.concatenate(blocks), grid[0], grid[1], [f.name for f in files]


def read_global_mean(folder: pathlib.Path):
    """Daily global mean from the `select_bbox` + `compute_mean` result (csv or netCDF)."""
    csvs = sorted(folder.rglob("*.csv"))
    if csvs:
        frames = []
        for f in csvs:
            frame = pd.read_csv(f, comment="#")
            frames.append(frame)
        frame = pd.concat(frames).sort_values(frame.columns[0])
        return list(pd.to_datetime(frame.iloc[:, 0]).dt.strftime("%Y-%m-%d")), frame.iloc[:, 1].to_numpy(float)
    dates, data, *_ = read_series(folder, "tas")
    return dates, data.mean(axis=1)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    runs = sorted({tuple(p.name.split("_")[:2]) for p in args.raw.iterdir() if p.is_dir()})
    for gcm, scenario in runs:
        target = args.out / gcm / scenario
        gmt_dir = args.raw / f"{gcm}_{scenario}_tas_global-mean"
        regional = {v: args.raw / f"{gcm}_{scenario}_{v}_bbox" for v in VARIABLES}
        if not gmt_dir.is_dir() or not all(p.is_dir() and any(p.rglob("*.nc")) for p in regional.values()):
            print(f"skipping {gcm} {scenario}: downloads incomplete")
            continue
        if target.exists():
            print(f"{target} exists, kept")
            continue
        dates_ok = False
        series = {v: read_series(regional[v], v) for v in VARIABLES}
        dates = series["tasmin"][0]
        for v in VARIABLES:
            if series[v][0] != dates:
                print(f"skipping {gcm} {scenario}: dates of {v} differ from tasmin")
                break
        else:
            dates_ok = True
        if not dates_ok:
            continue
        gmt_dates, gmt = read_global_mean(gmt_dir)
        if gmt_dates != dates:
            # Monthly global means (CMIP6 Amon): every day of a month gets the monthly value.
            monthly = {d[:7]: v for d, v in zip(gmt_dates, gmt)}
            if not all(d[:7] in monthly for d in dates):
                raise SystemExit(f"{gcm} {scenario}: global mean does not cover the regional dates")
            gmt = np.array([monthly[d[:7]] for d in dates])
        daily = np.stack(
            [series["tasmin"][1] - 273.15, series["tasmax"][1] - 273.15, series["pr"][1] * 86400.0, series["hurs"][1]],
            axis=2,
        ).astype("<f4")
        target.mkdir(parents=True)
        (target / "dates.txt").write_text("\n".join(dates) + "\n")
        (target / "daily.bin").write_bytes(daily.tobytes())
        (target / "gmt.txt").write_text("\n".join(f"{v:.4f}" for v in gmt) + "\n")
        lat, lon = series["tasmin"][2], series["tasmin"][3]
        (target / "meta.json").write_text(
            json.dumps(
                {
                    "model": gcm,
                    "scenario": scenario,
                    "days": len(dates),
                    "cells": int(daily.shape[1]),
                    "lat": [float(v) for v in lat],
                    "lon": [float(v) for v in lon],
                    "variables": ["t_min_c", "t_max_c", "precipitation_mm_day", "relative_humidity_percent"],
                    "source": "ISIMIP3b bias-adjusted (w5e5), CC0 1.0"
                    if (args.raw / "jobs.json").exists()
                    else "CMIP6 raw output (Pangeo), licence per centre, see licences.json",
                    "files": {v: series[v][4] for v in VARIABLES},
                },
                indent=1,
            )
        )
        print(f"{gcm} {scenario}: {len(dates)} days, {daily.shape[1]} cells")


if __name__ == "__main__":
    main()
