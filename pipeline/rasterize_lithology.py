"""Rasterise the GeoSphere Austria geological base map 1:500,000 onto a terrain grid.

Format conversion only: every terrain cell gets the index of the class of the polygon
containing its centre; 255 where no polygon covers it. The class is the lithology
(LITHOLOGIE_EN); polygons without lithology (Quaternary sediments, Molasse, Flysch,
glaciers) use "<HEADING1_EN>: <LEG_DESC_EN>" instead, so valley aquifers keep their own
class. Which classes count as karst, and how much, is decided in the
simulation (Rust), not here.

Source: Geologische Basiskarte Oesterreich 1:500.000, (c) GeoSphere Austria, CC BY 4.0,
https://gis.geosphere.at/portal/home/item.html?id=d6b2602992064134af541ba03f5d6605
(map package; unpack with 7z; layer planar_austria in commondata/gd500_austria.gdb).

Writes OUT.bin (uint8, row by row) and OUT.json with the grid header of the terrain and
the class table {index: name}.

Usage: uv run --project pipeline python -I pipeline/rasterize_lithology.py GDB TERRAIN_PREFIX OUT
"""

import argparse
import json
import pathlib

import numpy as np
import pyogrio
from rasterio.features import rasterize
from rasterio.transform import Affine


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("gdb", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    header = json.loads(args.terrain.with_suffix(".json").read_text())
    transform = Affine.from_gdal(*header["transform"])
    df = pyogrio.read_dataframe(
        args.gdb, layer="planar_austria", columns=["LITHOLOGIE_EN", "HEADING1_EN", "LEG_DESC_EN"]
    )
    df = df.to_crs(header["crs"])
    lith = df.LITHOLOGIE_EN.fillna("").astype(str).str.strip()
    legend = df.HEADING1_EN.fillna("").astype(str).str.strip() + ": " + df.LEG_DESC_EN.fillna("").astype(str).str.strip()
    df["LITHOLOGIE_EN"] = lith.where(lith != "", legend)
    classes = sorted(c for c in df.LITHOLOGIE_EN.dropna().unique() if c.strip())
    index = {name: i for i, name in enumerate(classes)}
    if len(classes) > 254:
        raise SystemExit("more than 254 classes")
    shapes = ((geom, index[name]) for geom, name in zip(df.geometry, df.LITHOLOGIE_EN) if name in index)
    grid = rasterize(
        shapes,
        out_shape=(header["rows"], header["cols"]),
        transform=transform,
        fill=255,
        dtype="uint8",
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("u1").tofile(args.out.with_suffix(".bin"))
    out_header = dict(header, dtype="|u1", nodata=255, classes={str(i): n for n, i in index.items()},
                      source="GeoSphere Austria, Geologische Basiskarte 1:500.000, CC BY 4.0")
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=2, ensure_ascii=False))
    counts = np.bincount(grid.ravel(), minlength=256)
    print(f"{args.out.with_suffix('.bin')}: {len(classes)} classes, {counts[255] / grid.size * 100:.1f} % unclassified")
    for i in np.argsort(-counts[:255])[:8]:
        if counts[i]:
            print(f"  {classes[i]}: {counts[i] / grid.size * 100:.1f} %")


if __name__ == "__main__":
    main()
