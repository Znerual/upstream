"""Rasterise GLHYMPS 2.0 permeability and porosity onto a terrain grid.

Format conversion only: every terrain cell gets the values of the GLHYMPS polygon containing
its centre, unchanged in meaning (log10 permeability in m2 and porosity as a fraction; the
file stores both multiplied by 100). Conversion to hydraulic conductivity and averaging per
unit happen in the simulation (Rust).

Source: GLHYMPS 2.0, Huscroft et al. 2018, Geophysical Research Letters 45, 1897-1904,
https://doi.org/10.5683/SP2/TTJNIU (Borealis), CC BY 4.0. Field logK_Ferr_x100_INT (near
surface permeability without permafrost) and Porosity_x100, truncated in the shapefile
to logK_Ferr_ and Porosity_x.

Writes OUT_logk.bin and OUT_porosity.bin (float32, row by row, NaN where no polygon) and
OUT.json with the terrain grid header.

Usage: uv run --project pipeline python -I pipeline/rasterize_glhymps.py GLHYMPS.zip
       TERRAIN_PREFIX OUT_PREFIX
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
    parser.add_argument("archive", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    header = json.loads(args.terrain.with_suffix(".json").read_text())
    rows, cols = header["rows"], header["cols"]
    transform = Affine.from_gdal(*header["transform"])
    source = f"/vsizip/{args.archive.resolve()}/GLHYMPS.shp"
    layer_crs = pyogrio.read_info(source)["crs"]

    # Bounding box of the terrain grid in the layer's coordinates, with a margin.
    xs = [transform.c, transform.c + transform.a * cols]
    ys = [transform.f, transform.f + transform.e * rows]
    to_layer = Transformer.from_crs(header["crs"], layer_crs, always_xy=True)
    corners = [to_layer.transform(x, y) for x in xs for y in ys]
    lx, ly = zip(*corners)
    margin = 2000.0
    bbox = (min(lx) - margin, min(ly) - margin, max(lx) + margin, max(ly) + margin)

    df = pyogrio.read_dataframe(source, bbox=bbox, columns=["logK_Ferr_", "Porosity_x"])
    df = df.to_crs(header["crs"])
    outputs = {}
    for name, field in (("logk", "logK_Ferr_"), ("porosity", "Porosity_x")):
        shapes = ((geom, float(value) / 100.0) for geom, value in zip(df.geometry, df[field]) if value is not None)
        grid = rasterize(shapes, out_shape=(rows, cols), transform=transform, fill=np.nan, dtype="float32")
        grid.astype("<f4").tofile(f"{args.out}_{name}.bin")
        outputs[name] = grid
    out_header = dict(header, dtype="<f4", nodata="NaN", source="GLHYMPS 2.0, CC BY 4.0",
                      layers={"logk": "log10 permeability, m2", "porosity": "porosity, fraction"})
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=2))
    valid = np.isfinite(outputs["logk"])
    print(f"{len(df)} polygons; {valid.mean() * 100:.1f} % of cells covered; "
          f"log10 k {np.nanmin(outputs['logk']):.2f} to {np.nanmax(outputs['logk']):.2f}, "
          f"porosity {np.nanmin(outputs['porosity']):.2f} to {np.nanmax(outputs['porosity']):.2f}")


if __name__ == "__main__":
    main()
