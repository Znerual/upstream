"""Download the Randolph Glacier Inventory 7.0 outlines (vector product) from the Copernicus CDS.

Source: "Glaciers distribution data from the Randolph Glacier Inventory for year 2000"
(CDS dataset insitu-glaciers-extent, version rgi_7_0, DOI 10.24381/cds.553f1387), a repackaging
of RGI 7.0 (RGI 7.0 Consortium 2023, doi:10.5067/f6jmovy5navz) with the licence CC BY 4.0
(attribution required; verified on the CDS catalogue entry and the RGI user guide, section 1.3).
The NSIDC original needs an Earthdata login; the CDS copy needs the CDS account used for
ERA5-Land (the cdsapi client reads its own credentials; they are never read here).
The terms of use of the dataset must be accepted once on the CDS web page.

Format handling only: downloads the zip and unpacks it into DIR (the global shapefile of all
regions in DIR/shapefile/; later steps cut out the region by its bounding box).

Usage: uv run --project pipeline python -I pipeline/rgi_download.py DIR
"""

import argparse
import pathlib
import zipfile

import cdsapi


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    if any((args.out / "shapefile").glob("*.shp")):
        print(f"{args.out}: already downloaded")
        return
    args.out.mkdir(parents=True, exist_ok=True)
    archive = args.out / "rgi7-vector.zip"
    cdsapi.Client().retrieve(
        "insitu-glaciers-extent",
        {"variable": ["glacier_area"], "product_type": ["vector"], "version": ["rgi_7_0"]},
        str(archive),
    )
    with zipfile.ZipFile(archive) as zf:
        zf.extractall(args.out)
    # The CDS zip holds the global shapefile again as a zip.
    for inner in args.out.glob("*.zip"):
        if inner != archive:
            with zipfile.ZipFile(inner) as zf:
                zf.extractall(args.out / "shapefile")
    print(f"{args.out}: unpacked {archive.name}")


if __name__ == "__main__":
    main()
