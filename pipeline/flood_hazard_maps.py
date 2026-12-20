"""River flood hazard maps cut to the window of a terrain grid, at their own resolution.

Format conversion only: the water depth of every map cell inside the window that covers the
terrain grid, unchanged (no resampling, no statistics); no data becomes NaN. The overlay with the
units, the land use and the population is done in Rust (`upstream-cli flood exposure`,
sim/upstream-cli/src/flood_cmd.rs). The maps must be in the CRS of the terrain grid.

Source (licence verified on the provider page, copyright.txt of the download folder):
  jrc-efas   JRC river flood hazard maps for Europe and the Mediterranean Basin, return periods 10, 20,
             50, 100, 200 and 500 years, 100 m, ETRS89-LAEA (EPSG:3035), water depth in m, undefended
             (Dottori, Alfieri, Bianchi, Skoien and Salamon 2022, Earth System Science Data 14,
             1549-1569, doi:10.5194/essd-14-1549-2022; data doi:10.2905/1D128B6C-A4EE-4858-9E34-6210707F3C81),
             (c) European Union, CC BY 4.0. Files floodMap_RP<NNN>.zip of
             https://jeodpp.jrc.ec.europa.eu/ftp/jrc-opendata/FLOODS/EuropeanMaps/, read inside the zip.

Output: OUT/rp<NNN>.bin (float32, row by row) and OUT/hazard.json (one entry per map: years, file,
rows, cols, transform; source).

Usage:
  uv run --project pipeline python -I pipeline/flood_hazard_maps.py jrc-efas RAW_DIR TERRAIN OUT --years 10,20,50,100,200,500
(TERRAIN is the grid prefix such as data/processed/<catchment>/grid/dem.)
"""

import argparse
import json
import math
import pathlib

import numpy as np
import rasterio
from rasterio.crs import CRS
from rasterio.windows import Window

SOURCE = ("JRC river flood hazard maps for Europe and the Mediterranean Basin (Dottori et al. 2022, ESSD 14, 1549-1569; "
          "doi:10.2905/1D128B6C-A4EE-4858-9E34-6210707F3C81), (c) European Union, CC BY 4.0; cut to the window of the "
          "terrain grid, unchanged")


def efas_path(raw: pathlib.Path, years: int) -> str:
    """The GeoTIFF inside the zip of one return period."""
    archive = raw / f"floodMap_RP{years:03d}.zip"
    if not archive.exists():
        raise SystemExit(f"{archive} is missing (pipeline/raw_fetch.py jrc-flood-hazard)")
    return f"/vsizip/{archive}/floodmap_EFAS_RP{years:03d}_C.tif"


def grid_window(header: dict, src) -> Window:
    """The window of `src` cells that covers the terrain grid (whole cells, clipped to the map)."""
    t = header["transform"]
    west, north = t[0], t[3]
    east, south = west + t[1] * header["cols"], north + t[5] * header["rows"]
    a = src.transform
    col0 = math.floor((west - a.c) / a.a)
    col1 = math.ceil((east - a.c) / a.a)
    row0 = math.floor((north - a.f) / a.e)
    row1 = math.ceil((south - a.f) / a.e)
    col0, row0 = max(col0, 0), max(row0, 0)
    col1, row1 = min(col1, src.width), min(row1, src.height)
    if col1 <= col0 or row1 <= row0:
        raise SystemExit("the terrain grid lies outside the hazard map")
    return Window(col0, row0, col1 - col0, row1 - row0)


def cut(path: str, header: dict, out: pathlib.Path, years: int) -> dict:
    with rasterio.open(path) as src:
        grid_crs = CRS.from_user_input(header["crs"])
        # The ESRI-written WKT of the maps names EPSG:3035 with a low match confidence.
        if grid_crs != src.crs and (grid_crs.to_epsg() is None
                                    or grid_crs.to_epsg() != src.crs.to_epsg(confidence_threshold=20)):
            raise SystemExit(f"{path}: CRS {src.crs} differs from the terrain grid {header['crs']} (no reprojection here)")
        window = grid_window(header, src)
        depth = src.read(1, window=window).astype("<f4")
        nodata = src.nodata
        transform = src.window_transform(window)
    if nodata is not None:
        depth[depth == np.float32(nodata)] = np.nan
    depth[~np.isfinite(depth)] = np.nan
    name = f"rp{years:03d}.bin"
    depth.tofile(out / name)
    wet = np.isfinite(depth) & (depth > 0)
    print(f"{out / name}: {depth.shape[0]} x {depth.shape[1]} cells, {wet.sum() * abs(transform.a * transform.e) / 1e6:.1f} km2 wet, "
          f"mean depth {np.nanmean(np.where(wet, depth, np.nan)) if wet.any() else 0:.2f} m")
    return {"years": years, "file": name, "rows": int(depth.shape[0]), "cols": int(depth.shape[1]),
            "transform": list(transform.to_gdal()), "crs": header["crs"], "unit": "m", "nodata": "NaN"}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("dataset", choices=["jrc-efas"])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--years", default="10,20,50,100,200,500")
    args = parser.parse_args()
    header = json.loads(args.terrain.with_suffix(".json").read_text())
    args.out.mkdir(parents=True, exist_ok=True)
    maps = [cut(efas_path(args.raw, int(y)), header, args.out, int(y)) for y in args.years.split(",")]
    (args.out / "hazard.json").write_text(json.dumps({"dataset": args.dataset, "source": SOURCE, "maps": maps}, indent=2) + "\n")


if __name__ == "__main__":
    main()
