"""Convert an eHYD daily series file (discharge, spring discharge, levels) to CSV.

Format conversion only. Reads the station header (name, HZB number, unit, coordinates)
and the values; writes OUT.csv with `date,value` and prints the header fields, plus the
station position on a terrain grid if --terrain is given (eHYD coordinates are MGI /
Austria Lambert, EPSG:31287, in the station list `messstellen_*.csv`).

Usage: uv run --project pipeline python -I pipeline/ehyd_series.py EHYD_FILE OUT.csv
       [--station-list messstellen_qu.csv --terrain TERRAIN_PREFIX]
"""

import argparse
import csv
import datetime as dt
import json
import pathlib

from pyproj import Transformer


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("src", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--station-list", type=pathlib.Path)
    parser.add_argument("--terrain", type=pathlib.Path)
    parser.add_argument("--value-name", default="value", help="name of the value column")
    args = parser.parse_args()

    lines = args.src.read_text(encoding="latin-1").splitlines()
    header = {}
    for line in lines:
        if line.startswith("Werte:"):
            break
        key, _, value = line.partition(";")
        if key.strip().endswith(":") and value.strip():
            header[key.strip().rstrip(":")] = value.strip()
    start = next(i for i, line in enumerate(lines) if line.startswith("Werte:")) + 1
    rows = []
    for line in lines[start:]:
        stamp, _, value = line.partition(";")
        try:
            v = float(value.strip().replace(",", "."))
        except ValueError:
            continue
        rows.append((dt.datetime.strptime(stamp.strip(), "%d.%m.%Y %H:%M:%S").date().isoformat(), v))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["date", args.value_name])
        writer.writerows(rows)
    print(f"{header.get('Messstelle')} HZB {header.get('HZB-Nummer')}, unit {header.get('Einheit')}, "
          f"{rows[0][0]} to {rows[-1][0]}, {len(rows)} values")

    if args.station_list and args.terrain:
        hzb = header.get("HZB-Nummer")
        stations = csv.DictReader(args.station_list.read_text(encoding="latin-1").splitlines(), delimiter=";")
        station = next(s for s in stations if s["hzbnr01"].strip() == hzb)
        keys = [k for k in station if k.startswith("xrkko")] + [k for k in station if k.startswith("yhkko")]
        x, y = (float(station[k].replace(",", ".")) for k in keys[:2])
        grid = json.loads(args.terrain.with_suffix(".json").read_text())
        gx, gy = Transformer.from_crs(31287, grid["crs"], always_xy=True).transform(x, y)
        x0, dx, _, y0, _, dy = grid["transform"]
        print(f"grid position: row {int((gy - y0) / dy)} col {int((gx - x0) / dx)}")


if __name__ == "__main__":
    main()
