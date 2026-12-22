"""Existing supply lines of a region placed on the units of a network (format conversion only).

Reads the region table `regions/<region>/supply.toml` (`[[transfer]]`: source point, town point with a radius,
year, capacity) and the unit labels of the network, and writes the table the game package carries,
`OUT.csv`: id, name, year, source, from_unit, to_units (separated by `;`), capacity_m3d. The source unit is the
unit under the source point; the town units are the units with at least `min_share` of their cells within the
radius of the town point. A town with `zones` (code prefixes of its municipalities) takes instead the units where at least
`min_people_share` of the residents live in those municipalities (`--unit-zones`), whatever the size of the unit. A line whose source lies outside the units is dropped with a note. A spring line with
`catchment_km2` draws on every unit of its spring catchment instead (supply_springs.py), one row per unit with its part
of the capacity; this needs `--lithology` and `--karst-table`.

`[[diversion]]` entries (transfer tunnels of storage hydropower: intake points, target water body by its id in the
waterbodies table or a river point, capacity in m3/s, year) go to `diversions.csv` next to OUT.csv (see
`write_diversions`).

Usage: uv run --project pipeline python -I pipeline/supply_transfers.py SUPPLY_TOML UNITS_DIR OUT.csv
       [--waterbodies WATERBODIES_CSV] [--lithology PREFIX --karst-table CSV] [--unit-zones UNIT_ZONES_CSV]
"""

import argparse
import csv
import json
import pathlib
import sys
import tomllib

import numpy as np
from pyproj import Transformer

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from supply_springs import karst_grid, spring_units

NO_UNIT = 0xFFFFFFFF
# Cells searched around an intake point for the stream (5 cells of 200 m: 1 km), and for the cell that matches a
# published intake catchment (15 cells: 3 km).
SNAP_CELLS = 5
MATCH_CELLS = 15
NO_LIMIT_M3S = 999.0  # a tunnel without a published capacity


def town_units(table: list[dict], zones: list[str], min_share: float) -> list[int]:
    """Units where at least `min_share` of the residents live in the municipalities whose codes start with one of
    `zones`. `table` has the rows of `unit-zones-<year>.csv`; zones of another country carry its code and do not count."""
    everyone, town = {}, {}
    for r in table:
        unit, persons = int(r["unit"]), float(r["persons"])
        everyone[unit] = everyone.get(unit, 0.0) + persons
        if not r["country"] and r["zone"].startswith(tuple(zones)):
            town[unit] = town.get(unit, 0.0) + persons
    return sorted(u for u, n in town.items() if n > 0.0 and n >= min_share * everyone[u])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("table", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--waterbodies", type=pathlib.Path,
                        help="region table of the waterbodies step; needed for [[diversion]] entries")
    parser.add_argument("--lithology", type=pathlib.Path, help="lithology raster (prefix), for spring catchments")
    parser.add_argument("--karst-table", type=pathlib.Path, help="karst share per lithology class")
    parser.add_argument("--unit-zones", type=pathlib.Path,
                        help="residents per unit and municipality (unit, zone, country, persons), for towns with `zones`")
    args = parser.parse_args()
    lines = tomllib.loads(args.table.read_text()).get("transfer", [])
    header = json.loads((args.units / "labels.json").read_text())
    nr, nc = header["rows"], header["cols"]
    labels = np.fromfile(args.units / "labels.bin", dtype="<u4").reshape(nr, nc)
    x0, dx, _, y0, _, dy = header["transform"]
    to_grid = Transformer.from_crs(4326, header["crs"], always_xy=True)
    cells = np.bincount(labels[labels != NO_UNIT].astype(np.int64))
    rows = []
    expanded = []
    karst = None
    for t in lines:
        # A line fed by several spring areas lists them (`from = [[lat, lon], ...]`); it becomes one
        # row per area, the line's capacity split equally among them.
        points = t["from"] if isinstance(t["from"][0], list) else [t["from"]]
        if "catchment_km2" in t:
            if t["source"] != "spring" or args.lithology is None or args.karst_table is None:
                raise SystemExit(f"{t['id']}: catchment_km2 needs source = \"spring\", --lithology and --karst-table")
            if karst is None:
                karst = karst_grid(args.lithology, args.karst_table)
            parts = spring_units([to_grid.transform(p[1], p[0]) for p in points], t["catchment_km2"], labels, karst,
                                 header["transform"], NO_UNIT)
            if not parts:
                print(f"{t['id']}: no karst in the units, dropped")
            for unit, part in parts.items():
                expanded.append({**t, "unit": unit, "id": f"{t['id']}-{unit}", "capacity_m3d": t["capacity_m3d"] * part})
            continue
        for k, p in enumerate(points):
            expanded.append({**t, "from": p, "id": t["id"] if len(points) == 1 else f"{t['id']}-{k + 1}",
                             "capacity_m3d": t["capacity_m3d"] / len(points)})
    for t in expanded:
        if "unit" in t:
            source = t["unit"]
        else:
            x, y = to_grid.transform(t["from"][1], t["from"][0])
            r, c = int((y - y0) / dy), int((x - x0) / dx)
            source = int(labels[r, c]) if 0 <= r < nr and 0 <= c < nc else NO_UNIT
        if source == NO_UNIT:
            print(f"{t['id']}: source outside the units, dropped")
            continue
        town = t["to"]
        if "zones" in town:
            if args.unit_zones is None:
                raise SystemExit(f"{t['id']}: a town with zones needs --unit-zones")
            with open(args.unit_zones, newline="") as handle:
                to = town_units(list(csv.DictReader(handle)), town["zones"], town.get("min_people_share", 0.5))
        else:
            tx, ty = to_grid.transform(town["lon"], town["lat"])
            radius = town["radius_km"] * 1000.0
            rr, cc = np.ogrid[:nr, :nc]
            inside = ((x0 + (cc + 0.5) * dx - tx) ** 2 + (y0 + (rr + 0.5) * dy - ty) ** 2) <= radius ** 2
            hit = labels[inside & (labels != NO_UNIT)].astype(np.int64)
            counts = np.bincount(hit, minlength=len(cells))
            share = counts / np.maximum(cells, 1)
            to = [int(u) for u in np.nonzero(share >= town.get("min_share", 0.3))[0]]
        if not to:
            print(f"{t['id']}: no unit in the town, dropped")
            continue
        rows.append({"id": t["id"], "name": t["name"].replace(",", " "), "year": t["year"], "source": t["source"],
                     "from_unit": source, "to_units": ";".join(str(u) for u in to),
                     "capacity_m3d": round(t["capacity_m3d"], 1)})
        print(f"{t['id']}: unit {source} to units {to}, {t['capacity_m3d']} m3/day from {t['year']}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=["id", "name", "year", "source", "from_unit", "to_units",
                                                    "capacity_m3d"])
        writer.writeheader()
        writer.writerows(rows)
    diversions = tomllib.loads(args.table.read_text()).get("diversion", [])
    if diversions:
        if args.waterbodies is None:
            raise SystemExit("[[diversion]] entries need --waterbodies (the region table of the waterbodies step)")
        out = args.out.parent / "diversions.csv"
        write_diversions(diversions, args.units, args.waterbodies, labels, header, to_grid, out)


def write_diversions(entries: list, units: pathlib.Path, waterbodies: pathlib.Path, labels, header, to_grid,
                     out: pathlib.Path) -> None:
    """Transfer tunnels into water bodies (`[[diversion]]`): every intake point (`intakes`, tables with lat, lon and an
    optional published `catchment_km2`) is snapped to the cell whose upstream area best matches that catchment within
    `MATCH_CELLS`, or without it to the cell of largest upstream area within `SNAP_CELLS` (the stream at the intake); its unit is the source, and its share of the unit's
    water is the intake catchment over the area at the unit outlet (at most 1). A tunnel with several intakes gives its
    capacity to them in proportion to their catchments. The target is the unit of the water body `to` (its id in
    waterbodies.csv); a tunnel into a body that is dropped or missing is skipped with a note. A `to` table of lat and
    lon is a river point instead (a diversion out of the basin, such as a lake drained to a power station in another
    valley): its unit is that of the cell of largest upstream area within `SNAP_CELLS`, and the water enters the reach
    (or the water body of that unit). Writes `diversions.csv`: id, name, year, from_unit, to_unit, capacity_m3s, share
    (upstream_sim::diversion).
    An intake may carry `share`, the part of the river's water at the point that the scheme takes: for the schemes that
    publish no intake catchments, read from the gauge's record before and after the scheme (regions/<country>/supply.toml).
    """
    nr, nc = header["rows"], header["cols"]
    x0, dx, _, y0, _, dy = header["transform"]
    upstream = np.fromfile(units / "upstream_km2.bin", dtype="<f4").reshape(nr, nc)
    with open(units / "units.csv", newline="") as handle:
        table = list(csv.DictReader(handle))
    outlet = {int(r["unit"]): float(r["upstream_km2"]) for r in table}
    downstream = {int(r["unit"]): int(r["downstream"]) for r in table}
    with open(waterbodies, newline="") as handle:
        bodies = {r["id"]: r for r in csv.DictReader(handle)}
    rows = []
    for d in entries:
        if isinstance(d["to"], dict):
            x, y = to_grid.transform(d["to"]["lon"], d["to"]["lat"])
            r, c = int((y - y0) / dy), int((x - x0) / dx)
            r0, r1 = max(r - SNAP_CELLS, 0), min(r + SNAP_CELLS + 1, nr)
            c0, c1 = max(c - SNAP_CELLS, 0), min(c + SNAP_CELLS + 1, nc)
            window = np.where(labels[r0:r1, c0:c1] != NO_UNIT, upstream[r0:r1, c0:c1], -1.0)
            k = int(np.argmax(window))
            if window.flat[k] <= 0:
                print(f"{d['id']}: target point outside the units, skipped")
                continue
            target_unit = int(labels[r0 + k // window.shape[1], c0 + k % window.shape[1]])
            target_name = f"the river ({window.flat[k]:.0f} km2)"
        else:
            body = bodies.get(d["to"])
            if body is None or body["dropped"] == "1":
                print(f"{d['id']}: water body {d['to']} is not placed, tunnel skipped")
                continue
            target_unit, target_name = int(body["unit"]), d["to"]
        intakes = []
        for intake in d["intakes"]:
            lat, lon, target = intake["lat"], intake["lon"], intake.get("catchment_km2")
            x, y = to_grid.transform(lon, lat)
            r, c = int((y - y0) / dy), int((x - x0) / dx)
            k_cells = MATCH_CELLS if target else SNAP_CELLS
            r0, r1 = max(r - k_cells, 0), min(r + k_cells + 1, nr)
            c0, c1 = max(c - k_cells, 0), min(c + k_cells + 1, nc)
            window = np.where(labels[r0:r1, c0:c1] != NO_UNIT, upstream[r0:r1, c0:c1], -1.0)
            if target:
                # The stream cell whose upstream area best matches the published intake catchment.
                misfit = np.where(window > 0, np.abs(np.log(np.maximum(window, 1e-6) / target)), np.inf)
                k = int(np.argmin(misfit))
            else:
                k = int(np.argmax(window))
            rr, cc = r0 + k // window.shape[1], c0 + k % window.shape[1]
            if window.flat[k] <= 0:
                print(f"{d['id']}: intake {lat}, {lon} outside the units, skipped")
                continue
            unit = int(labels[rr, cc])
            if "share" in intake:
                # `share`: the part of the river's water at the point that the scheme takes. The point lies on a river, often
                # just below a unit outlet: the outlet of the closest upstream area is taken, as for the gauges.
                near = [unit] + [u for u, down in downstream.items() if down == unit]
                unit = min(near, key=lambda u: abs(np.log(outlet[u] / float(upstream[rr, cc]))))
                intakes.append((unit, intake["share"] * outlet[unit]))
                continue
            intakes.append((unit, float(upstream[rr, cc])))
        total = sum(a for _, a in intakes)
        by_unit: dict = {}
        for unit, area in intakes:
            by_unit[unit] = by_unit.get(unit, 0.0) + area
        for unit, area in by_unit.items():
            if unit == target_unit:
                continue
            rows.append({"id": f"{d['id']}-{unit}" if len(by_unit) > 1 else d["id"], "name": d["name"].replace(",", " "),
                         "year": d["year"], "from_unit": unit, "to_unit": target_unit,
                         "capacity_m3s": round(d.get("capacity_m3s", NO_LIMIT_M3S) * area / total, 3), "share": area,
                         "target": target_name})
    # The catchment a tunnel takes is compared with the water that still reaches the unit: the catchments taken further
    # upstream are gone from its outflow, unless their tunnel returns them above it.
    def passes(unit: int, goal: int) -> bool:
        while unit >= 0 and unit != goal:
            unit = downstream[unit]
        return unit == goal

    taken = [(r["from_unit"], r["to_unit"], r["share"]) for r in rows]
    for r in rows:
        here = r["from_unit"]
        gone = sum(area for source, target, area in taken
                   if source != here and passes(source, here) and not passes(target, here))
        area, left = r["share"], max(outlet[here] - gone, 1e-6)
        r["share"] = round(min(1.0, area / left), 4)
        print(f"{r['id']}: unit {here} ({area:.1f} of {left:.1f} km2, {gone:.1f} km2 taken above) to {r.pop('target')} "
              f"in unit {r['to_unit']}, {r['capacity_m3s']} m3/s from {r['year']}")
    with open(out, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=["id", "name", "year", "from_unit", "to_unit", "capacity_m3s", "share"])
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
