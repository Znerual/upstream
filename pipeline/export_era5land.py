"""Convert ERA5-Land point time series to raw hourly arrays and map a terrain grid to nodes.

Format and coordinate conversion only; values keep their ERA5 units, nothing is
aggregated (daily statistics and unit conversions are done in Rust):
- OUT/node_<i>.bin: float32, hours x 7 variables in the order
  t2m [K], d2m [K], tp [m per hour], ssrd [J m-2 per hour], u10 [m/s], v10 [m/s], sp [Pa];
- OUT/era5land.json: node list (name, latitude, longitude), first hour (UTC), number of
  hours, variable names and units;
- OUT/index.bin: for every cell of the terrain grid (row by row) the index of the nearest
  node as uint32, 2^32-1 where the cell is outside the label grid's catchment or no node
  was downloaded.

Usage: uv run --project pipeline python -I pipeline/export_era5land.py NODE_CACHE LABELS_PREFIX OUT
       [--lattice LAT_STEP,LON_STEP]   (the node lattice of era5land_points.py, default 0.1,0.1)
       [--nearest-available]           (cells whose node is not downloaded take the nearest downloaded node
                                        of the lattice; for a provisional build while downloads run)
NODE_CACHE holds one directory per node named <lat>_<lon> (era5land_points.py output).
"""

import argparse
import json
import pathlib

import numpy as np
import xarray as xr
from pyproj import Transformer
from rasterio.transform import Affine

VARIABLES = [("t2m", "K"), ("d2m", "K"), ("tp", "m"), ("ssrd", "J m-2"), ("u10", "m s-1"), ("v10", "m s-1"), ("sp", "Pa")]
STEP = 0.1


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("cache", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--lattice", default=f"{STEP},{STEP}")
    parser.add_argument("--nearest-available", action="store_true")
    args = parser.parse_args()
    la, lo = (float(v) for v in args.lattice.split(","))
    args.out.mkdir(parents=True, exist_ok=True)

    header = json.loads(args.labels.with_suffix(".json").read_text())
    rows, cols = header["rows"], header["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(rows, cols)
    inside = labels != 2**32 - 1
    transform = Affine.from_gdal(*header["transform"])
    r, c = np.nonzero(inside)
    x, y = transform * (c + 0.5, r + 0.5)
    lon, lat = Transformer.from_crs(header["crs"], 4326, always_xy=True).transform(x, y)
    keys = np.array([f"{round(round(a / la) * la, 1):.1f}_{round(round(o / lo) * lo, 1):.1f}" for a, o in zip(lat, lon)])
    names = sorted(set(keys))
    missing = [n for n in names if not (args.cache / n).is_dir()]
    if missing and args.nearest_available:
        have = [n for n in names if n not in missing]
        if not have:
            raise SystemExit("no node of the lattice downloaded yet")
        coords = np.array([[float(v) for v in n.split("_")] for n in have])
        swap = {}
        for n in missing:
            a, o = (float(v) for v in n.split("_"))
            d = (coords[:, 0] - a) ** 2 + ((coords[:, 1] - o) * np.cos(np.radians(a))) ** 2
            swap[n] = have[int(np.argmin(d))]
        keys = np.array([swap.get(k, k) for k in keys])
        names = sorted(set(keys))
        print(f"{len(missing)} nodes not downloaded yet: their cells take the nearest downloaded node")
    elif missing:
        raise SystemExit(f"nodes not downloaded yet: {missing}")

    nodes, first, hours = [], None, None
    for i, name in enumerate(names):
        ds = xr.merge([xr.open_dataset(f) for f in sorted((args.cache / name).glob("*.nc"))], compat="override")
        times = ds.valid_time.values
        if first is None:
            first, hours = times[0], len(times)
        elif times[0] != first or len(times) != hours:
            raise SystemExit(f"node {name} covers a different period")
        block = np.stack([ds[v].values.astype("<f4") for v, _ in VARIABLES], axis=1)
        block.tofile(args.out / f"node_{i}.bin")
        lat_s, lon_s = name.split("_")
        nodes.append({"name": name, "latitude": float(lat_s), "longitude": float(lon_s)})

    lookup = {n: i for i, n in enumerate(names)}
    index = np.full((rows, cols), 2**32 - 1, dtype="<u4")
    index[r, c] = [lookup[k] for k in keys]
    index.tofile(args.out / "index.bin")
    meta = {
        "nodes": nodes,
        "first_hour_utc": str(np.datetime_as_string(first, unit="h")),
        "hours": int(hours),
        "variables": [{"name": v, "unit": u} for v, u in VARIABLES],
        "dtype": "<f4",
        "terrain_rows": rows,
        "terrain_cols": cols,
    }
    (args.out / "era5land.json").write_text(json.dumps(meta, indent=2))
    print(f"{len(nodes)} nodes, {hours} hours from {meta['first_hour_utc']}")


if __name__ == "__main__":
    main()
