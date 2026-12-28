"""Water of industry and power stations by unit: the national record of a region placed on its works.

Reads `regions/<region>/works_water.toml` (national volumes by year, works with their weights and river shares, small users by state)
and the table of the works (`industry_history.csv`), and writes `OUT.csv` with one row for each works and one for each unit with small
users: `unit,sector,name,river_share,consumptive` and a column `y<year>` in m3/day for each year of the national table. The weights of
the works that are open in a year are scaled to the national volume of the year.

A works that takes river water stands at the unit with the largest catchment within `--reach-km`: the map point of a works at the Danube
often lies in the unit of a brook.

Usage: uv run --project pipeline python -I pipeline/works_water.py WORKS.toml HISTORY.csv UNITS_DIR DEMAND.csv UNIT_ZONES.csv
       OUT.csv [--reach-km KM]
"""

import argparse
import csv
import json
import pathlib
import tomllib

import numpy as np
from pyproj import Transformer

M3_DAY = 1e6 / 365.25
NO_UNIT = 4294967295


def rows_of(path: pathlib.Path) -> list[dict[str, str]]:
    with open(path, encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(line for line in handle if not line.startswith("#")))


def weight_at(text: str, year: int) -> float:
    """Value of `year:value;year:value` at a year: linear between the pairs, the first and last value hold outside them."""
    pairs = [tuple(map(float, p.split(":"))) for p in text.split(";")]
    return float(np.interp(year, [p[0] for p in pairs], [p[1] for p in pairs]))


def is_open(opened: int, closed: int, year: int) -> bool:
    """`closed` is the last year of work; 0: still open."""
    return opened <= year and (closed == 0 or year <= closed)


def scaled(weights: np.ndarray, volume: np.ndarray) -> np.ndarray:
    """Weights by row and year, scaled so that every year sums to its volume."""
    total = weights.sum(axis=0)
    if (total <= 0.0).any():
        raise SystemExit("a year has a volume and no works that take it")
    return weights * volume / total


def state_of(zone: str) -> str:
    """State of a municipality: the first digit of its five-digit code; the zones abroad are numbered above."""
    return zone[0] if len(zone) == 5 else ""


def spread(target: float, weight: np.ndarray, least: float) -> np.ndarray:
    """`target` over the units by weight; units that would get less than `least` get nothing (at least one unit keeps its part)."""
    part = target * weight / weight.sum()
    while True:
        small = (part > 0.0) & (part < least)
        if not small.any() or (part > 0.0).sum() == 1:
            return part
        part[np.argmin(np.where(part > 0.0, part, np.inf))] = 0.0
        part *= target / part.sum()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("works", "history", "units_dir", "demand", "unit_zones", "out"):
        parser.add_argument(name, type=pathlib.Path)
    parser.add_argument("--reach-km", type=float, default=2.5)
    args = parser.parse_args()
    table = tomllib.loads(args.works.read_text(encoding="utf-8"))
    years = table["national"]["years"]
    history = {r["id"]: r for r in rows_of(args.history)}
    grid = json.loads((args.units_dir / "labels.json").read_text(encoding="utf-8"))
    labels = np.fromfile(args.units_dir / "labels.bin", dtype="<u4").reshape(grid["rows"], grid["cols"])
    upstream = np.array([float(r["upstream_km2"]) for r in rows_of(args.units_dir / "units.csv")])
    to_grid = Transformer.from_crs("EPSG:4326", grid["crs"], always_xy=True)
    x0, dx, _, y0, _, dy = grid["transform"]

    def unit_of(lon: float, lat: float, river: bool) -> int:
        x, y = to_grid.transform(lon, lat)
        col, row = int((x - x0) / dx), int((y - y0) / dy)
        own = int(labels[row, col])
        if not river:
            return own
        reach = int(args.reach_km * 1000.0 / dx)
        near = np.unique(labels[max(row - reach, 0):row + reach + 1, max(col - reach, 0):col + reach + 1])
        near = near[near != NO_UNIT]
        return int(near[np.argmax(upstream[near])])

    out = []
    for key, kind, sector in (("works", "manufacturing", "industry"), ("stations", "cooling", "energy")):
        names, units, shares, weights = [], [], [], []
        for w in table[key]:
            h = history[w["id"]]
            opened, closed = int(h["opened"]), int(w.get("closed", h["closed"] or 0))
            share = float(w.get("river", 1.0))
            names.append(h["name"].replace(",", " "))
            shares.append(share)
            units.append(unit_of(float(h["lon"]), float(h["lat"]), share > 0.0))
            weights.append([weight_at(w["m3"], y) if is_open(opened, closed, y) else 0.0 for y in years])
        if kind == "manufacturing":
            demand = rows_of(args.demand)
            industry = np.array([float(r["industry_public_m3d"]) for r in demand])
            by_state = {state: np.zeros(len(demand)) for state in table["diffuse"]}
            zones = rows_of(args.unit_zones)
            people = np.zeros(len(demand))
            for r in zones:
                people[int(r["unit"])] += float(r["persons"])
            for r in zones:
                u, state = int(r["unit"]), state_of(r["zone"])
                if state in by_state:
                    by_state[state][u] += industry[u] * float(r["persons"]) / max(people[u], 1e-9)
            small = np.zeros(len(demand))
            for name, volume in table["diffuse"].items():
                small += spread(volume * M3_DAY, by_state[name], table["diffuse_rule"]["min_m3_day"]) / M3_DAY
            for u in np.flatnonzero(small):
                names.append("")
                shares.append(0.0)
                units.append(int(u))
                weights.append([small[u]] * len(years))
        volume = np.array(table["national"][kind], dtype=float) * M3_DAY
        for n, u, s, v in zip(names, units, shares, scaled(np.array(weights), volume), strict=True):
            out.append([u, sector, n, f"{s:.3f}", f"{table['consumptive'][kind]:.4f}", *(f"{x:.1f}" for x in v)])
    out.sort(key=lambda r: (r[0], r[1], r[2]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(["unit", "sector", "name", "river_share", "consumptive", *(f"y{y}" for y in years)])
        writer.writerows(out)
    print(f"{args.out}: {len(out)} rows, {len({r[0] for r in out})} units")


if __name__ == "__main__":
    main()
