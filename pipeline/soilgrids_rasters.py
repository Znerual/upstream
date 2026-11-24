"""SoilGrids 2.0 topsoil properties on a terrain grid (input of the soil erodibility K).

Format conversion only: windows of the SoilGrids 2.0 global maps (250 m, Interrupted Goode
Homolosine) are read from the ISRIC cloud files (Cloud-Optimised GeoTIFF behind a VRT,
files.isric.org/soilgrids/latest/data/) and resampled bilinearly onto the cells of a terrain grid
(the `grid/dem` header of a catchment or the country grid). The values keep the SoilGrids mapped
units (sand, silt, clay and coarse fragments in g/kg and cm3/dm3, soil organic carbon in dg/kg);
`upstream-cli sediment prepare` converts them and computes K (Rust).

Licence: SoilGrids 2.0 (Poggio et al. 2021, SOIL 7, 217-240, doi:10.5194/soil-7-217-2021) is
published by ISRIC - World Soil Information under CC BY 4.0, which allows commercial use with
attribution (isric.org, SoilGrids FAQ and data policy). The values are model predictions with a
large uncertainty at the field scale.

Output: OUT_DIR/<property>_<depth>.bin (float32, NaN = no data) and .json (grid header, source,
unit), and OUT_DIR/SOURCE.txt.

Usage:
  uv run --project pipeline python -I pipeline/soilgrids_rasters.py TERRAIN OUT_DIR \
      [--properties sand,silt,clay,soc,cfvo] [--depths 0-5cm,5-15cm]
(TERRAIN is the grid prefix such as data/processed/<catchment>/grid/dem.)
"""

import argparse
import datetime
import json
import pathlib

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject
from rasterio.windows import Window, from_bounds

BASE = "https://files.isric.org/soilgrids/latest/data/{prop}/{prop}_{depth}_mean.vrt"
UNITS = {"sand": "g/kg", "silt": "g/kg", "clay": "g/kg", "soc": "dg/kg", "cfvo": "cm3/dm3"}
# Grid rows read and resampled at a time (a country grid would need several GB at once).
STRIP_ROWS = 400


def read_header(terrain: pathlib.Path) -> tuple[dict, Affine]:
    header = json.loads(terrain.with_suffix(".json").read_text())
    return header, Affine.from_gdal(*header["transform"])


def strip(src, header: dict, transform: Affine, r0: int, r1: int) -> np.ndarray:
    """Bilinear resampling of the source onto grid rows r0..r1."""
    t = transform * Affine.translation(0, r0)
    xs = [t.c, t.c + t.a * header["cols"]]
    ys = [t.f, t.f + t.e * (r1 - r0)]
    to_src = Transformer.from_crs(header["crs"], src.crs, always_xy=True)
    pts = [to_src.transform(x, y) for x in xs for y in ys]
    pts += [to_src.transform(0.5 * (xs[0] + xs[1]), y) for y in ys]
    sx, sy = zip(*pts)
    pad = 4 * src.res[0]
    window = from_bounds(min(sx) - pad, min(sy) - pad, max(sx) + pad, max(sy) + pad, src.transform)
    window = window.round_offsets().round_lengths().intersection(Window(0, 0, src.width, src.height))
    data = src.read(1, window=window).astype("float32")
    data[data == src.nodata] = np.nan
    out = np.full((r1 - r0, header["cols"]), np.nan, dtype="float32")
    reproject(
        data,
        out,
        src_transform=src.window_transform(window),
        src_crs=src.crs,
        src_nodata=np.nan,
        dst_transform=t,
        dst_crs=header["crs"],
        dst_nodata=np.nan,
        resampling=Resampling.bilinear,
    )
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("terrain", type=pathlib.Path)
    ap.add_argument("out", type=pathlib.Path)
    ap.add_argument("--properties", default="sand,silt,clay,soc,cfvo")
    ap.add_argument("--depths", default="0-5cm,5-15cm")
    ap.add_argument("--force", action="store_true")
    a = ap.parse_args()
    header, transform = read_header(a.terrain)
    a.out.mkdir(parents=True, exist_ok=True)
    for prop in a.properties.split(","):
        if prop not in UNITS:
            raise SystemExit(f"unknown property {prop!r}")
        for depth in a.depths.split(","):
            target = a.out / f"{prop}_{depth}"
            if target.with_suffix(".bin").exists() and not a.force:
                print(f"{target}.bin present")
                continue
            url = BASE.format(prop=prop, depth=depth)
            grid = np.full((header["rows"], header["cols"]), np.nan, dtype="float32")
            with rasterio.open("/vsicurl/" + url) as src:
                for r0 in range(0, header["rows"], STRIP_ROWS):
                    r1 = min(r0 + STRIP_ROWS, header["rows"])
                    grid[r0:r1] = strip(src, header, transform, r0, r1)
            grid.astype("<f4").tofile(target.with_suffix(".bin"))
            meta = dict(header, dtype="<f4", nodata="NaN", unit=UNITS[prop], property=prop, depth=depth,
                        source=f"SoilGrids 2.0 (ISRIC, CC BY 4.0), {url}")
            target.with_suffix(".json").write_text(json.dumps(meta, indent=2))
            valid = np.isfinite(grid)
            print(f"{target}.bin: {valid.mean() * 100:.1f} % of cells, mean {np.nanmean(grid):.1f} {UNITS[prop]}",
                  flush=True)
    (a.out / "SOURCE.txt").write_text(
        "SoilGrids 2.0 (Poggio et al. 2021, SOIL 7, 217-240), ISRIC - World Soil Information, CC BY 4.0.\n"
        f"Read {datetime.date.today().isoformat()} from {BASE.format(prop='<property>', depth='<depth>')}\n"
        f"Properties {a.properties}, depths {a.depths}; bilinear onto the grid of {a.terrain}.\n"
        "Units as mapped by SoilGrids: sand, silt, clay g/kg; soc dg/kg; cfvo cm3/dm3.\n")


if __name__ == "__main__":
    main()
