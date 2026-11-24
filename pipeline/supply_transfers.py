"""Existing supply lines of a region placed on the units of a network (format conversion only).

Reads the region table `regions/<region>/supply.toml` (`[[transfer]]`: source point, town point with a radius,
year, capacity) and the unit labels of the network, and writes the table the game package carries,
`OUT.csv`: id, name, year, source, from_unit, to_units (separated by `;`), capacity_m3d. The source unit is the
unit under the source point; the town units are the units with at least `min_share` of their cells within the
radius of the town point. A line whose source lies outside the units is dropped with a note.

Usage: uv run --project pipeline python -I pipeline/supply_transfers.py SUPPLY_TOML UNITS_DIR OUT.csv
"""

import argparse
import csv
import json
import pathlib
import tomllib

import numpy as np
from pyproj import Transformer

NO_UNIT = 0xFFFFFFFF


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("table", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    lines = tomllib.loads(args.table.read_text()).get("transfer", [])
    header = json.loads((args.units / "labels.json").read_text())
    nr, nc = header["rows"], header["cols"]
    labels = np.fromfile(args.units / "labels.bin", dtype="<u4").reshape(nr, nc)
    x0, dx, _, y0, _, dy = header["transform"]
    to_grid = Transformer.from_crs(4326, header["crs"], always_xy=True)
    cells = np.bincount(labels[labels != NO_UNIT].astype(np.int64))
    rows = []
    for t in lines:
        x, y = to_grid.transform(t["from"][1], t["from"][0])
        r, c = int((y - y0) / dy), int((x - x0) / dx)
        source = int(labels[r, c]) if 0 <= r < nr and 0 <= c < nc else NO_UNIT
        if source == NO_UNIT:
            print(f"{t['id']}: source outside the units, dropped")
            continue
        town = t["to"]
        tx, ty = to_grid.transform(town["lon"], town["lat"])
        radius = town["radius_km"] * 1000.0
        rr, cc = np.ogrid[:nr, :nc]
        inside = ((x0 + (cc + 0.5) * dx - tx) ** 2 + (y0 + (rr + 0.5) * dy - ty) ** 2) <= radius ** 2
        hit = labels[inside & (labels != NO_UNIT)].astype(np.int64)
        counts = np.bincount(hit, minlength=len(cells))
        share = counts / np.maximum(cells, 1)
        to = [int(u) for u in np.nonzero(share >= town.get("min_share", 0.3))[0]]
        if not to:
            print(f"{t['id']}: no unit in the town circle, dropped")
            continue
        rows.append({"id": t["id"], "name": t["name"].replace(",", " "), "year": t["year"], "source": t["source"],
                     "from_unit": source, "to_units": ";".join(str(u) for u in to),
                     "capacity_m3d": t["capacity_m3d"]})
        print(f"{t['id']}: unit {source} to units {to}, {t['capacity_m3d']} m3/day from {t['year']}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=["id", "name", "year", "source", "from_unit", "to_units",
                                                    "capacity_m3d"])
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
