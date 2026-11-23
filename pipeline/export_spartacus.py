"""Convert yearly SPARTACUS NetCDF files to raw grids and map a terrain grid onto them.

Format and coordinate conversion only, no values change:
- OUT/<VAR>.bin: float32, days x y x x, for RR, TN, TX (rows in the file's y order);
- OUT/dates.txt: one ISO date per day;
- OUT/index.bin: for every cell of the terrain grid (row by row), the flat index
  (y * nx + x) of the SPARTACUS cell containing its centre, as uint32; 2^32-1 outside;
- OUT/spartacus.json: sizes, variables and the terrain grid it was mapped for.

Usage: uv run --project pipeline python -I pipeline/export_spartacus.py SPARTACUS_DIR
       TERRAIN_PREFIX OUT
TERRAIN_PREFIX is a grid written by export_grid.py (prefix.json with transform and crs).
"""

import argparse
import json
import pathlib

import numpy as np
import xarray as xr
from pyproj import Transformer

VARIABLES = ("RR", "TN", "TX")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("spartacus", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)

    files = sorted(args.spartacus.glob("spartacus-*.nc"))
    handles = {v: open(args.out / f"{v}.bin", "wb") for v in VARIABLES}
    dates = []
    for path in files:
        with xr.open_dataset(path) as ds:
            for v in VARIABLES:
                handles[v].write(ds[v].values.astype("<f4").tobytes())
            dates += list(ds.time.values.astype("datetime64[D]").astype(str))
            x, y, crs = ds.x.values, ds.y.values, ds.attrs["crs"]
    for h in handles.values():
        h.close()
    (args.out / "dates.txt").write_text("\n".join(dates) + "\n")

    terrain = json.loads(args.terrain.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = terrain["transform"]
    rows, cols = terrain["rows"], terrain["cols"]
    cx = x0 + dx * (np.arange(cols) + 0.5)
    cy = y0 + dy * (np.arange(rows) + 0.5)
    gx, gy = np.meshgrid(cx, cy)
    sx, sy = Transformer.from_crs(terrain["crs"], crs, always_xy=True).transform(gx, gy)
    ix = np.rint((sx - x[0]) / (x[1] - x[0])).astype(np.int64)
    iy = np.rint((sy - y[0]) / (y[1] - y[0])).astype(np.int64)
    inside = (ix >= 0) & (iy >= 0) & (ix < len(x)) & (iy < len(y))
    index = np.where(inside, iy * len(x) + ix, 2**32 - 1).astype("<u4")
    index.tofile(args.out / "index.bin")

    header = {
        "days": len(dates),
        "ny": len(y),
        "nx": len(x),
        "variables": list(VARIABLES),
        "dtype": "<f4",
        "crs": crs,
        "terrain": str(args.terrain),
        "source": str(args.spartacus),
        "terrain_rows": rows,
        "terrain_cols": cols,
    }
    (args.out / "spartacus.json").write_text(json.dumps(header, indent=2))
    print(f"{len(dates)} days, {len(y)} x {len(x)} cells, {inside.mean() * 100:.1f} % of terrain cells mapped")


if __name__ == "__main__":
    main()
