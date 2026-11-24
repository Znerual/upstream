"""Assign industrial releases to water (table of eprtr_convert.py) to the unit catchments.

Format conversion and spatial join only; the loads are computed in Rust
(`upstream_sim::quality::industry`). A facility is placed in the unit that contains its
position, which stands in for the unit of its outfall (the discharge point is not reported; a
facility on a slope above a river may discharge into the neighbouring unit). Facilities
outside the unit network are dropped.

Writes OUT.csv: unit, facility, name, sector, pollutant, year, kg_yr, accidental_kg.

Usage: uv run --project pipeline python -I pipeline/loads_industry_eprtr.py TABLE LABELS_PREFIX OUT.csv
"""

import argparse
import csv
import json
import pathlib

import numpy as np
from pyproj import Transformer


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("table", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = header["transform"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    to_grid = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True)
    rows, unit_of = [], {}
    with open(args.table, newline="") as handle:
        for r in csv.DictReader(handle):
            fid = r["facility"]
            if fid not in unit_of:
                x, y = to_grid.transform(float(r["lon"]), float(r["lat"]))
                col, row = int((x - x0) / dx), int((y - y0) / dy)
                inside = 0 <= row < labels.shape[0] and 0 <= col < labels.shape[1]
                unit = int(labels[row, col]) if inside else 0xFFFFFFFF
                unit_of[fid] = None if unit == 0xFFFFFFFF else unit
            if unit_of[fid] is not None:
                rows.append((unit_of[fid], fid, r["name"], r["sector"], r["pollutant"], int(r["year"]),
                             r["kg_yr"], r["accidental_kg"]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["unit", "facility", "name", "sector", "pollutant", "year", "kg_yr", "accidental_kg"])
        w.writerows(sorted(rows))
    print(f"{len({r[1] for r in rows})} facilities inside the network, {len(rows)} release rows")


if __name__ == "__main__":
    main()
