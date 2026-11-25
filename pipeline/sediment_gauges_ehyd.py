"""Suspended-sediment gauges of eHYD as a gauge table for `upstream-cli country run --sediment-gauges`.

Format conversion only. Reads every `Schwebstoff-Tagesfracht-<hzb>.csv` of the eHYD surface-water bundle (daily
suspended load, t; Hydrographic Service of Austria, CC BY 4.0, validation only), writes `<out>/<hzb>.csv` with
`date,value` (t per day) and `<out>/sediment-gauges.csv` with `hzb,name,river,row,col,area_km2,series`, the station
position on the terrain grid from the station list (MGI / Austria Lambert, EPSG:31287) and the catchment area of the
file header.

Usage: uv run --project pipeline python -I pipeline/sediment_gauges_ehyd.py OWF_DIR TERRAIN_PREFIX OUT_DIR
"""

import argparse
import csv
import datetime as dt
import json
import pathlib

from pyproj import Transformer


def read_ehyd(path: pathlib.Path) -> tuple[dict, list]:
    """Header fields and (date, value) rows of an eHYD export file."""
    lines = path.read_text(encoding="latin-1").splitlines()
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
    return header, rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("owf", type=pathlib.Path, help="eHYD folder owf/ (station list and Schwebstoff-Tagesfracht/)")
    parser.add_argument("terrain", type=pathlib.Path, help="terrain grid prefix (its .json header)")
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    stations = {
        s["hzbnr01"].strip(): s
        for s in csv.DictReader(
            (args.owf / "messstellen_owf.csv").read_text(encoding="latin-1").splitlines(), delimiter=";"
        )
    }
    grid = json.loads(args.terrain.with_suffix(".json").read_text())
    to_grid = Transformer.from_crs(31287, grid["crs"], always_xy=True)
    x0, dx, _, y0, _, dy = grid["transform"]
    args.out.mkdir(parents=True, exist_ok=True)
    table = []
    for path in sorted((args.owf / "Schwebstoff-Tagesfracht").glob("Schwebstoff-Tagesfracht-*.csv")):
        header, rows = read_ehyd(path)
        hzb = header.get("HZB-Nummer", "")
        station = stations.get(hzb)
        if station is None or not rows:
            print(f"{path.name}: no station position or no values, skipped")
            continue
        keys = [k for k in station if k.startswith("xrkko")] + [k for k in station if k.startswith("yhkko")]
        x, y = (float(station[k].replace(",", ".")) for k in keys[:2])
        gx, gy = to_grid.transform(x, y)
        area = float(header.get("orogr.Einzugsgebiet [km²]", "0").replace(",", "."))
        series = args.out / f"{hzb}.csv"
        with open(series, "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["date", "value"])
            writer.writerows(rows)
        table.append([hzb, header.get("Messstelle", ""), header.get("Gewässer", ""), int((gy - y0) / dy),
                      int((gx - x0) / dx), area, series])
    with open(args.out / "sediment-gauges.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["hzb", "name", "river", "row", "col", "area_km2", "series"])
        writer.writerows(table)
    print(f"{len(table)} suspended-sediment gauges in {args.out / 'sediment-gauges.csv'}")


if __name__ == "__main__":
    main()
