"""Converts the EURO-CORDEX cut-outs of `cordex_download.py` into the monthly tables of the regional pattern fit.

Per run and experiment it writes `<out>/<gcm>__<rcm>__<member>/<experiment>.csv` with the columns
`year,month,gmt_k,tas_k,pr_kgm2s`: the mean of the model cells inside the box widened by `--margin`
degrees (the cells of the 0.11 degree grid have equal area to within a fraction of a percent, so the mean is not
weighted), the 2 m temperature and precipitation flux of that box, and the global mean temperature of the driving
global model (CMIP5, table Amon) for the same month. `<out>/runs.csv` lists the runs with their period, number of
cells and the mean annual precipitation of 1985-2005 for a plausibility check. Only complete runs (historical and
at least one scenario with precipitation and the driving model's global mean) are converted; `tas_k` is empty where
the temperature was not downloaded. The fit is `upstream-cli climate patterns-regional`.

Usage: uv run --project pipeline --with netcdf4 --with cftime python -I pipeline/cordex_convert.py RAW_DIR OUT_DIR
         --bbox S,W,N,E [--margin 0.25]
"""

import argparse
import csv
import pathlib

import numpy as np
import pandas as pd
import xarray as xr

CMIP5 = {"CNRM-CERFACS-CNRM-CM5": "CNRM-CM5", "ICHEC-EC-EARTH": "EC-EARTH", "IPSL-IPSL-CM5A-MR": "IPSL-CM5A-MR",
         "MOHC-HadGEM2-ES": "HadGEM2-ES", "MPI-M-MPI-ESM-LR": "MPI-ESM-LR", "NCC-NorESM1-M": "NorESM1-M"}


def box_series(folder: pathlib.Path, variable: str, bbox, margin: float) -> tuple[pd.Series, int]:
    """Monthly box mean of a variable from the cut-out files of one experiment."""
    south, west, north, east = bbox
    parts = []
    cells = 0
    for path in sorted(folder.glob(f"{variable}_*.nc")):
        with xr.open_dataset(path, decode_times=False) as raw:
            ds = xr.decode_cf(raw, decode_times=xr.coders.CFDatetimeCoder(use_cftime=True))
            lat = ds["lat"].values
            lon = ds["lon"].values
            lon = np.where(lon > 180, lon - 360, lon)
            mask = (lat >= south - margin) & (lat <= north + margin) & (lon >= west - margin) & (lon <= east + margin)
            cells = int(mask.sum())
            if cells == 0:
                raise SystemExit(f"{path}: no model cell inside the box")
            da = ds[variable]
            series = da.where(xr.DataArray(mask, dims=da.dims[1:])).mean(list(da.dims[1:])).load()
            parts.append(pd.Series(series.values.astype(float), index=[(t.year, t.month) for t in series["time"].values]))
    if not parts:
        raise FileNotFoundError(folder)
    out = pd.concat(parts)
    return out[~out.index.duplicated(keep="last")].sort_index(), cells


def global_series(raw: pathlib.Path, gcm: str, member: str, experiment: str) -> pd.Series:
    frame = pd.read_csv(raw / "gcm-global" / f"{CMIP5[gcm]}_{member}_{experiment}.csv")
    return pd.Series(frame["gmt_k"].values, index=list(zip(frame["year"], frame["month"])))


def month_index(series: pd.Series) -> pd.Series:
    """Series with (year, month) tuple index -> integer month index `12 year + month - 1`."""
    return pd.Series(series.values, index=[12 * y + m - 1 for y, m in series.index])


def fill_isolated_months(frame: pd.DataFrame) -> tuple[pd.DataFrame, list[int]]:
    """Fills months that are missing between two present months of the (integer month indexed) regional series (the
    HadGEM2-ES-driven runs of some RCMs lack December 2005, the month between their historical and RCP files) with the
    mean of the same calendar month in the five years before and after; returns the frame and the number of filled
    months (their indices are returned). Longer gaps stay missing. A year with one filled month differs in its mean from the model by a fraction of a
    percent."""
    present = set(frame.index[frame["pr_kgm2s"].notna()])
    first, last = min(present), max(present)
    rows = {}
    for t in range(first, last + 1):
        if t in present or t - 1 not in present or t + 1 not in present:
            continue
        neighbours = [t + 12 * d for d in range(-5, 6) if d and (t + 12 * d) in present]
        if len(neighbours) < 4:
            continue
        row = frame.loc[neighbours].mean()
        if t in frame.index:
            row["gmt_k"] = frame.at[t, "gmt_k"]
        rows[t] = row
    for t, row in rows.items():
        frame.loc[t] = row
    return frame.sort_index(), sorted(rows)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--margin", type=float, default=0.25)
    args = parser.parse_args()
    bbox = tuple(float(v) for v in args.bbox.split(","))
    args.out.mkdir(parents=True, exist_ok=True)
    summary = []
    for run_dir in sorted(p for p in args.raw.iterdir() if p.is_dir() and "__" in p.name):
        gcm, _rcm, member = run_dir.name.split("__")
        experiments = sorted(e.name for e in run_dir.iterdir() if e.is_dir())
        ready = [e for e in experiments if (run_dir / e / "pr.done").exists()
                 and (args.raw / "gcm-global" / f"{CMIP5[gcm]}_{member}_{e}.csv").exists()]
        if "historical" not in ready or not any(e.startswith("rcp") for e in ready):
            print(f"{run_dir.name}: incomplete ({ready}), skipped")
            continue
        if all((args.out / run_dir.name / f"{e}.csv").exists() for e in ready):
            continue
        frames, cells, bad_tas = {}, 0, False
        for experiment in ready:
            pr, cells = box_series(run_dir / experiment, "pr", bbox, args.margin)
            if not ((pr >= 0) & (pr < 1e-3)).all():
                # The published files of MOHC-HadGEM2-ES driven CCLM4-8-17 (v20150320) hold values of +-3e38 with a
                # SHA-256 equal to the one of the ESGF index: the data are broken at the source.
                print(f"{run_dir.name} {experiment}: implausible precipitation (outside 0..86 mm/day), run skipped")
                frames = {}
                break
            has_tas = (run_dir / experiment / "tas.done").exists()
            tas = box_series(run_dir / experiment, "tas", bbox, args.margin)[0] if has_tas else None
            if has_tas and not ((tas > 150) & (tas < 350)).all():
                # The NCC-NorESM1-M driven HIRHAM5 rcp85 file of 2051-2055 (v20190208) holds values of 0 and up to
                # 1e17 K: the temperature of such a run is left out (it is optional), its precipitation is kept.
                print(f"{run_dir.name} {experiment}: implausible temperature (outside 150..350 K), the run's temperature "
                      "left out")
                has_tas, bad_tas = False, True
            gmt = global_series(args.raw, gcm, member, experiment)
            frames[experiment] = pd.DataFrame({"gmt_k": month_index(gmt), "tas_k": month_index(tas) if has_tas else float("nan"),
                                               "pr_kgm2s": month_index(pr)})
        if not frames:
            continue
        if bad_tas:
            # A sensitivity from the historical years alone would rest on a fraction of a degree of warming.
            for frame in frames.values():
                frame["tas_k"] = float("nan")
        # Months missing between the historical and a scenario file are filled on the joined series and written to
        # the file whose driving model has the month (the scenario).
        filled = {}
        for experiment in [e for e in frames if e != "historical"]:
            joined = pd.concat([frames["historical"], frames[experiment]]).sort_index()
            joined = joined[~joined.index.duplicated(keep="last")]
            joined, keys = fill_isolated_months(joined)
            for t in keys:
                frames[experiment].loc[t] = joined.loc[t]
            frames[experiment] = frames[experiment].sort_index()
            n = len(keys)
            filled[experiment] = n
        for experiment, frame in frames.items():
            frame = frame.dropna(subset=["gmt_k", "pr_kgm2s"])
            target = args.out / run_dir.name / f"{experiment}.csv"
            target.parent.mkdir(parents=True, exist_ok=True)
            with open(target.with_suffix(".tmp"), "w", newline="") as handle:
                writer = csv.writer(handle)
                writer.writerow(["year", "month", "gmt_k", "tas_k", "pr_kgm2s"])
                for t, row in frame.iterrows():
                    year, month = divmod(int(t), 12)
                    writer.writerow([year, month + 1, f"{row.gmt_k:.4f}", "" if pd.isna(row.tas_k) else f"{row.tas_k:.4f}",
                                     f"{row.pr_kgm2s:.6e}"])
            target.with_suffix(".tmp").rename(target)
            ref = frame.loc[[t for t in frame.index if 1985 <= t // 12 <= 2005]]
            summary.append({"run": run_dir.name, "experiment": experiment, "cells": cells, "months": len(frame),
                            "filled_months": filled.get(experiment, 0),
                            "first_year": int(frame.index[0]) // 12, "last_year": int(frame.index[-1]) // 12,
                            "p_1985_2005_mm_per_year": round(float(ref["pr_kgm2s"].mean()) * 86400 * 365.25, 0)
                            if len(ref) else ""})
            print(summary[-1], flush=True)
    if summary:
        path = args.out / "runs.csv"
        known = pd.read_csv(path) if path.exists() else pd.DataFrame()
        pd.concat([known, pd.DataFrame(summary)]).to_csv(path, index=False)


if __name__ == "__main__":
    main()
