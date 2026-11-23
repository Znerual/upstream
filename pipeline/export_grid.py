"""Convert a single-band GeoTIFF to a raw little-endian grid plus a JSON header.

Format conversion only: values are copied unchanged, no-data becomes NaN (float32) or
stays as given (integer types). The simulation reads the raw file directly.

Output: OUT.bin (row by row, north to south) and OUT.json with rows, cols, dtype,
transform (GDAL order: x0, dx, 0, y0, 0, dy), crs and nodata.

Optionally converts points to the grid's CRS: --point X,Y,EPSG prints the transformed
coordinates and the row and column they fall in. --latitude also writes OUT_lat.bin
(float32, latitude of every cell centre in degrees north), so the simulation needs no
map projection code.

Usage: uv run --project pipeline python -I pipeline/export_grid.py IN.tif OUT [--point X,Y,EPSG]
"""

import argparse
import json
import pathlib

import numpy as np
import rasterio
from pyproj import Transformer


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("src", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--point", action="append", default=[])
    parser.add_argument("--latitude", action="store_true")
    args = parser.parse_args()

    with rasterio.open(args.src) as src:
        data = src.read(1)
        nodata = src.nodata
        transform, crs = src.transform, src.crs
    if np.issubdtype(data.dtype, np.floating):
        data = data.astype("<f4")
        if nodata is not None:
            data[data == nodata] = np.nan
        nodata = "NaN"
    args.out.parent.mkdir(parents=True, exist_ok=True)
    data.tofile(args.out.with_suffix(".bin"))
    header = {
        "rows": int(data.shape[0]),
        "cols": int(data.shape[1]),
        "dtype": data.dtype.str,
        "transform": list(transform.to_gdal()),
        "crs": crs.to_string(),
        "nodata": nodata,
    }
    args.out.with_suffix(".json").write_text(json.dumps(header, indent=2))
    print(f"{args.out.with_suffix('.bin')}: {header['rows']} x {header['cols']} {header['dtype']}")

    if args.latitude:
        cols = np.arange(header["cols"]) + 0.5
        lat = np.empty((header["rows"], header["cols"]), dtype="<f4")
        to_geo = Transformer.from_crs(crs, 4326, always_xy=True)
        for r in range(header["rows"]):
            x, y = transform * (cols, np.full_like(cols, r + 0.5))
            lat[r] = to_geo.transform(x, y)[1]
        lat.tofile(args.out.parent / f"{args.out.name}_lat.bin")
        print(f"latitude {lat.min():.3f} to {lat.max():.3f} degrees north")

    for point in args.point:
        x, y, epsg = point.split(",")
        gx, gy = Transformer.from_crs(int(epsg), crs, always_xy=True).transform(float(x), float(y))
        col, row = ~transform * (gx, gy)
        print(f"point {x},{y} (EPSG:{epsg}) -> {gx:.1f},{gy:.1f} row {int(row)} col {int(col)}")


if __name__ == "__main__":
    main()
