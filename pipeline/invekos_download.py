"""Download INVEKOS field parcels (Schlaege) for a bounding box from the open OGC API Features service.

INVEKOS Schlaege Oesterreich (Agrarmarkt Austria, AMA) lists every field parcel declared in the
integrated administration and control system with its crop use (SNAR_BEZEICHNUNG). Published as
open government data on data.gv.at (CC BY 4.0, attribution "Datenquelle: Agrarmarkt Austria");
the service is the INSPIRE feature service of the Austrian agriculture ministry:
https://gis.lfrz.gv.at/api/geodata/i009501/ogc/features/v1

Format conversion only: the parcels are written as GeoJSON with the properties snar_bezeichnung,
snar_code and sl_flaeche_brutto_ha (gross area, ha). Which crop a class is, and how much of it is
irrigated, is decided by the region's table and the Rust simulation, not here.

Usage: uv run --project pipeline python -I pipeline/invekos_download.py OUT.geojson
         --bbox LAT_MIN,LON_MIN,LAT_MAX,LON_MAX [--year 2024_2]
"""

import argparse
import json
import pathlib
import time
import urllib.parse
import urllib.request

API = "https://gis.lfrz.gv.at/api/geodata/i009501/ogc/features/v1/collections/i009501:invekos_schlaege_{year}_polygon/items"
KEEP = ("snar_bezeichnung", "snar_code", "sl_flaeche_brutto_ha")


def fetch(url: str) -> dict:
    for attempt in range(5):
        try:
            with urllib.request.urlopen(url, timeout=120) as response:
                return json.load(response)
        except OSError:
            time.sleep(2 * (attempt + 1))
    raise SystemExit(f"download failed: {url}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True, help="LAT_MIN,LON_MIN,LAT_MAX,LON_MAX")
    parser.add_argument("--year", default="2024_2", help="collection suffix, e.g. 2021, 2023_1, 2024_2")
    args = parser.parse_args()
    lat0, lon0, lat1, lon1 = (float(v) for v in args.bbox.split(","))
    base = API.format(year=args.year)
    features, start = [], 0
    while True:
        query = urllib.parse.urlencode(
            {"bbox": f"{lon0},{lat0},{lon1},{lat1}", "f": "json", "startIndex": start, "limit": 1000,
             "sortBy": "geo_id"}
        )
        page = fetch(f"{base}?{query}")["features"]
        if not page:
            break
        for f in page:
            f["properties"] = {k: f["properties"].get(k) for k in KEEP}
            f.pop("bbox", None)
        features.extend(page)
        start += len(page)
        print(f"{len(features)} parcels", flush=True)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"type": "FeatureCollection", "features": features}))
    print(f"{args.out}: {len(features)} parcels, source INVEKOS Schlaege {args.year}, AMA, CC BY 4.0")


if __name__ == "__main__":
    main()
