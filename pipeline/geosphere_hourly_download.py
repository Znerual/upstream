"""Download hourly station precipitation of GeoSphere Austria for the rain cascade (docs/modules/subdaily.md).

Dataset: GeoSphere Austria, Stationsdaten-v2 (1 h), "klima-v2-1h", parameters rr (hourly precipitation sum, mm) and
rr_flag (quality flag), through the dataset API https://dataset.api.hub.geosphere.at/v1/station/historical/klima-v2-1h.
Licence: CC BY 4.0 (dataset page https://data.hub.geosphere.at/dataset/klima-v2-1h, "Lizenz"), DOI
https://doi.org/10.60669/9bdm-yq93. Times are UTC.

The station list is the one of the fitted table regions/austria/rain_cascade.toml (six stations fit it, six check it;
Waidhofen an der Ybbs has two ids, 101 and 7013, both are fetched). The API returns at most a few years of hourly
values per request, so every station is fetched in two halves (files rr-<id>-a.csv and rr-<id>-b.csv).

Usage: uv run --project pipeline python -I pipeline/geosphere_hourly_download.py OUT [--stations 7110,101,...]
       [--first 2008] [--last 2023]
Writes OUT/rr-<id>-<part>.csv and OUT/SOURCE.txt; skips files that exist (resumable).
"""

import argparse
import pathlib
import time
import urllib.parse
import urllib.request

API = "https://dataset.api.hub.geosphere.at/v1/station/historical/klima-v2-1h"
# Fit: Lunz am See, Weyer, Lilienfeld-Tarschberg, Kremsmuenster, Windischgarsten, St. Poelten Landhaus.
# Check: Waidhofen an der Ybbs (101, 7013), Amstetten, Mariazell, Oberndorf an der Melk, Wachtberg bei Steyr, Melk.
STATIONS = [7110, 7002, 5625, 5012, 9919, 5609, 101, 7013, 5316, 7221, 5412, 5116, 5413]
SOURCE = """GeoSphere Austria, Stationsdaten-v2 (1 h) (klima-v2-1h), parameters rr, rr_flag
API: {api}
Stations: {stations}; {first} to {last}, UTC; two files per station (rr-<id>-a.csv, rr-<id>-b.csv).
Fetched by pipeline/geosphere_hourly_download.py.
Licence: Creative Commons Namensnennung 4.0 International (CC BY 4.0), dataset page
https://data.hub.geosphere.at/dataset/klima-v2-1h. Attribution: GeoSphere Austria, Stationsdaten-v2 (1 h),
https://doi.org/10.60669/9bdm-yq93, CC BY 4.0. Commercial use allowed with attribution.
"""


def fetch(station: int, start: str, end: str, path: pathlib.Path) -> None:
    query = urllib.parse.urlencode(
        {
            "parameters": "rr,rr_flag",
            "station_ids": str(station),
            "start": start,
            "end": end,
            "output_format": "csv",
        }
    )
    tmp = path.with_suffix(".part")
    for attempt in range(4):
        try:
            with urllib.request.urlopen(f"{API}?{query}", timeout=300) as r, open(tmp, "wb") as f:
                f.write(r.read())
            tmp.rename(path)
            return
        except OSError as e:
            if attempt == 3:
                raise
            print(f"  retry {station} ({e})")
            time.sleep(5 * (attempt + 1))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out", type=pathlib.Path)
    ap.add_argument("--stations", default=",".join(str(s) for s in STATIONS))
    ap.add_argument("--first", type=int, default=2008)
    ap.add_argument("--last", type=int, default=2023)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    stations = [int(s) for s in a.stations.split(",") if s.strip()]
    mid = (a.first + a.last) // 2
    halves = [("a", a.first, mid), ("b", mid + 1, a.last)]
    for s in stations:
        for part, y0, y1 in halves:
            path = a.out / f"rr-{s}-{part}.csv"
            if path.exists() and path.stat().st_size > 0:
                continue
            print(f"station {s}, {y0} to {y1}")
            fetch(s, f"{y0}-01-01T00:00", f"{y1}-12-31T23:00", path)
            time.sleep(1)
    (a.out / "SOURCE.txt").write_text(
        SOURCE.format(api=API, stations=", ".join(map(str, stations)), first=a.first, last=a.last)
    )
    print(f"done: {a.out}")


if __name__ == "__main__":
    main()
