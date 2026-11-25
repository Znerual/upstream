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

Country mode (`--national`, docs/modules/country.md): SPARTACUS_DIR holds the national yearly files of
`spartacus_download.py --full` (RR/, TN/, TX/). The full cube of a country grid would not fit in memory
(53 GB), so the export is written per year, and only the cells with data (the country, about 84,000 of
191,000) are kept: OUT/<year>/RR.bin, TN.bin, TX.bin (float32, days x cells) and OUT/<year>/dates.txt,
OUT/years.txt, and an index.bin that points to the kept cells (the header has ny = 1, nx = kept cells).
`upstream-cli forcing` reads the years one after the other.
"""

import argparse
import contextlib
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
    parser.add_argument("--national", action="store_true", help="national yearly files, per-year compact export")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    if args.national:
        national(args)
        return

    files = sorted(args.spartacus.glob("spartacus-*.nc"))
    dates = []
    with contextlib.ExitStack() as stack:
        handles = {v: stack.enter_context(open(args.out / f"{v}.bin", "wb")) for v in VARIABLES}
        for path in files:
            with xr.open_dataset(path) as ds:
                for v in VARIABLES:
                    handles[v].write(ds[v].values.astype("<f4").tobytes())
                dates += list(ds.time.values.astype("datetime64[D]").astype(str))
                x, y, crs = ds.x.values, ds.y.values, ds.attrs["crs"]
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


def national(args) -> None:
    years = sorted(int(p.stem.rsplit("_", 1)[1]) for p in (args.spartacus / "RR").glob("SPARTACUS2-DAILY_RR_*.nc"))
    first = xr.open_dataset(args.spartacus / "RR" / f"SPARTACUS2-DAILY_RR_{years[0]}.nc")
    x, y, crs = first.x.values, first.y.values, first.attrs["crs"]
    valid = np.isfinite(first["RR"].isel(time=slice(0, 31)).values).any(axis=0)
    first.close()
    flat = np.flatnonzero(valid.ravel())
    compact = np.full(valid.size, 2**32 - 1, dtype=np.int64)
    compact[flat] = np.arange(len(flat))
    done = []
    for year in years:
        folder = args.out / str(year)
        if (folder / "dates.txt").exists():
            done.append(year)
            continue
        folder.mkdir(parents=True, exist_ok=True)
        dates = None
        for v in VARIABLES:
            with xr.open_dataset(args.spartacus / v / f"SPARTACUS2-DAILY_{v}_{year}.nc") as ds:
                if ds.x.size != len(x) or ds.y.size != len(y):
                    raise SystemExit(f"{v} {year}: another grid")
                values = ds[v].values.reshape(ds[v].shape[0], -1)[:, flat].astype("<f4")
                values.tofile(folder / f"{v}.bin")
                d = list(ds.time.values.astype("datetime64[D]").astype(str))
                if dates is not None and d != dates:
                    raise SystemExit(f"{v} {year}: other days")
                dates = d
        (folder / "dates.txt").write_text("\n".join(dates) + "\n")
        done.append(year)
        print(f"{year}: {len(dates)} days", flush=True)
    (args.out / "years.txt").write_text("\n".join(str(y_) for y_ in done) + "\n")

    terrain = json.loads(args.terrain.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = terrain["transform"]
    rows, cols = terrain["rows"], terrain["cols"]
    index = np.full(rows * cols, 2**32 - 1, dtype="<u4")
    to_sp = Transformer.from_crs(terrain["crs"], crs, always_xy=True)
    cx = x0 + dx * (np.arange(cols) + 0.5)
    for r in range(rows):
        sx, sy = to_sp.transform(cx, np.full(cols, y0 + dy * (r + 0.5)))
        ix = np.rint((sx - x[0]) / (x[1] - x[0])).astype(np.int64)
        iy = np.rint((sy - y[0]) / (y[1] - y[0])).astype(np.int64)
        inside = (ix >= 0) & (iy >= 0) & (ix < len(x)) & (iy < len(y))
        full = np.where(inside, iy * len(x) + ix, 0)
        index[r * cols:(r + 1) * cols] = np.where(inside, compact[full], 2**32 - 1).astype("<u4")
    index.tofile(args.out / "index.bin")
    header = {
        "days": None, "ny": 1, "nx": len(flat), "variables": list(VARIABLES), "dtype": "<f4", "crs": crs,
        "layout": "per-year", "years": done, "full_grid": [len(y), len(x)],
        "terrain": str(args.terrain), "source": str(args.spartacus), "terrain_rows": rows, "terrain_cols": cols,
    }
    (args.out / "spartacus.json").write_text(json.dumps(header, indent=2))
    mapped = (index != 2**32 - 1).mean()
    print(f"{len(done)} years, {len(flat)} cells with data, {mapped * 100:.1f} % of terrain cells mapped")


if __name__ == "__main__":
    main()
