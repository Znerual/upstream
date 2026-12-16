"""Response of the modelled glaciers to warming against the records (validation only, offline).

Reads the year ends of `upstream-cli country glaciers --history-out` (or `--variants`) and compares them with the
annual balances of the WGMS Fluctuations of Glaciers database, glacier by glacier:

- the mean balance before and after `--split` (default 1999) and the change between them,
- the sensitivity: slope of the annual balance over the summer temperature (June to August) of the glacier's units,
- the mean absolute error of the annual balance.

A glacier of the database belongs to the outline of the start inventory its point lies in; outlines below 0.5 km2
share a precipitation factor and are left out. The glaciers named with
`--calibration` (outline numbers) are averaged apart from the others, which judge the choice made on them. The area of
all outlines is printed next to the part of the start outlines that is still ice in the later inventories: ice outside
the start outlines is not in the model.

Usage: uv run --project pipeline python -I pipeline/glacier_response.py HISTORY.csv [HISTORY.csv ...]
       --units data/processed/austria/units-50 --glaciers data/processed/austria/glaciers --start 1969
       --bands BANDS.csv --country AT --calibration 2125,2133,5097,5030 [--split 1999] [--detail]

Data: WGMS (2026), doi:10.5904/wgms-fog-2026-02-10, open access with citation.
"""

import argparse
import collections
import csv
import json
import pathlib
import sys
import zipfile

import numpy as np
from pyproj import Transformer

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from glacier_geodetic import CACHE, nearest_outline, table

MIN_YEARS = 15
MIN_AREA_KM2 = 0.5
SUMMER = (6, 7, 8)
TMIN, TMAX, COLUMNS = 1, 2, 6


def history(path: pathlib.Path) -> tuple[dict[str, dict[int, float]], dict[int, float]]:
    """Annual balance (mm) per outline and area (km2) of all outlines, by the year the balance year ends."""
    balance: dict[str, dict[int, float]] = collections.defaultdict(dict)
    area: dict[int, float] = collections.defaultdict(float)
    with path.open() as handle:
        for r in csv.DictReader(handle):
            year = int(r["date"][:4])
            balance[r["outline"]][year] = float(r["specific_balance_mm"])
            area[year] += float(r["area_after_km2"])
    return balance, area


def compare(observed: dict[int, float], modelled: dict[int, float], summer: dict[int, float], split: int) -> dict | None:
    """Statistics of one glacier over the years all three series have; None with fewer than `MIN_YEARS`."""
    years = np.array(sorted(set(observed) & set(modelled) & set(summer)))
    if len(years) < MIN_YEARS:
        return None
    o, m, t = (np.array([s[int(y)] for y in years]) for s in (observed, modelled, summer))
    late = years >= split
    both = late.sum() >= 5 and (~late).sum() >= 5

    def change(x: np.ndarray) -> float:
        return float(x[late].mean() - x[~late].mean()) if both else float("nan")

    return {"years": len(years), "mean": (o.mean(), m.mean()), "change": (change(o), change(m)),
            "sensitivity": (np.polyfit(t, o, 1)[0], np.polyfit(t, m, 1)[0]), "error": np.abs(m - o).mean()}


def summer_temperature(units: pathlib.Path, bands: pathlib.Path, outlines: set[str]) -> dict[str, dict[int, float]]:
    dates = (units / "forcing/dates.txt").read_text().split()
    count = sum(1 for _ in (units / "units.csv").open()) - 1
    forcing = np.memmap(units / "forcing/forcing.bin", "<f4", mode="r").reshape(len(dates), count, COLUMNS)
    year, month = (np.array([int(d[a:b]) for d in dates]) for a, b in ((0, 4), (5, 7)))
    weight: dict[str, dict[int, float]] = collections.defaultdict(lambda: collections.defaultdict(float))
    with bands.open() as handle:
        for r in csv.DictReader(handle):
            if r["glacier"] in outlines:
                weight[r["glacier"]][int(r["unit"])] += float(r["area_km2"])
    summer = np.isin(month, SUMMER)
    result = {}
    for outline, parts in weight.items():
        if sum(parts.values()) < MIN_AREA_KM2:
            continue
        mean = sum(a * (forcing[summer, u, TMIN] + forcing[summer, u, TMAX]) / 2 for u, a in parts.items()) / sum(parts.values())
        result[outline] = {int(y): float(mean[year[summer] == y].mean()) for y in np.unique(year)}
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("history", type=pathlib.Path, nargs="+")
    parser.add_argument("--units", type=pathlib.Path, required=True)
    parser.add_argument("--glaciers", type=pathlib.Path, required=True, help="folder with inventory-<year>/glacier-grid")
    parser.add_argument("--start", type=int, required=True, help="year of the start inventory")
    parser.add_argument("--bands", type=pathlib.Path, required=True)
    parser.add_argument("--country", required=True, help="country code of the WGMS database")
    parser.add_argument("--calibration", default="")
    parser.add_argument("--split", type=int, default=1999)
    parser.add_argument("--detail", action="store_true", help="one line per glacier")
    args = parser.parse_args()

    grids = {int(p.parent.name.split("-")[1]): np.fromfile(p, "<u4")
             for p in sorted(args.glaciers.glob("inventory-[0-9][0-9][0-9][0-9]/glacier-grid.bin"))}
    meta = json.loads((args.glaciers / f"inventory-{args.start}/glacier-grid.json").read_text())
    start = grids.pop(args.start)
    x0, dx, _, y0, _, dy = meta["transform"]
    left = {y: np.count_nonzero((g > 0) & (start > 0)) * abs(dx * dy) / 1e6 for y, g in grids.items() if y > args.start}
    ids = {g["index"]: g["id"] for g in meta["glaciers"]}
    to_grid = Transformer.from_crs("EPSG:4326", meta["crs"], always_xy=True)
    grid = start.reshape(meta["rows"], meta["cols"])
    observed: dict[str, dict[int, float]] = collections.defaultdict(dict)
    with zipfile.ZipFile(CACHE) as archive:
        for r in table(archive, "mass_balance.csv", args.country):
            if r["annual_balance"]:
                observed[r["glacier_id"]][int(r["year"])] = 1000 * float(r["annual_balance"])
        place = {}
        for r in table(archive, "glacier.csv", args.country):
            if r["id"] in observed:
                x, y = to_grid.transform(float(r["longitude"]), float(r["latitude"]))
                index = nearest_outline(grid, int((y - y0) / dy), int((x - x0) / dx), 3)
                if index:
                    place[r["id"]] = (ids[index], r["short_name"])
    calibration = set(args.calibration.split(",")) - {""}
    summer = summer_temperature(args.units, args.bands, {o for o, _ in place.values()})

    print("area inside the start outlines, km2: " + ", ".join(f"{y} {a:.0f}" for y, a in left.items()))
    for path in args.history:
        balance, area = history(path)
        print(f"{path}: area " + ", ".join(f"{y} {area[y]:.0f}" for y in left))
        rows = []
        for key, (outline, name) in place.items():
            if outline in balance and outline in summer and (s := compare(observed[key], balance[outline], summer[outline], args.split)):
                rows.append((outline, name, s))
                if args.detail:
                    print(f"  {outline:>6} {name[:22]:22} {s['years']:3} years, observed/modelled: mean {s['mean'][0]:.0f}/{s['mean'][1]:.0f}, "
                          f"change {s['change'][0]:.0f}/{s['change'][1]:.0f} mm/yr, {s['sensitivity'][0]:.0f}/{s['sensitivity'][1]:.0f} mm/K, "
                          f"error {s['error']:.0f}")
        for label, chosen in (("calibration", [s for o, _, s in rows if o in calibration]), ("other", [s for o, _, s in rows if o not in calibration])):
            if chosen:
                def mean(key: str, k: int, chosen: list = chosen) -> float:
                    return float(np.nanmean([s[key][k] for s in chosen]))

                print(f"  {label:11} {len(chosen)} glaciers, observed/modelled: mean {mean('mean', 0):.0f}/{mean('mean', 1):.0f}, change from "
                      f"{args.split} {mean('change', 0):.0f}/{mean('change', 1):.0f} mm/yr, sensitivity {mean('sensitivity', 0):.0f}/"
                      f"{mean('sensitivity', 1):.0f} mm/K, annual error {np.mean([s['error'] for s in chosen]):.0f} mm")


if __name__ == "__main__":
    main()
