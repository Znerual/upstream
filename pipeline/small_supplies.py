"""Share of the people of every unit on small supplies (house wells, springs of hamlets).

TABLE.csv (`regions/<region>/small_supplies.csv`: zones, people_share) gives the share by prefixes of the municipality codes; the longest
prefix wins. RESIDENTS.csv is the table of the residents by unit and municipality (`unit,zone,country,persons`, step population). OUT.csv
(`unit,people_share`) has the mean of a unit over its residents, for the units with residents in the zones of the table.

Usage: uv run --project pipeline python -I pipeline/small_supplies.py TABLE.csv RESIDENTS.csv OUT.csv
"""

import argparse
import csv
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from irrigation_districts import district_of


def unit_shares(units: np.ndarray, codes: np.ndarray, persons: np.ndarray, zones: list[list[str]], shares: np.ndarray) -> dict[int, float]:
    """Mean share of the residents of every unit; residents outside the zones count with 0, units without any resident inside are left out."""
    zone = district_of(codes, zones)
    out = {}
    for u in np.unique(units[zone >= 0]):
        here = units == u
        share = np.where(zone[here] >= 0, shares[zone[here]], 0.0)
        if persons[here].sum() > 0.0:
            out[int(u)] = float(np.average(share, weights=persons[here]))
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("table", "residents", "out"):
        parser.add_argument(name, type=pathlib.Path)
    args = parser.parse_args()
    with args.table.open(encoding="utf-8") as f:
        rows = list(csv.DictReader(x for x in f if not x.startswith("#")))
    with args.residents.open(encoding="utf-8") as f:
        people = list(csv.DictReader(f))
    units = np.array([int(r["unit"]) for r in people])
    persons = np.array([float(r["persons"]) for r in people])
    share = unit_shares(units, np.array([int(r["zone"]) for r in people]), persons, [r["zones"].split(";") for r in rows],
                        np.array([float(r["people_share"]) for r in rows]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["unit", "people_share"])
        writer.writerows((u, f"{s:.4f}") for u, s in share.items())
    total = sum(s * persons[units == u].sum() for u, s in share.items())
    print(f"{total:.0f} people on small supplies in {len(share)} units -> {args.out}")


if __name__ == "__main__":
    main()
