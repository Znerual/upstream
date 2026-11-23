"""Cuts the window of a raster that covers a smaller catchment out of a larger catchment's raster.

Format conversion only. Both catchments use the same terrain grid definition (same CRS and cell
size, origins differing by whole cells); the raster of the donor catchment (a `.bin` with a `.json`
header as written by `landcover_rasters.py` or `rasterize_crops.py`) is cropped to the grid of the
target catchment, cells outside the donor are set to the header's nodata value. This avoids
repeating a large download (HILDA+ is 2.7 GB) for a catchment inside one that already has the data.

Usage: uv run --project pipeline python -I pipeline/raster_window.py DONOR_RASTER TARGET_GRID OUT
(DONOR_RASTER and OUT are paths without suffix; TARGET_GRID is the target's grid/dem prefix).
"""

import argparse
import json
import pathlib

import numpy as np


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("donor", type=pathlib.Path)
    parser.add_argument("target", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    src = json.loads(args.donor.with_suffix(".json").read_text())
    dst = json.loads(args.target.with_suffix(".json").read_text())
    if src["crs"] != dst["crs"] or src["transform"][1] != dst["transform"][1] or src["transform"][5] != dst["transform"][5]:
        raise SystemExit("donor and target grids differ in CRS or cell size")
    cell = src["transform"][1]
    dx = (dst["transform"][0] - src["transform"][0]) / cell
    dy = (src["transform"][3] - dst["transform"][3]) / -src["transform"][5]
    if abs(dx - round(dx)) > 1e-6 or abs(dy - round(dy)) > 1e-6:
        raise SystemExit("grid origins differ by a fraction of a cell")
    col0, row0 = int(round(dx)), int(round(dy))
    dtype = np.dtype(src["dtype"])
    data = np.fromfile(args.donor.with_suffix(".bin"), dtype=dtype).reshape(src["rows"], src["cols"])
    nodata = src.get("nodata", 0)
    out = np.full((dst["rows"], dst["cols"]), nodata, dtype=dtype)
    r0, r1 = max(row0, 0), min(row0 + dst["rows"], src["rows"])
    c0, c1 = max(col0, 0), min(col0 + dst["cols"], src["cols"])
    if r1 > r0 and c1 > c0:
        out[r0 - row0:r1 - row0, c0 - col0:c1 - col0] = data[r0:r1, c0:c1]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    out.tofile(args.out.with_suffix(".bin"))
    header = dict(src, rows=dst["rows"], cols=dst["cols"], transform=dst["transform"])
    args.out.with_suffix(".json").write_text(json.dumps(header, indent=1))
    print(f"{args.out}: window rows {row0}.., cols {col0}.. of {args.donor.name}")


if __name__ == "__main__":
    main()
