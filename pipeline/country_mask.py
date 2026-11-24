"""Rasterise a country's territory onto a terrain grid (country model, docs/modules/country.md).

Source: Natural Earth admin-0 countries 1:10 million (public domain, https://www.naturalearthdata.com),
selected by the ISO 3166 alpha-3 code (`ADM0_A3`). Format conversion only: a cell is 1 when its centre lies
in the country's polygon, else 0. The mask decides which units the player governs and which foreign cells
belong to the model domain (Rust, `upstream-cli country network`); it does not change any hydrology.

Writes OUT.bin (uint8, row by row) and OUT.json with the grid header of the terrain.

Usage: uv run --project pipeline python -I pipeline/country_mask.py RAW_DIR TERRAIN_PREFIX OUT --iso3 AUT
"""

import argparse
import json
import pathlib
import urllib.request
import zipfile

import numpy as np
import pyogrio
from rasterio.features import rasterize
from rasterio.transform import Affine

URL = "https://naciscdn.org/naturalearth/10m/cultural/ne_10m_admin_0_countries.zip"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--iso3", required=True)
    args = parser.parse_args()
    archive = args.raw / "ne_10m_admin_0_countries.zip"
    if not archive.exists():
        args.raw.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(URL, timeout=300) as response:
            archive.with_suffix(".part").write_bytes(response.read())
        archive.with_suffix(".part").rename(archive)
    folder = args.raw / "ne_10m_admin_0_countries"
    if not folder.is_dir():
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(folder)
    shapes = pyogrio.read_dataframe(next(folder.glob("*.shp")))
    country = shapes[shapes["ADM0_A3"] == args.iso3]
    if country.empty:
        raise SystemExit(f"no country {args.iso3} in Natural Earth")
    header = json.loads(args.terrain.with_suffix(".json").read_text())
    country = country.to_crs(header["crs"])
    transform = Affine.from_gdal(*header["transform"])
    mask = rasterize(((g, 1) for g in country.geometry), out_shape=(header["rows"], header["cols"]),
                     transform=transform, fill=0, dtype="uint8")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    mask.astype("u1").tofile(args.out.with_suffix(".bin"))
    out_header = {k: header[k] for k in ("rows", "cols", "transform", "crs")} | {
        "dtype": "|u1", "nodata": None, "source": "Natural Earth admin-0 1:10m, public domain", "iso3": args.iso3}
    args.out.with_suffix(".json").write_text(json.dumps(out_header, indent=2))
    cell_km2 = abs(header["transform"][1] * header["transform"][5]) / 1e6
    print(f"{args.out}: {args.iso3} {mask.sum() * cell_km2:.0f} km2 on the grid")


if __name__ == "__main__":
    main()
