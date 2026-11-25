"""Download the hydromorphological survey of Tirol ("Morphologie", Land Tirol, data.gv.at 5d7410c6-290d-4e43-8f20-b87d18138c71,
CC BY 4.0) from its ArcGIS feature service, page by page, and merge the pages into one GeoPackage without changing an
attribute (format conversion only; docs/modules/ecology.md, morphology).

The hub's bulk download returned 404 (2026-11-25), so the layer is read through the REST query of the feature service in
pages of PAGE features (Esri JSON, kept as page_<offset>.json) and written as OUT_DIR/morphologie.gpkg (layer
"morphologie", the service's CRS). Existing pages are kept (resumable).

Usage: uv run --project pipeline python -I pipeline/hymo_tirol_download.py OUT_DIR
"""

import argparse
import json
import pathlib
import urllib.parse
import urllib.request

import geopandas as gpd
import pandas as pd

LAYER = "https://services3.arcgis.com/hG7UfxX49PQ8XkXh/arcgis/rest/services/Morphologie/FeatureServer/0"
PAGE = 2000
HEADERS = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0"}


def get(url: str) -> bytes:
    with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=120) as r:
        return r.read()


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("out", type=pathlib.Path)
    args = p.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    count = json.loads(get(f"{LAYER}/query?where=1%3D1&returnCountOnly=true&f=json"))["count"]
    pages = []
    for offset in range(0, count, PAGE):
        page = args.out / f"page_{offset}.json"
        if not page.exists():
            query = urllib.parse.urlencode({"where": "1=1", "outFields": "*", "returnGeometry": "true",
                                            "resultOffset": offset, "resultRecordCount": PAGE, "orderByFields": "OBJECTID",
                                            "f": "json"})
            page.write_bytes(get(f"{LAYER}/query?{query}"))
        pages.append(page)
    frames = [gpd.read_file(page) for page in pages]
    merged = gpd.GeoDataFrame(pd.concat(frames, ignore_index=True), crs=frames[0].crs)
    merged.to_file(args.out / "morphologie.gpkg", layer="morphologie", driver="GPKG")
    print(f"{len(merged)} of {count} sections -> {args.out / 'morphologie.gpkg'}")


if __name__ == "__main__":
    main()
