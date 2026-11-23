"""Build a terrain model for a bounding box from the BEV ALS digital terrain model.

The Austrian Federal Office of Metrology and Surveying (BEV) publishes a 1 m airborne
laser-scanning terrain model (ALS DTM) as cloud-optimised GeoTIFF tiles of 50 x 50 km in
EPSG:3035, licence CC BY 4.0 (metadata: https://doi.org/10.48677/5f1a1cd9-1690-4b48-87ba-81016ce006fd).
The tiles carry overviews, so a coarser mosaic is read over HTTP without downloading the
full 1 m data.

Usage: uv run --project pipeline python -I pipeline/dem_bev.py OUT.tif
       --bbox LAT_MIN,LON_MIN,LAT_MAX,LON_MAX [--res 25]
"""

import argparse
import math
import pathlib

import rasterio
from pyproj import Transformer
from rasterio.merge import merge

TILE_URL = (
    "https://data.bev.gv.at/download/ALS/DTM/20240915/"
    "ALS_DTM_CRS3035RES50000mN{north}E{east}.tif"
)
TILE_SIZE = 50_000


def bbox_3035(lat_min: float, lon_min: float, lat_max: float, lon_max: float):
    to_laea = Transformer.from_crs(4326, 3035, always_xy=True)
    corners = [to_laea.transform(lon, lat) for lon in (lon_min, lon_max) for lat in (lat_min, lat_max)]
    xs, ys = zip(*corners)
    return min(xs), min(ys), max(xs), max(ys)


def tiles_for(bounds) -> list[str]:
    west, south, east, north = bounds
    urls = []
    for e in range(math.floor(west / TILE_SIZE), math.floor(east / TILE_SIZE) + 1):
        for n in range(math.floor(south / TILE_SIZE), math.floor(north / TILE_SIZE) + 1):
            urls.append(TILE_URL.format(north=n * TILE_SIZE, east=e * TILE_SIZE))
    return urls


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--res", type=float, default=25.0)
    args = parser.parse_args()
    bounds = bbox_3035(*(float(v) for v in args.bbox.split(",")))
    # Snap to the output grid so repeated runs give identical rasters.
    bounds = tuple(
        math.floor(v / args.res) * args.res if i < 2 else math.ceil(v / args.res) * args.res
        for i, v in enumerate(bounds)
    )
    sources = [rasterio.open(f"/vsicurl/{url}") for url in tiles_for(bounds)]
    mosaic, transform = merge(sources, bounds=bounds, res=args.res, nodata=-9999.0)
    profile = sources[0].profile | {
        "height": mosaic.shape[1],
        "width": mosaic.shape[2],
        "transform": transform,
        "compress": "deflate",
        "tiled": True,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with rasterio.open(args.out, "w", **profile) as dst:
        dst.write(mosaic)
    valid = mosaic[mosaic > -9999]
    print(f"{args.out}: {mosaic.shape[2]} x {mosaic.shape[1]} cells at {args.res} m, "
          f"elevation {valid.min():.0f} to {valid.max():.0f} m")


if __name__ == "__main__":
    main()
