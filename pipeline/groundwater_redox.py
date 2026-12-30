"""Reduced share of the groundwater of every unit from groundwater bodies with oxygen measurements.

BODIES.csv (`regions/<region>/groundwater_redox.csv`: body, reduced_share) holds the share of the wells of a body whose water has less
than 1 mg/l oxygen. The share of a unit is that of its bodies, weighted by the part of its cells that lies in them; the rest of the unit
counts as oxic. OUT.csv (`unit,reduced_share`) has the units with a share above 0 only.

Usage: uv run --project pipeline python -I pipeline/groundwater_redox.py BODIES.csv BODIES.gpkg UNITS_DIR OUT.csv
"""

import argparse
import csv
import pathlib
import sys

import geopandas as gpd

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import quality_obs_snap
from quality_groundwater_at import overlap


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("table", "geometry", "units", "out"):
        parser.add_argument(name, type=pathlib.Path)
    args = parser.parse_args()
    with args.table.open(encoding="utf-8") as f:
        share = {r["body"]: float(r["reduced_share"]) for r in csv.DictReader(x for x in f if not x.startswith("#"))}
    network = quality_obs_snap.Network(args.units)
    bodies = gpd.read_file(args.geometry).to_crs(network.crs)
    missing = set(share) - set(bodies.PK)
    if missing:
        raise SystemExit(f"groundwater bodies without a geometry: {sorted(missing)}")
    cells = overlap(bodies[bodies.PK.isin(share)].reset_index(drop=True), network)
    units = (cells.cover * cells.code.map(share)).groupby(cells.unit).sum()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["unit", "reduced_share"])
        writer.writerows((int(u), f"{s:.4f}") for u, s in units.items() if s > 0.0)
    print(f"{len(units)} units with reduced groundwater -> {args.out}")


if __name__ == "__main__":
    main()
