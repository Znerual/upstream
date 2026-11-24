"""Convert the ERA5-Land soil temperature point series to daily means, one CSV per node.

Input: the directories written by `era5land_soil_points.py` (one NetCDF file with stl1..stl4 and one
with sde per node). Output OUT/<lat>_<lon>.csv with the columns
date, stl1, stl2, stl3, stl4 (soil temperature of the layers 0-7, 7-28, 28-100 and 100-289 cm,
daily mean of the hourly values, degC) and sde (snow depth, daily mean, m). The day is the UTC day.
Format conversion and daily means only; frost metrics are computed in Rust (`upstream-cli frost validate`).
Existing outputs are kept.

Usage: uv run --project pipeline python -I pipeline/export_soil_temperature.py NODE_CACHE OUT
"""

import argparse
import pathlib

import xarray as xr


def convert(node: pathlib.Path, target: pathlib.Path) -> None:
    frames = []
    for path in sorted(node.glob("*.nc")):
        with xr.open_dataset(path) as ds:
            ds = ds.drop_vars([v for v in ("latitude", "longitude", "number", "expver") if v in ds.coords or v in ds.data_vars], errors="ignore")
            frames.append(ds.load())
    merged = xr.merge(frames)
    daily = merged.resample(valid_time="1D").mean()
    frame = daily.to_dataframe()
    for name in ("stl1", "stl2", "stl3", "stl4"):
        frame[name] = frame[name] - 273.15
    frame.index = frame.index.strftime("%Y-%m-%d")
    frame.index.name = "date"
    frame[["stl1", "stl2", "stl3", "stl4", "sde"]].to_csv(target, float_format="%.3f")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("node_cache", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for node in sorted(p for p in args.node_cache.iterdir() if p.is_dir() and p.suffix != ".part"):
        target = args.out / f"{node.name}.csv"
        if target.exists():
            continue
        convert(node, target)
        print(node.name, flush=True)


if __name__ == "__main__":
    main()
