"""Assign wastewater treatment plants (HydroWASTE v1.0) to the unit catchments of a network.

Format conversion and spatial join only; the loads are computed in Rust (quality/sources.rs).
Source: Ehalt Macedo et al. 2022, Earth Syst. Sci. Data 14, 559-577, HydroWASTE v1.0, figshare
10.6084/m9.figshare.14847786, licence CC BY 4.0 (checked on the figshare record, 2026-11).
Plants are placed by their estimated outfall (LAT_OUT, LON_OUT); those whose outfall lies
outside the unit network are dropped (their load does not enter it).

Writes OUT.csv: unit, name, pop_served, discharge_m3d, level (primary|secondary|advanced),
design_cap, status.

Usage: uv run --project pipeline python -I pipeline/loads_plants_hydrowaste.py HYDROWASTE_CSV LABELS_PREFIX OUT.csv
       [--country ISO3[,ISO3...]]
"""

import argparse
import csv
import json
import pathlib

import numpy as np
from pyproj import Transformer


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("src", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--country", default="AUT",
                        help="ISO3 code of the country to keep, or several separated by commas (a country model whose "
                             "domain holds foreign headwaters keeps the plants of the neighbours inside it)")
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = header["transform"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    to_grid = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True)
    keep = set(args.country.split(","))
    rows = []
    with open(args.src, encoding="latin-1", newline="") as handle:
        for r in csv.DictReader(handle):
            if r["CNTRY_ISO"] not in keep:
                continue
            if r["STATUS"] in ("Closed", "Decommissioned", "Non-Operational", "Projected", "Proposed"):
                continue
            x, y = to_grid.transform(float(r["LON_OUT"]), float(r["LAT_OUT"]))
            col, row = int((x - x0) / dx), int((y - y0) / dy)
            if not (0 <= row < labels.shape[0] and 0 <= col < labels.shape[1]):
                continue
            unit = int(labels[row, col])
            if unit == 0xFFFFFFFF:
                continue
            rows.append((unit, r["WWTP_NAME"].strip(), float(r["POP_SERVED"]), float(r["WASTE_DIS"]),
                         r["LEVEL"].lower(), r["DESIGN_CAP"] or "", r["STATUS"]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["unit", "name", "pop_served", "discharge_m3d", "level", "design_cap", "status"])
        w.writerows(sorted(rows))
    print(f"{len(rows)} plants inside the network, {sum(r[2] for r in rows):.0f} persons served")


if __name__ == "__main__":
    main()
