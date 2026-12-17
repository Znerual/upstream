"""River nitrate of the Austrian monitoring stations (Nitrate Directive report) on a unit network, for validation.

Format conversion and spatial join only. Inputs:
  - the text of the Austrian report under the Nitrate Directive 91/676/EEC, "Oesterreichischer Bericht 2024 -
    Zusatzband Auswertungen" (BMLUK, 2024), table 1 "Nitrat in Fliessgewaessern - Konzentrationen fuer den Zeitraum
    2015-2019": station code, name, river, number of samples, mean, winter mean and maximum 2015-2019 in mg nitrate
    (NO3) per litre; the text is the `pdftotext -layout` output of the report (lines that start with the code);
  - the station list of the river monitoring network, "GZUEV Messnetz Fliessgewaesser" (Umweltbundesamt for BMLUK,
    data.gv.at, CC BY 4.0): GeoPackage layer FWMST with the code (PK) and the point in EPSG:31287.
A station is placed on the cell with the largest upstream area within `--radius` cells of its point on the grid of
the units (the river, not a side slope), and takes the unit of that cell; stations outside the units are dropped. With
`--rivers` the cell is the one whose catchment is nearest to that of the water body at the station (DETAIL_EZGKM2):
without it a station beside a small stream can land on the main river, and one at the edge of the window on a ditch.
The plan counts the catchment of a border river within Austria only: such a station takes the largest river near it when
no catchment fits, and at once when the body holds less than 50 km2 (the Gailitz enters with 2 km2 of its 210).

Writes OUT.csv: code, name, river, unit, upstream_km2, samples, no3_mean_mg_l, no3_winter_mg_l, no3_max_mg_l.

Usage: uv run --project pipeline python -I pipeline/quality_obs_nitrate_at.py REPORT_TXT STATIONS_GPKG UNITS_DIR OUT.csv
       [--rivers OWK_GPKG] [--radius 3]
"""

import argparse
import csv
import pathlib
import re
import sys

import pyogrio
from pyproj import Transformer

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import quality_obs_snap

# Catchments that the plan gives wrongly, km2: the last body of the Krems carries that of the Traun. Value of the gauge
# Kremsdorf just above the station (Land Oberoesterreich, Amtliches Immissionsmessnetz, CC BY 4.0).
CATCHMENT_KM2 = {"FW40713047": 365.64}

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


def place(network: quality_obs_snap.Network, x: float, y: float, area: float | None, border: bool, radius: int):
    """(unit, upstream km2) of a station whose water body ends with `area` km2 (None: the largest river near it)."""
    if area is None:
        return network.place(x, y, None, radius)
    # The published catchment is that of the end of the water body; the station may lie well above it.
    found = network.place(x, y, area, radius, tolerance=0.5)
    if found is None and not (border and area < 50.0):
        found = network.place(x, y, area, 3 * radius)
    if found is None and (border or area > 10000.0):
        largest = network.place(x, y, None, radius)
        found = largest if largest and largest[1] > area else None
    return found


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("report", type=pathlib.Path)
    parser.add_argument("stations", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--rivers", type=pathlib.Path, help="river water bodies of the NGP (DETAIL_EZGKM2)")
    parser.add_argument("--radius", type=int, default=3)
    args = parser.parse_args()

    rows = table_one(args.report.read_text(encoding="utf-8"))
    network = quality_obs_snap.Network(args.units)
    points = pyogrio.read_dataframe(args.stations, columns=["PK"])
    to_grid = Transformer.from_crs(points.crs, network.crs, always_xy=True)
    areas, border = [None] * len(points), [False] * len(points)
    if args.rivers:
        bodies = pyogrio.read_dataframe(args.rivers, columns=["DETAIL_EZGKM2", "GRENZUEBERSCHR"]).to_crs(points.crs)
        bodies = bodies[bodies.geometry.notna()]
        near, body = bodies.sindex.nearest(points.geometry, max_distance=300.0, return_all=False)
        for k, b in zip(near, body):
            areas[k] = float(str(bodies["DETAIL_EZGKM2"].values[b]).replace(",", ".") or "nan")
            border[k] = str(bodies["GRENZUEBERSCHR"].values[b]) in ("1", "ja")
    out = []
    for code, geom, area, crosses in zip(points["PK"], points.geometry, areas, border):
        if code not in rows:
            continue
        x, y = to_grid.transform(geom.x, geom.y)
        found = place(network, x, y, CATCHMENT_KM2.get(code, area), crosses, args.radius)
        if found is None:
            continue
        s = rows[code]
        out.append({"code": code, "name": s["name"].replace(",", " "), "river": s["river"].replace(",", " "),
                    "unit": found[0], "upstream_km2": f"{found[1]:.1f}",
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
