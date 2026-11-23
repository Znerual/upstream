"""GLWD v2 wetland class layers as rasters of area percent on a terrain grid.

Format conversion only: for every requested class of the Global Lakes and Wetlands Database
version 2.0 (Lehner et al. 2025, ESSD 17, 2277-2329, doi:10.5194/essd-17-2277-2025; data
doi:10.6084/m9.figshare.28519994, CC BY 4.0, checked 2026-11-23) the area layer (hectares x 10
per 15 arc-second cell) is read windowed from the downloaded zip, converted to percent of the
cell's area (geodesic cell area on the WGS84 ellipsoid) and sampled onto the terrain grid by
nearest neighbour. Which classes count as wetland, and the unit shares, are decided by
`upstream-cli wetlands extent` (Rust).

Output per class: OUT-class-NN.bin (uint16, row by row, percent 0..100, 65535 = no data) and
OUT-class-NN.json (grid header plus source). Classes whose window holds no area are skipped.

Usage:
  uv run --project pipeline python -I pipeline/wetland_rasters.py glwd TERRAIN OUT ZIP CLASS...
(TERRAIN is the grid prefix such as data/processed/<catchment>/grid/dem; ZIP is
GLWD_v2_0_area_by_class_ha_tif.zip.)
"""

import argparse
import json
import pathlib

import numpy as np
import rasterio
from pyproj import Geod
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject
from rasterio.windows import from_bounds

from pyproj import Transformer

NODATA = 65535

INNER = "GLWD_v2_0_area_by_class_ha/GLWD_v2_0_class_{cls:02d}_ha_x10.tif"
SOURCE = "GLWD v2.0, Lehner et al. 2025, CC BY 4.0"


def read_header(terrain: pathlib.Path) -> tuple[dict, Affine]:
    header = json.loads(terrain.with_suffix(".json").read_text())
    return header, Affine.from_gdal(*header["transform"])


def grid_bounds_lonlat(header: dict, transform: Affine) -> tuple[float, float, float, float]:
    """West, south, east, north of the grid in degrees (corners and edge midpoints)."""
    xs = [transform.c, transform.c + transform.a * header["cols"]]
    ys = [transform.f, transform.f + transform.e * header["rows"]]
    to_geo = Transformer.from_crs(header["crs"], 4326, always_xy=True)
    pts = [to_geo.transform(x, y) for x in xs for y in ys]
    pts += [to_geo.transform(0.5 * (xs[0] + xs[1]), y) for y in ys]
    pts += [to_geo.transform(x, 0.5 * (ys[0] + ys[1])) for x in xs]
    lons, lats = zip(*pts)
    return min(lons), min(lats), max(lons), max(lats)


def cell_area_ha(transform: Affine, shape: tuple[int, int]) -> np.ndarray:
    """Geodesic area of every source cell in hectares (one value per row; equal along a row)."""
    geod = Geod(ellps="WGS84")
    rows = []
    for r in range(shape[0]):
        lat0, lat1 = transform.f + r * transform.e, transform.f + (r + 1) * transform.e
        lon0, lon1 = transform.c, transform.c + transform.a
        area, _ = geod.polygon_area_perimeter([lon0, lon1, lon1, lon0], [lat0, lat0, lat1, lat1])
        rows.append(abs(area) / 1e4)
    return np.array(rows)[:, None]


def glwd(terrain: pathlib.Path, out: pathlib.Path, zip_path: pathlib.Path, classes: list[int]) -> None:
    header, transform = read_header(terrain)
    west, south, east, north = grid_bounds_lonlat(header, transform)
    pad = 0.01
    for cls in classes:
        with rasterio.open(f"/vsizip/{zip_path}/{INNER.format(cls=cls)}") as src:
            window = from_bounds(west - pad, south - pad, east + pad, north + pad, src.transform)
            window = window.round_offsets().round_lengths()
            data = src.read(1, window=window).astype("float64")
            win_transform = src.window_transform(window)
            nodata = src.nodata
        if nodata is not None:
            data[data == nodata] = 0.0
        pct = data / 10.0 / cell_area_ha(win_transform, data.shape) * 100.0
        pct = np.clip(np.rint(pct), 0, 100).astype("uint16")
        if pct.max() == 0:
            print(f"class {cls:02d}: no area in the window, skipped")
            continue
        grid = np.full((header["rows"], header["cols"]), NODATA, dtype="<u2")
        reproject(
            pct, grid, src_transform=win_transform, src_crs="EPSG:4326", src_nodata=NODATA,
            dst_transform=transform, dst_crs=header["crs"], dst_nodata=NODATA,
            resampling=Resampling.nearest, init_dest_nodata=True,
        )
        name = out.parent / f"{out.name}-class-{cls:02d}"
        name.parent.mkdir(parents=True, exist_ok=True)
        grid.astype("<u2").tofile(name.with_suffix(".bin"))
        meta = dict(header, dtype="<u2", nodata=NODATA, source=SOURCE, glwd_class=cls)
        name.with_suffix(".json").write_text(json.dumps(meta, indent=2))
        valid = grid != NODATA
        print(f"{name.with_suffix('.bin')}: mean {grid[valid].mean():.2f} % of the grid, max {grid[valid].max()} %")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="source", required=True)
    p = sub.add_parser("glwd")
    p.add_argument("terrain", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("zip", type=pathlib.Path)
    p.add_argument("classes", type=int, nargs="+")
    args = parser.parse_args()
    glwd(args.terrain, args.out, args.zip, args.classes)


if __name__ == "__main__":
    main()
