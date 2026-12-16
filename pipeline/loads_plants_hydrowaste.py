"""Assign wastewater treatment plants (HydroWASTE v1.0) to the unit catchments of a network.

Format conversion and spatial join only; the loads are computed in Rust (quality/sources.rs).
Source: Ehalt Macedo et al. 2022, Earth Syst. Sci. Data 14, 559-577, HydroWASTE v1.0, figshare
10.6084/m9.figshare.14847786, licence CC BY 4.0 (checked on the figshare record, 2026-11).
Plants are placed by their estimated outfall (LAT_OUT, LON_OUT); those whose outfall lies
outside the unit network are dropped (their load does not enter it).

Receiving river (`--upstream`, the units' upstream-area raster): HydroWASTE snaps the outfall to the HydroRIVERS
network and gives the receiving river's mean discharge (RIVER_DIS, m3/s). On a terrain grid with another routing the
outfall point can fall beside that river, into a small side catchment (on the 200 m grid of the country the Neu-Ulm
plant of 355,000 persons fell into a 41 km2 unit beside the Danube). Where the cell of the outfall drains less than
`RIVER_DIS / --max-specific-runoff` (the smallest area that can yield the river's discharge at a high specific runoff,
default 0.05 m3/s per km2, about the wettest Alpine catchments), the outfall moves to the nearest cell within
`--search-km` that drains at least that area (ties: the larger area); without one it stays. A plain spatial join: the
discharge is HydroWASTE's, the areas are the network's. With `--gauges` the limit follows the region: twice the median
specific runoff of the five nearest gauges, at most `--max-specific-runoff`, which stays the second choice. The wettest Alpine runoff let a plant of the dry
east (Jaromerice, 9,900 persons, river 1.1 m3/s) stay on a 30 km2 brook of 0.06 m3/s.

Writes OUT.csv: unit, name, pop_served, discharge_m3d, level (primary|secondary|advanced),
design_cap, status.

Usage: uv run --project pipeline python -I pipeline/loads_plants_hydrowaste.py HYDROWASTE_CSV LABELS_PREFIX OUT.csv
       [--country ISO3[,ISO3...]] [--upstream UPSTREAM_KM2_BIN [--gauges GAUGES_CSV] [--max-specific-runoff 0.05] [--search-km 5]]
"""

import argparse
import csv
import json
import pathlib

import numpy as np
from pyproj import Transformer

GAUGES_NEAR = 5
RUNOFF_FACTOR = 2.0
MIN_DAYS = 365


def gauge_runoff(path: pathlib.Path) -> np.ndarray:
    """Row, column and mean specific runoff (m3/s per km2) of the gauges of a table with `row,col,area_km2,series`."""
    out = []
    with open(path, encoding="utf-8", newline="") as handle:
        for gauge in csv.DictReader(handle):
            series = pathlib.Path(gauge["series"])
            if not series.is_file():
                continue
            flow = np.genfromtxt(series, delimiter=",", skip_header=1, usecols=1)
            flow = flow[np.isfinite(flow) & (flow >= 0.0)]
            if len(flow) >= MIN_DAYS:
                out.append((float(gauge["row"]), float(gauge["col"]), flow.mean() / float(gauge["area_km2"])))
    return np.array(out).reshape(-1, 3)


def runoff_limit(gauges: np.ndarray, row: int, col: int, highest: float) -> float:
    """Highest specific runoff a river at this cell may have: the gauges nearby times RUNOFF_FACTOR, at most `highest`."""
    if len(gauges) == 0:
        return highest
    nearest = np.argsort((gauges[:, 0] - row) ** 2 + (gauges[:, 1] - col) ** 2)[:GAUGES_NEAR]
    return min(highest, RUNOFF_FACTOR * float(np.median(gauges[nearest, 2])))


def nearest_river(upstream: np.ndarray, labels: np.ndarray, row: int, col: int, need_km2: float,
                  offsets: list[tuple[int, int]]) -> tuple[int, int] | None:
    """Nearest cell of the network that drains `need_km2`, of equally near ones the largest river; `offsets` by distance."""
    best = None
    for i, j in offsets:
        a, b = row + i, col + j
        if not (0 <= a < labels.shape[0] and 0 <= b < labels.shape[1]) or labels[a, b] == 0xFFFFFFFF:
            continue
        if upstream[a, b] >= need_km2:
            d2 = i * i + j * j
            if best is None or (d2 == best[0] and upstream[a, b] > upstream[best[1]]):
                best = (d2, (a, b))
            elif d2 > best[0]:
                break
    return best[1] if best else None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("src", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--country", default="AUT",
                        help="ISO3 code of the country to keep, or several separated by commas (a country model whose "
                             "domain holds foreign headwaters keeps the plants of the neighbours inside it)")
    parser.add_argument("--upstream", type=pathlib.Path,
                        help="upstream area per cell (upstream_km2.bin of the units folder, float32 km2): snap the "
                             "outfall to its receiving river")
    parser.add_argument("--gauges", type=pathlib.Path, help="gauge table with row, col, area_km2 and series")
    parser.add_argument("--max-specific-runoff", type=float, default=0.05, help="m3/s per km2")
    parser.add_argument("--search-km", type=float, default=5.0)
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = header["transform"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    to_grid = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True)
    keep = set(args.country.split(","))
    upstream = None
    if args.upstream is not None:
        upstream = np.fromfile(args.upstream, dtype="<f4").reshape(labels.shape)
        reach = int(args.search_km * 1000 / abs(dx))
        offsets = sorted(((i, j) for i in range(-reach, reach + 1) for j in range(-reach, reach + 1)
                          if i * i + j * j <= reach * reach), key=lambda o: o[0] * o[0] + o[1] * o[1])
    gauges = gauge_runoff(args.gauges) if args.gauges else np.empty((0, 3))
    moved = []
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
            discharge = float(r["RIVER_DIS"] or 0)
            for limit in (runoff_limit(gauges, row, col, args.max_specific_runoff), args.max_specific_runoff):
                need = discharge / limit
                if upstream is None or upstream[row, col] >= need:
                    break
                cell = nearest_river(upstream, labels, row, col, need, offsets)
                if cell is not None:
                    moved.append(f"{r['WWTP_NAME'].strip()}: {upstream[row, col]:.0f} -> {upstream[cell]:.0f} km2 "
                                 f"({np.hypot(cell[0] - row, cell[1] - col) * abs(dx) / 1000:.1f} km)")
                    unit = int(labels[cell])
                    break
            rows.append((unit, r["WWTP_NAME"].strip(), float(r["POP_SERVED"]), float(r["WASTE_DIS"]),
                         r["LEVEL"].lower(), r["DESIGN_CAP"] or "", r["STATUS"]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["unit", "name", "pop_served", "discharge_m3d", "level", "design_cap", "status"])
        w.writerows(sorted(rows))
    print(f"{len(rows)} plants inside the network, {sum(r[2] for r in rows):.0f} persons served; "
          f"{len(moved)} outfalls moved to their receiving river" + "".join(f"\n  {m}" for m in moved))


if __name__ == "__main__":
    main()
