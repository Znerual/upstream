"""Build a terrain model for a bounding box from the Copernicus DEM GLO-90.

The country model (docs/modules/country.md) needs terrain beyond the national border: rivers
that enter Austria (Inn from the Engadin, the Bavarian Inn below Kufstein, the upper Drau) carry
foreign headwaters, and the national BEV terrain model ends at the border. GLO-90 (about 90 m,
1 x 1 degree Cloud Optimized GeoTIFF tiles on the AWS open data registry,
https://registry.opendata.aws/copernicus-dem/) covers the whole continent. Licence: "available
worldwide with a free license", attribution for adapted data "produced using Copernicus WorldDEM-90
(c) DLR e.V. 2010-2014 and (c) Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by
the European Union and ESA; all rights reserved"; commercial use still to be checked in the ESA licence
(docs/verification.md, section 12).

Format conversion only: the tiles are mosaicked and resampled (average of the GLO-90 cells) onto a
grid in EPSG:3035 (the BEV grid's CRS) at the given resolution; no hydrological processing (that is
Rust: `upstream-cli country network`). Tiles are cached in RAW_DIR.

Usage: uv run --project pipeline python -I pipeline/dem_copernicus.py OUT.tif RAW_DIR
       --bbox LAT_MIN,LON_MIN,LAT_MAX,LON_MAX [--res 200]
"""

import argparse
import math
import pathlib
import urllib.request

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.warp import Resampling, reproject

TILE_URL = ("https://copernicus-dem-90m.s3.amazonaws.com/Copernicus_DSM_COG_30_{ns}{lat:02d}_00_{ew}{lon:03d}_00_DEM/"
            "Copernicus_DSM_COG_30_{ns}{lat:02d}_00_{ew}{lon:03d}_00_DEM.tif")


def tile(raw: pathlib.Path, lat: int, lon: int) -> pathlib.Path | None:
    """Local copy of the tile whose south-west corner is (lat, lon); None where the registry has
    no tile (open sea)."""
    ns, ew = ("N" if lat >= 0 else "S"), ("E" if lon >= 0 else "W")
    url = TILE_URL.format(ns=ns, lat=abs(lat), ew=ew, lon=abs(lon))
    target = raw / url.rsplit("/", 1)[1]
    if not target.exists():
        raw.mkdir(parents=True, exist_ok=True)
        try:
            with urllib.request.urlopen(url, timeout=300) as response:
                target.with_suffix(".part").write_bytes(response.read())
        except OSError as error:
            print(f"no tile {lat} {lon}: {error}")
            return None
        target.with_suffix(".part").rename(target)
    return target


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--res", type=float, default=200.0)
    args = parser.parse_args()
    lat0, lon0, lat1, lon1 = (float(v) for v in args.bbox.split(","))
    to_laea = Transformer.from_crs(4326, 3035, always_xy=True)
    xs, ys = [], []
    for lat in np.linspace(lat0, lat1, 21):
        for lon in np.linspace(lon0, lon1, 21):
            x, y = to_laea.transform(lon, lat)
            xs.append(x)
            ys.append(y)
    r = args.res
    west, south = math.floor(min(xs) / r) * r, math.floor(min(ys) / r) * r
    east, north = math.ceil(max(xs) / r) * r, math.ceil(max(ys) / r) * r
    cols, rows = int(round((east - west) / r)), int(round((north - south) / r))
    transform = rasterio.transform.from_origin(west, north, r, r)
    out = np.full((rows, cols), np.nan, dtype=np.float32)
    count = 0
    for lat in range(math.floor(lat0) - 1, math.ceil(lat1) + 1):
        for lon in range(math.floor(lon0) - 1, math.ceil(lon1) + 1):
            path = tile(args.raw, lat, lon)
            if path is None:
                continue
            with rasterio.open(path) as src:
                part = np.full((rows, cols), np.nan, dtype=np.float32)
                reproject(source=rasterio.band(src, 1), destination=part, dst_transform=transform,
                          dst_crs="EPSG:3035", dst_nodata=np.nan, resampling=Resampling.average)
            fill = np.isnan(out) & ~np.isnan(part)
            out[fill] = part[fill]
            count += 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    profile = {"driver": "GTiff", "height": rows, "width": cols, "count": 1, "dtype": "float32",
               "crs": "EPSG:3035", "transform": transform, "nodata": np.nan, "compress": "deflate",
               "tiled": True}
    with rasterio.open(args.out, "w", **profile) as dst:
        dst.write(out, 1)
    valid = out[~np.isnan(out)]
    print(f"{args.out}: {cols} x {rows} cells at {r:.0f} m from {count} tiles, "
          f"elevation {valid.min():.0f} to {valid.max():.0f} m, {np.isnan(out).mean() * 100:.2f} % no data")


if __name__ == "__main__":
    main()
