"""Download daily station precipitation of GeoSphere Austria as the reference of the forcing homogenisation
(docs/modules/snow-glacier.md, "Homogenised precipitation").

Dataset: GeoSphere Austria, Stationsdaten-v2 (1 d), "klima-v2-1d", parameters rr (daily precipitation sum, mm,
07:00 to 07:00; negative values mark traces), tlmax and tlmin (daily air temperature extremes, degC), through the
dataset API https://dataset.api.hub.geosphere.at/v1/station/historical/klima-v2-1d.
Licence: CC BY 4.0 (dataset page https://data.hub.geosphere.at/dataset/klima-v2-1d, "Lizenz").

The station is a COMBINED record where GeoSphere joins a relocated station (Obergurgl 66: 1953 on, the automatic
station 17301 from 1999). One request returns the whole period.

Usage: uv run --project pipeline python -I pipeline/geosphere_daily_download.py OUT --station 66
       [--first 1950] [--last 2023]
Writes OUT/<station>.csv (columns time, station, rr, tlmax, tlmin, substation) and appends to OUT/SOURCE.txt;
skips a station whose file exists.
"""

import argparse
import pathlib
import time
import urllib.parse
import urllib.request

API = "https://dataset.api.hub.geosphere.at/v1/station/historical/klima-v2-1d"
SOURCE = """GeoSphere Austria, Stationsdaten-v2 (1 d) (klima-v2-1d), parameters rr, tlmax, tlmin
API: {api}
Station {station}, {first} to {last}. Fetched by pipeline/geosphere_daily_download.py.
Licence: Creative Commons Namensnennung 4.0 International (CC BY 4.0), dataset page
https://data.hub.geosphere.at/dataset/klima-v2-1d. Attribution: GeoSphere Austria, Stationsdaten-v2 (1 d),
CC BY 4.0. Commercial use allowed with attribution.
"""


def fetch(station: int, first: int, last: int, path: pathlib.Path) -> None:
    query = urllib.parse.urlencode(
        {
            "parameters": "rr,tlmax,tlmin",
            "station_ids": str(station),
            "start": f"{first}-01-01T00:00",
            "end": f"{last}-12-31T00:00",
            "output_format": "csv",
        }
    )
    tmp = path.with_suffix(".part")
    for attempt in range(4):
        try:
            with urllib.request.urlopen(f"{API}?{query}", timeout=300) as r, open(tmp, "wb") as f:
                f.write(r.read())
            break
        except OSError as e:
            if attempt == 3:
                raise
            print(f"  retry {station} ({e})")
            time.sleep(5 * (attempt + 1))
    header = tmp.read_text().splitlines()[0].split(",")
    if "time" not in header or "rr" not in header:
        raise SystemExit(f"{tmp}: unexpected answer (header {header[:6]})")
    tmp.rename(path)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out", type=pathlib.Path)
    ap.add_argument("--station", type=int, required=True)
    ap.add_argument("--first", type=int, default=1950)
    ap.add_argument("--last", type=int, default=2023)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    path = a.out / f"{a.station}.csv"
    if path.exists() and path.stat().st_size > 0:
        print(f"exists: {path}")
        return
    print(f"station {a.station}, {a.first} to {a.last}")
    fetch(a.station, a.first, a.last, path)
    with open(a.out / "SOURCE.txt", "a") as f:
        f.write(SOURCE.format(api=API, station=a.station, first=a.first, last=a.last) + "\n")
    print(f"done: {path}")


if __name__ == "__main__":
    main()
