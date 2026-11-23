"""Rasterise glacier outlines onto a terrain grid (format conversion only).

Every terrain cell whose centre lies inside an outline gets the 1-based index of that outline
(uint32, 0 where there is no glacier). Outlines are read with a bounding-box filter from the
RGI 7.0 vector product (see rgi_download.py), reprojected to the terrain grid's CRS and
rasterised at the cell centres. The sidecar JSON lists {index, id, area_km2} per outline, with
the area from the inventory attribute (geodesic area of the whole outline, also the part outside
the terrain grid). Intersecting with unit catchments, elevation bands and ice thickness is done
by `upstream-cli glaciers` and the simulation, not here.

Source: RGI 7.0 Consortium (2023), Randolph Glacier Inventory 7.0, doi:10.5067/f6jmovy5navz,
CC BY 4.0 (attribution required), obtained through the Copernicus CDS repackaging
(doi:10.24381/cds.553f1387, CC BY 4.0).

Usage: uv run --project pipeline python -I pipeline/rasterize_glaciers.py SHAPEFILE TERRAIN_PREFIX OUT_PREFIX
       [--id-column rgi_id] [--area-column area_km2]
"""

import argparse
import json
import pathlib

import numpy as np
import pyogrio
from pyproj import Transformer
from rasterio.features import rasterize
from rasterio.transform import Affine


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("shapefile", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--id-column", default="rgi_id")
    parser.add_argument("--area-column", default="area_km2")
    args = parser.parse_args()

    header = json.loads(args.terrain.with_suffix(".json").read_text())
    transform = Affine.from_gdal(*header["transform"])
    rows, cols = header["rows"], header["cols"]
    # Bounding box of the grid in lon/lat for the file filter, with a margin for outlines
    # that only touch it.
    to_wgs = Transformer.from_crs(header["crs"], 4326, always_xy=True)
    xs = [transform * (c, r) for c in (0, cols) for r in (0, rows)]
    lonlat = [to_wgs.transform(x, y) for x, y in xs]
    bbox = (min(p[0] for p in lonlat) - 0.01, min(p[1] for p in lonlat) - 0.01,
            max(p[0] for p in lonlat) + 0.01, max(p[1] for p in lonlat) + 0.01)
    df = pyogrio.read_dataframe(args.shapefile, bbox=bbox, columns=[args.id_column, args.area_column])
    df = df.to_crs(header["crs"]).reset_index(drop=True)
    index = np.arange(1, len(df) + 1, dtype="uint32")
    if len(df):
        grid = rasterize(zip(df.geometry, index.tolist()), out_shape=(rows, cols), transform=transform,
                         fill=0, dtype="uint32")
    else:
        grid = np.zeros((rows, cols), dtype="uint32")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("<u4").tofile(args.out.with_suffix(".bin"))
    out_header = dict(
        header, dtype="<u4", nodata=0,
        glaciers=[{"index": int(i), "id": str(g), "area_km2": float(a)}
                  for i, g, a in zip(index, df[args.id_column], df[args.area_column])],
        source="RGI 7.0 (RGI 7.0 Consortium 2023, doi:10.5067/f6jmovy5navz), CC BY 4.0",
    )
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=1))
    cell_km2 = abs(transform.a * transform.e) / 1e6
    print(f"{args.out.with_suffix('.bin')}: {len(df)} outlines, {(grid > 0).sum() * cell_km2:.1f} km2 on the grid")


if __name__ == "__main__":
    main()
