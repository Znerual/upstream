"""Flood protection standards on a terrain grid: format conversion for the per-unit protection of the flood maps.

Two outputs, both unchanged values of the sources (no statistics; the value per unit is chosen in Rust,
`upstream-cli flood protection`, sim/upstream-cli/src/flood_cmd.rs):

- OUT/standard.bin: float32 per terrain-grid cell, the protection standard (return period in years) of the
  polygon whose area holds the cell centre (rasterio.features.rasterize), NaN outside every polygon.
- OUT/points.csv: `x,y,from_year,years,source` the dated standards of single places (region table), with the
  longitude and latitude projected to the CRS of the terrain grid.

Source of the polygons (licence verified, supplement title page): FLOPROS, an evolving global database of
flood protection standards (Scussolini et al. 2016, NHESS 16, 1049-1061, doi:10.5194/nhess-16-1049-2016),
supplement nhess-16-1049-2016-supplement.zip, FLOPROS_shp_V1 (first sub-national administrative units;
field MerL_Riv: merged layer, river protection standard in years), CC BY 3.0.

Usage:
  uv run --project pipeline python -I pipeline/flood_protection_maps.py SHAPEFILE FIELD TERRAIN POINTS_JSON OUT
(TERRAIN is the grid prefix such as data/processed/<catchment>/grid/dem; POINTS_JSON a list of
{"lon", "lat", "from_year", "years", "source"}.)
"""

import argparse
import json
import pathlib

import geopandas
import numpy as np
from affine import Affine
from pyproj import Transformer
from rasterio import features


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("shapefile", type=pathlib.Path)
    ap.add_argument("field")
    ap.add_argument("terrain", help="terrain grid prefix (<prefix>.json)")
    ap.add_argument("points", type=pathlib.Path, help="JSON list of dated standards of single places")
    ap.add_argument("out", type=pathlib.Path)
    a = ap.parse_args()
    header = json.loads(pathlib.Path(f"{a.terrain}.json").read_text())
    t = header["transform"]
    transform = Affine(t[1], t[2], t[0], t[4], t[5], t[3])
    polygons = geopandas.read_file(a.shapefile).to_crs(header["crs"])
    polygons = polygons[polygons[a.field].notna() & (polygons[a.field] > 0)]
    standard = features.rasterize(
        ((g, float(v)) for g, v in zip(polygons.geometry, polygons[a.field], strict=True)),
        out_shape=(header["rows"], header["cols"]), transform=transform, fill=np.nan, dtype="float32")
    a.out.mkdir(parents=True, exist_ok=True)
    standard.astype("<f4").tofile(a.out / "standard.bin")
    to_grid = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True)
    lines = ["x,y,from_year,years,source"]
    for p in json.loads(a.points.read_text()):
        x, y = to_grid.transform(p["lon"], p["lat"])
        source = str(p["source"]).replace(",", ";")
        lines.append(f"{x:.1f},{y:.1f},{int(p['from_year'])},{float(p['years'])},{source}")
    (a.out / "points.csv").write_text("\n".join(lines) + "\n")
    covered = np.isfinite(standard).mean()
    print(f"protection: {a.out}/standard.bin ({covered:.0%} of the grid in a polygon), {len(lines) - 1} dated places")


if __name__ == "__main__":
    main()
