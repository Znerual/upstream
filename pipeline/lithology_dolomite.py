"""Rasterise the representative lithology of the GeoSphere 1:200,000 geological units onto a terrain grid.

Format conversion only. The 1:500,000 base map of the lithology steps has one class "carbonatic rock" for limestone and
dolomite; the INSPIRE harmonisation of the provincial maps 1:200,000 (GeoSphere Austria, CC BY 4.0; Salzburg, Upper and
Lower Austria, Vienna, Burgenland, Styria, Vorarlberg, parts of Tyrol, not Carinthia) gives every unit a representative
lithology of the INSPIRE vocabulary ("dolomite", "limestone", "marble", ...). Every terrain cell gets the index of the
lithology of the polygon containing its centre; 255 outside the map. Which classes change the sediment supply is decided
in the simulation (Rust, `upstream-cli sediment prepare --lithology-detail`), not here.

Writes OUT.bin (uint8, row by row) and OUT.json with the grid header of the terrain and the class table {index: name}.

Usage: uv run --project pipeline python -I pipeline/lithology_dolomite.py GPKG TERRAIN_PREFIX OUT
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
    parser.add_argument("gpkg", type=pathlib.Path, help="insp_ge_gu_sg200_epsg4258.gpkg")
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    header = json.loads(args.terrain.with_suffix(".json").read_text())
    transform = Affine.from_gdal(*header["transform"])
    df = pyogrio.read_dataframe(args.gpkg, layer="geologicunitview", columns=["representativeLithology"])
    df = df[df.representativeLithology.notna() & (df.representativeLithology.str.strip() != "")]
    df = df.to_crs(header["crs"])
    names = df.representativeLithology.str.strip()
    classes = sorted(names.unique())
    if len(classes) > 254:
        raise SystemExit("more than 254 classes")
    index = {name: i for i, name in enumerate(classes)}
    grid = rasterize(
        ((geom, index[name]) for geom, name in zip(df.geometry, names)),
        out_shape=(header["rows"], header["cols"]),
        transform=transform,
        fill=255,
        dtype="uint8",
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("u1").tofile(args.out.with_suffix(".bin"))
    out_header = dict(header, dtype="|u1", nodata=255, classes={str(i): n for n, i in index.items()},
                      source="GeoSphere Austria, INSPIRE Geologic Units 1:200,000 Austria, CC BY 4.0")
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=1))
    covered = int(np.count_nonzero(grid != 255))
    dolomite = int(np.count_nonzero(grid == index.get("dolomite", -1)))
    print(f"{len(classes)} classes; {covered} cells covered, {dolomite} dolomite")


if __name__ == "__main__":
    main()
