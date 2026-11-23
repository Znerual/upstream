"""Delineate a catchment above a gauge and split it into elevation bands.

Derives D8 flow directions from the terrain model with pyflwdir, snaps the gauge to the
cell whose upstream area best matches the published catchment area, and writes:
- <out>/mask.tif: catchment mask on the terrain grid (1 inside, 0 outside);
- <out>/bands.tif: elevation band index per cell (0 = lowest, 255 outside);
- <out>/catchment.json: outlet, areas, band limits and area fractions.

Usage: uv run --project pipeline python -I pipeline/catchment.py DEM.tif OUT_DIR
       --outlet X,Y --outlet-crs EPSG --area KM2 [--band-width 200] [--snap 1000]
"""

import argparse
import json
import pathlib

import numpy as np
import pyflwdir
import rasterio
from pyproj import Transformer


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("dem", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--outlet", required=True, help="X,Y of the gauge")
    parser.add_argument("--outlet-crs", type=int, required=True)
    parser.add_argument("--area", type=float, required=True, help="published area, km2")
    parser.add_argument("--band-width", type=float, default=200.0, help="m")
    parser.add_argument("--snap", type=float, default=1000.0, help="search radius, m")
    args = parser.parse_args()

    with rasterio.open(args.dem) as src:
        dem = src.read(1)
        profile = src.profile
        transform = src.transform
        crs = src.crs
    nodata = profile["nodata"]
    cell_km2 = abs(transform.a * transform.e) / 1e6

    flw = pyflwdir.from_dem(data=dem, nodata=nodata, transform=transform, latlon=False)
    upstream_km2 = flw.upstream_area(unit="km2")

    to_grid = Transformer.from_crs(args.outlet_crs, crs.to_epsg(), always_xy=True)
    x, y = to_grid.transform(*(float(v) for v in args.outlet.split(",")))
    col, row = ~transform * (x, y)
    radius = int(args.snap / abs(transform.a))
    r0, c0 = int(row), int(col)
    window = upstream_km2[r0 - radius : r0 + radius + 1, c0 - radius : c0 + radius + 1]
    dr, dc = np.unravel_index(np.argmin(np.abs(window - args.area)), window.shape)
    row, col = r0 - radius + dr, c0 - radius + dc
    snapped_x, snapped_y = transform * (col + 0.5, row + 0.5)
    snap_distance = float(np.hypot(snapped_x - x, snapped_y - y))

    mask = flw.basins(xy=([snapped_x], [snapped_y])) > 0
    area_km2 = float(mask.sum() * cell_km2)
    elevations = dem[mask]

    low = np.floor(elevations.min() / args.band_width) * args.band_width
    high = np.ceil(elevations.max() / args.band_width) * args.band_width
    limits = np.arange(low, high + args.band_width, args.band_width)
    band = np.full(dem.shape, 255, dtype=np.uint8)
    band[mask] = np.clip(np.digitize(dem[mask], limits) - 1, 0, len(limits) - 2)

    bands = []
    for i in range(len(limits) - 1):
        inside = band == i
        if inside.any():
            bands.append({
                "index": i,
                "lower_m": float(limits[i]),
                "upper_m": float(limits[i + 1]),
                "mean_elevation_m": float(dem[inside].mean()),
                "area_km2": float(inside.sum() * cell_km2),
                "fraction": float(inside.sum() / mask.sum()),
            })

    args.out.mkdir(parents=True, exist_ok=True)
    raster = profile | {"dtype": "uint8", "nodata": 255, "compress": "deflate"}
    with rasterio.open(args.out / "mask.tif", "w", **(raster | {"nodata": None})) as dst:
        dst.write(mask.astype(np.uint8), 1)
    with rasterio.open(args.out / "bands.tif", "w", **raster) as dst:
        dst.write(band, 1)
    summary = {
        "dem": str(args.dem),
        "crs": crs.to_string(),
        "outlet_given": [x, y],
        "outlet_snapped": [snapped_x, snapped_y],
        "snap_distance_m": snap_distance,
        "published_area_km2": args.area,
        "delineated_area_km2": area_km2,
        "elevation_min_m": float(elevations.min()),
        "elevation_max_m": float(elevations.max()),
        "elevation_mean_m": float(elevations.mean()),
        "bands": bands,
    }
    (args.out / "catchment.json").write_text(json.dumps(summary, indent=2))
    print(f"area {area_km2:.1f} km2 (published {args.area}), snapped {snap_distance:.0f} m, "
          f"elevation {elevations.min():.0f}-{elevations.max():.0f} m, {len(bands)} bands")


if __name__ == "__main__":
    main()
