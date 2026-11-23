"""Water-temperature series of eHYD gauges inside a unit network, for validating river temperature.

Format conversion and spatial join only. Reads the eHYD surface-water bundle (owf): the station
list (coordinates in MGI Austria Lambert, EPSG:31287) and the monthly mean water temperature
files WT-Monatsmittel-<HZB>.csv (eHYD, BML, open data, CC BY 4.0). A station is kept if its
position falls on a unit of the label grid; lake series are skipped.

Writes OUT/stations.csv (hzb, name, river, unit, csv) and OUT/wt-<hzb>.csv (date, value_c;
the date is the first day of the month the mean belongs to).

Usage: uv run --project pipeline python -I pipeline/quality_obs_ehyd_wt.py OWF_DIR LABELS_PREFIX OUT_DIR
"""

import argparse
import csv
import datetime as dt
import json
import pathlib

import numpy as np
from pyproj import Transformer


def read_series(path: pathlib.Path):
    lines = path.read_text(encoding="latin-1").splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith("Werte:")) + 1
    rows = []
    for line in lines[start:]:
        stamp, _, value = line.partition(";")
        try:
            v = float(value.strip().replace(",", "."))
        except ValueError:
            continue
        d = dt.datetime.strptime(stamp.strip(), "%d.%m.%Y %H:%M:%S").date()
        rows.append((d.replace(day=1).isoformat(), v))
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("owf", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = header["transform"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    to_grid = Transformer.from_crs("EPSG:31287", header["crs"], always_xy=True)
    args.out.mkdir(parents=True, exist_ok=True)
    stations = []
    with open(args.owf / "messstellen_owf.csv", encoding="latin-1", newline="") as handle:
        for r in csv.DictReader(handle, delimiter=";"):
            hzb = r["hzbnr01"]
            if r["gew03"].strip().endswith("See") or "See mit" in r["gew03"]:
                continue  # lake series, not river temperature
            series = args.owf / "WT-Monatsmittel" / f"WT-Monatsmittel-{hzb}.csv"
            if not series.exists():
                continue
            try:
                x, y = to_grid.transform(float(r["xrkko08"].replace(",", ".")), float(r["yhkko09"].replace(",", ".")))
            except ValueError:
                continue
            col, row = int((x - x0) / dx), int((y - y0) / dy)
            if not (0 <= row < labels.shape[0] and 0 <= col < labels.shape[1]) or labels[row, col] == 0xFFFFFFFF:
                continue
            rows = read_series(series)
            out_csv = args.out / f"wt-{hzb}.csv"
            with open(out_csv, "w", newline="") as h:
                w = csv.writer(h)
                w.writerow(["date", "value_c"])
                w.writerows(rows)
            stations.append((hzb, r["mstnam02"], r["gew03"], int(labels[row, col]), out_csv.name))
    with open(args.out / "stations.csv", "w", newline="") as h:
        w = csv.writer(h)
        w.writerow(["hzb", "name", "river", "unit", "csv"])
        w.writerows(stations)
    for s in stations:
        print(s)


if __name__ == "__main__":
    main()
