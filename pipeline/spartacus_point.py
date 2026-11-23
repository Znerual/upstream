"""Download SPARTACUS v2 daily precipitation and temperature for one point as a forcing CSV.

SPARTACUS (GeoSphere Austria, CC BY 4.0), 1 km grid from 1961, data hub time-series API:
https://data.hub.geosphere.at/dataset/spartacus-v2-1d-1km

Format conversion only: writes `date,precipitation_mm,t_min_c,t_max_c`, the input of
`upstream-cli column` and `upstream-cli irrigation point`.

Usage: uv run --project pipeline python -I pipeline/spartacus_point.py OUT.csv --lat 48.33 --lon 16.72
         [--years 1961-2023]
"""

import argparse
import csv
import io
import pathlib
import urllib.parse
import urllib.request

API = "https://dataset.api.hub.geosphere.at/v1/timeseries/historical/spartacus-v2-1d-1km"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--lat", type=float, required=True)
    parser.add_argument("--lon", type=float, required=True)
    parser.add_argument("--years", default="1961-2023")
    args = parser.parse_args()
    y0, y1 = args.years.split("-")
    query = urllib.parse.urlencode(
        {"parameters": "RR,TN,TX", "start": f"{y0}-01-01", "end": f"{y1}-12-31",
         "lat_lon": f"{args.lat},{args.lon}", "output_format": "csv"}
    )
    with urllib.request.urlopen(f"{API}?{query}", timeout=300) as response:
        text = response.read().decode()
    rows = list(csv.reader(io.StringIO(text)))[1:]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", newline="") as fh:
        w = csv.writer(fh, lineterminator="\n")
        w.writerow(["date", "precipitation_mm", "t_min_c", "t_max_c"])
        for r in rows:
            w.writerow([r[0][:10], r[1], r[2], r[3]])
    print(f"{args.out}: {len(rows)} days, SPARTACUS v2, GeoSphere Austria, CC BY 4.0")


if __name__ == "__main__":
    main()
