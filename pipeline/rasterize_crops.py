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


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("parcels", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--more", type=pathlib.Path, action="append", default=[])
    args = parser.parse_args()

    header = json.loads(args.terrain.with_suffix(".json").read_text())
    transform = Affine.from_gdal(*header["transform"])
    frames = [pyogrio.read_dataframe(f, columns=["snar_bezeichnung"]) for f in [args.parcels, *args.more]]
    frames = [f.to_crs(header["crs"]) for f in frames if len(f)]
    df = pd.concat(frames, ignore_index=True) if len(frames) > 1 else frames[0]
    df = df[df.snar_bezeichnung.notna() & ~df.geometry.is_empty]
    classes = sorted(df.snar_bezeichnung.astype(str).str.strip().unique())
    if len(classes) > 254:
        raise SystemExit("more than 254 classes")
    index = {name: i for i, name in enumerate(classes)}
    shapes = ((g, index[str(c).strip()]) for g, c in zip(df.geometry, df.snar_bezeichnung))
    grid = rasterize(
        shapes, out_shape=(header["rows"], header["cols"]), transform=transform, fill=255, dtype="uint8"
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("u1").tofile(args.out.with_suffix(".bin"))
    out_header = dict(header, dtype="|u1", nodata=255, classes={str(i): n for n, i in index.items()},
                      source="INVEKOS Schlaege, Agrarmarkt Austria, CC BY 4.0")
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=2, ensure_ascii=False))
    counts = np.bincount(grid.ravel(), minlength=256)
    print(f"{args.out.with_suffix('.bin')}: {len(classes)} classes, {counts[255] / grid.size * 100:.1f} % without parcel")


if __name__ == "__main__":
    main()
