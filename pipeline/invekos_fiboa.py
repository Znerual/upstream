"""INVEKOS field parcels of a whole country from the fiboa GeoParquet copy (format conversion only).

The OGC feature service of the INVEKOS parcels (`invekos_download.py`) pages through a box and slows down with the
depth of the page, which makes a whole-country download take many hours. Source Cooperative hosts the same layer as
one GeoParquet file per year: "Field boundaries for Austria - INVEKOS Schlaege Oesterreich", fiboa collection
`at_crop` (https://data.source.coop/fiboa/at-crop/, licence CC BY 4.0, licensor Agrarmarkt Austria; converted by the
fiboa CLI; 2,956,449 parcels in 2024). This script keeps the crop-use name (`crop:name`, the SNAR_BEZEICHNUNG of the
service) and the geometry and writes them as a GeoPackage with the column `snar_bezeichnung`, the input of
`rasterize_crops.py`.

Usage: uv run --project pipeline --with pyarrow python -I pipeline/invekos_fiboa.py IN.parquet OUT.gpkg
"""

import argparse
import pathlib

import geopandas as gpd


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("parquet", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    df = gpd.read_parquet(args.parquet, columns=["crop:name", "geometry"])
    df = df.rename(columns={"crop:name": "snar_bezeichnung"})
    args.out.parent.mkdir(parents=True, exist_ok=True)
    df.to_file(args.out, driver="GPKG", engine="pyogrio")
    print(f"{args.out}: {len(df)} parcels, {df.snar_bezeichnung.nunique()} crop uses, CRS {df.crs}")


if __name__ == "__main__":
    main()
