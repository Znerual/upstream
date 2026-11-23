"""Compare modelled glacier mass balance with an observed annual series (validation only).

Reads the per-unit year-end balances of `upstream-cli basin --glacier-series FILE` (FILE.balance.csv),
the band table of the same unit set and an observed series (`pipeline/pangaea_balance.py`). The
modelled balance of one glacier is the mean over the units that contain it, weighted by the area
of that outline's bands in each unit (a unit's balance is the mean over all ice in the unit, so
use the finest unit set, where an outline shares few units with others). Prints mean balance,
bias, RMSE and correlation over the requested periods and the cumulative balance.

Usage: uv run --project pipeline python -I pipeline/glacier_balance_check.py BALANCE_CSV BANDS_CSV OBS_CSV
       --glacier RGI_ID [--period 1964-1992 --period 1993-2011 ...] [--skip-first 1]
"""

import argparse
import collections
import csv
import math
import pathlib


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("balance", type=pathlib.Path)
    parser.add_argument("bands", type=pathlib.Path)
    parser.add_argument("observed", type=pathlib.Path)
    parser.add_argument("--glacier", required=True, help="outline id as in the band table")
    parser.add_argument("--period", action="append", default=[])
    args = parser.parse_args()

    weight = collections.defaultdict(float)
    for row in csv.DictReader(args.bands.open()):
        if row["glacier"] == args.glacier:
            weight[int(row["unit"])] += float(row["area_km2"])
    if not weight:
        raise SystemExit(f"outline {args.glacier} not in {args.bands}")
    by_year: dict[int, list[tuple[float, float]]] = collections.defaultdict(list)
    for row in csv.DictReader(args.balance.open()):
        unit = int(row["unit"])
        if unit in weight:
            date = row["date"]
            year = int(date[:4]) - (1 if int(date[5:7]) < 7 else 0)
            by_year[year].append((weight[unit], float(row["specific_balance_mm"])))
    model = {y: sum(w * b for w, b in v) / sum(w for w, _ in v) for y, v in by_year.items()}
    obs = {int(r["hydro_year_end"]): float(r["balance_mm"]) for r in csv.DictReader(args.observed.open())}
    print(f"{args.glacier}: {len(weight)} units, {sum(weight.values()):.2f} km2 of bands in the catchment")
    for period in args.period or ["0-9999"]:
        a, b = (int(v) for v in period.split("-"))
        years = [y for y in sorted(obs) if a <= y <= b and y in model]
        if len(years) < 3:
            continue
        m = [model[y] for y in years]
        o = [obs[y] for y in years]
        mm, mo = sum(m) / len(m), sum(o) / len(o)
        rmse = math.sqrt(sum((x - y) ** 2 for x, y in zip(m, o)) / len(m))
        sm = math.sqrt(sum((x - mm) ** 2 for x in m)) or 1e-9
        so = math.sqrt(sum((y - mo) ** 2 for y in o)) or 1e-9
        r = sum((x - mm) * (y - mo) for x, y in zip(m, o)) / (sm * so)
        print(f"  {a}-{b} ({len(years)} years): modelled {mm:.0f}, observed {mo:.0f} mm w.e./yr, "
              f"bias {mm - mo:+.0f}, RMSE {rmse:.0f}, r {r:.2f}, cumulative modelled {sum(m) / 1000:.1f} / observed {sum(o) / 1000:.1f} m w.e.")


if __name__ == "__main__":
    main()
