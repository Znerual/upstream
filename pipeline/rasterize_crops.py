"""Rasterise INVEKOS field parcels (crop use classes) onto a terrain grid.

Format conversion only: every cell gets the index of the crop-use class (SNAR_BEZEICHNUNG) of
the parcel containing its centre; 255 where no parcel covers it. Which class is which crop and
how much of it is irrigated is decided by the region's table and the Rust simulation
(`upstream-cli irrigation units`), not here.

Source: INVEKOS Schlaege Oesterreich, (c) Agrarmarkt Austria, CC BY 4.0 (data.gv.at), fetched
by invekos_download.py.

Writes OUT.bin (uint8, row by row) and OUT.json with the grid header of the terrain and the
class table {index: name}.

Usage: uv run --project pipeline python -I pipeline/rasterize_crops.py PARCELS.geojson TERRAIN_PREFIX OUT
         [--more PARCELS.geojson ...]

`--more` adds further parcel files (tiles of a country download; a parcel in two tiles is drawn twice with
the same class).
"""

import argparse
import json
import pathlib

import numpy as np
import pandas as pd
import pyogrio
from rasterio.features import rasterize
from rasterio.transform import Affine

CHUNK = 200_000  # parcels per read: about 1 GB of geometries


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("parcels", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--more", type=pathlib.Path, action="append", default=[])
    args = parser.parse_args()

    header = json.loads(args.terrain.with_suffix(".json").read_text())
    transform = Affine.from_gdal(*header["transform"])
    files = [args.parcels, *args.more]
    # Classes first, from the attribute column alone: the country file holds millions of parcels,
    # and reading all geometries at once took more than 27 GB of memory.
    names = pd.concat(
        [pyogrio.read_dataframe(f, columns=["snar_bezeichnung"], read_geometry=False).snar_bezeichnung for f in files]
    )
    classes = sorted(names.dropna().astype(str).str.strip().unique())
    del names
    if len(classes) > 254:
        raise SystemExit("more than 254 classes")
    index = {name: i for i, name in enumerate(classes)}
    grid = np.full((header["rows"], header["cols"]), 255, dtype="uint8")
    for f in files:
        total = pyogrio.read_info(f)["features"]
        for start in range(0, total, CHUNK):
            df = pyogrio.read_dataframe(f, columns=["snar_bezeichnung"], skip_features=start, max_features=CHUNK)
            df = df[df.snar_bezeichnung.notna() & df.geometry.notna() & ~df.geometry.is_empty]
            if not len(df):
                continue
            df = df.to_crs(header["crs"])
            shapes = ((g, index[str(c).strip()]) for g, c in zip(df.geometry, df.snar_bezeichnung))
            # Drawn into the same grid chunk after chunk; a later parcel over the same cell wins, as
            # in a single rasterize call over the whole list.
            rasterize(shapes, out=grid, transform=transform)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("u1").tofile(args.out.with_suffix(".bin"))
    out_header = dict(header, dtype="|u1", nodata=255, classes={str(i): n for n, i in index.items()},
                      source="INVEKOS Schlaege, Agrarmarkt Austria, CC BY 4.0")
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=2, ensure_ascii=False))
    counts = np.bincount(grid.ravel(), minlength=256)
    print(f"{args.out.with_suffix('.bin')}: {len(classes)} classes, {counts[255] / grid.size * 100:.1f} % without parcel")


if __name__ == "__main__":
    main()
