"""River nitrate of the Austrian monitoring stations (Nitrate Directive report) on a unit network, for validation.

Format conversion and spatial join only. Inputs:
  - the text of the Austrian report under the Nitrate Directive 91/676/EEC, "Oesterreichischer Bericht 2024 -
    Zusatzband Auswertungen" (BMLUK, 2024), table 1 "Nitrat in Fliessgewaessern - Konzentrationen fuer den Zeitraum
    2015-2019": station code, name, river, number of samples, mean, winter mean and maximum 2015-2019 in mg nitrate
    (NO3) per litre; the text is the `pdftotext -layout` output of the report (lines that start with the code);
  - the station list of the river monitoring network, "GZUEV Messnetz Fliessgewaesser" (Umweltbundesamt for BMLUK,
    data.gv.at, CC BY 4.0): GeoPackage layer FWMST with the code (PK) and the point in EPSG:31287.
A station is placed on the cell with the largest upstream area within `--radius` cells of its point on the grid of
the units (the river, not a side slope), and takes the unit of that cell; stations outside the units are dropped.

Writes OUT.csv: code, name, river, unit, upstream_km2, samples, no3_mean_mg_l, no3_winter_mg_l, no3_max_mg_l.

Usage: uv run --project pipeline python -I pipeline/quality_obs_nitrate_at.py REPORT_TXT STATIONS_GPKG UNITS_DIR OUT.csv
       [--radius 3]
"""

import argparse
import csv
import json
import pathlib
import re

import numpy as np
import pyogrio
from pyproj import Transformer

ROW = re.compile(r"^\s*(FW\d{8})\s+(.*?)\s+(\d+)\s+(\d+,\d+)\s+(\d+,\d+)\s+(\d+,\d+)\s*$")


def table_one(text: str) -> dict[str, dict]:
    """Rows of table 1 (concentrations 2015-2019): the lines between its heading and table 2."""
    rows, inside = {}, False
    for line in text.splitlines():
        if "Tabelle 1 Nitrat in Fließgewässern – Konzentrationen" in line and "...." not in line:
            inside = True
            continue
        if inside and "Tabelle 2 Nitrat in Fließgewässern" in line and "...." not in line:
            break
        m = ROW.match(line) if inside else None
        if m:
            code, rest, n, mean, winter, peak = m.groups()
            parts = re.split(r"\s{2,}", rest.strip())
            def num(v):
                return float(v.replace(",", "."))
            rows[code] = {"name": parts[0] if parts else "", "river": parts[-1] if len(parts) > 1 else "",
                          "samples": int(n), "mean": num(mean), "winter": num(winter), "max": num(peak)}
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("report", type=pathlib.Path)
    parser.add_argument("stations", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--radius", type=int, default=3)
    args = parser.parse_args()

    rows = table_one(args.report.read_text(encoding="utf-8"))
    header = json.loads((args.units / "labels.json").read_text())
    nr, nc = header["rows"], header["cols"]
    labels = np.fromfile(args.units / "labels.bin", dtype="<u4").reshape(nr, nc)
    upstream = np.fromfile(args.units / "upstream_km2.bin", dtype="<f4").reshape(nr, nc)
    x0, dx, _, y0, _, dy = header["transform"]
    points = pyogrio.read_dataframe(args.stations, columns=["PK"])
    to_grid = Transformer.from_crs(points.crs, header["crs"], always_xy=True)
    out, r = [], args.radius
    for code, geom in zip(points["PK"], points.geometry):
        if code not in rows:
            continue
        x, y = to_grid.transform(geom.x, geom.y)
        row, col = int((y - y0) / dy), int((x - x0) / dx)
        r0, r1, c0, c1 = max(row - r, 0), min(row + r + 1, nr), max(col - r, 0), min(col + r + 1, nc)
        if r0 >= r1 or c0 >= c1:
            continue
        window = np.where(labels[r0:r1, c0:c1] != 0xFFFFFFFF, upstream[r0:r1, c0:c1], -1.0)
        k = int(np.argmax(window))
        if window.flat[k] < 0:
            continue
        i, j = r0 + k // (c1 - c0), c0 + k % (c1 - c0)
        s = rows[code]
        out.append({"code": code, "name": s["name"].replace(",", " "), "river": s["river"].replace(",", " "),
                    "unit": int(labels[i, j]), "upstream_km2": f"{float(upstream[i, j]):.1f}",
                    "samples": s["samples"], "no3_mean_mg_l": s["mean"], "no3_winter_mg_l": s["winter"],
                    "no3_max_mg_l": s["max"]})
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=list(out[0]))
        writer.writeheader()
        writer.writerows(out)
    print(f"{len(rows)} stations in table 1, {len(out)} placed on the units")


if __name__ == "__main__":
    main()
