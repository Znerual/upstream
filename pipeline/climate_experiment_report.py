"""Summarises climate experiments of a catchment: annual and seasonal discharge, snow and low flows.

Analysis of simulation output only (no model code): reads `simulated.csv` (date, q_sim_m3s) and
`water.csv` (basin-mean snow store, rain, snowfall, melt, evapotranspiration, runoff in mm) of the
experiment folders written by `upstream-cli basin ... --water-series` and prints changes against
the first (baseline) experiment as a Markdown table. MAM7 is the mean over the years of the annual
minimum of the 7-day mean flow, as in `upstream-cli basin`.

Usage: uv run --project pipeline python -I pipeline/climate_experiment_report.py EXPERIMENT_DIR
         baseline exp1 exp2 ... [--years 1951-2023]
"""

import argparse
import pathlib

import pandas as pd

SEASONS = {"DJF": [12, 1, 2], "MAM": [3, 4, 5], "JJA": [6, 7, 8], "SON": [9, 10, 11]}


def summarise(folder: pathlib.Path, first: int, last: int) -> dict:
    q = pd.read_csv(folder / "simulated.csv", parse_dates=["date"], index_col="date")["q_sim_m3s"]
    w = pd.read_csv(folder / "water.csv", parse_dates=["date"], index_col="date")
    q, w = q[(q.index.year >= first) & (q.index.year <= last)], w[(w.index.year >= first) & (w.index.year <= last)]
    out = {"Q mean (m3/s)": q.mean()}
    for name, months in SEASONS.items():
        out[f"Q {name}"] = q[q.index.month.isin(months)].mean()
    seven = q.rolling(7).mean()
    out["MAM7 (m3/s)"] = seven.groupby(seven.index.year).min().mean()
    out["Q95 low flow (m3/s)"] = q.quantile(0.05)
    out["annual max daily Q (m3/s)"] = q.groupby(q.index.year).max().mean()
    out["snow store, annual max (mm)"] = w["snow"].groupby(w.index.year).max().mean()
    out["snow store, 1 March (mm)"] = w["snow"][(w.index.month == 3) & (w.index.day == 1)].mean()
    out["snow days (store > 1 mm)"] = (w["snow"] > 1.0).groupby(w.index.year).sum().mean()
    out["snowfall (mm/yr)"] = w["snowfall"].sum() / (last - first + 1)
    out["rain + snowfall (mm/yr)"] = (w["rain"].sum() + w["snowfall"].sum()) / (last - first + 1)
    out["evapotranspiration (mm/yr)"] = w["et"].sum() / (last - first + 1)
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("root", type=pathlib.Path)
    parser.add_argument("experiments", nargs="+")
    parser.add_argument("--years", default="1951-2023")
    args = parser.parse_args()
    first, last = (int(v) for v in args.years.split("-"))
    table = pd.DataFrame({e: summarise(args.root / e, first, last) for e in args.experiments})
    base = args.experiments[0]
    print(f"Values over {first}-{last}; changes against `{base}`.\n")
    cols = ["| quantity | " + " | ".join(args.experiments) + " |", "|---|" + "---|" * len(args.experiments)]
    for name, row in table.iterrows():
        cells = [f"{row[base]:.2f}"]
        for e in args.experiments[1:]:
            rel = 100 * (row[e] / row[base] - 1) if row[base] else float("nan")
            cells.append(f"{row[e]:.2f} ({rel:+.1f} %)")
        cols.append(f"| {name} | " + " | ".join(cells) + " |")
    print("\n".join(cols))


if __name__ == "__main__":
    main()
