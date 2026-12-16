"""Nitrate of the provincial river monitoring of Upper Austria on a unit network, for the validation of small streams.

Format conversion and spatial join only. Input: "Amtliches Immissionsmessnetz" (Land Oberoesterreich, data.gv.at, CC BY
4.0; data/raw/ooe-chemistry/SOURCE.txt), one point per station and year (2023-2025) with the catchment EZG (km2) and the
nitrate-nitrogen NO3_N_MG_L (mg N/L) that is judged against the guide value of the QZV Oekologie OG, a 90th percentile
of the year. The layer does not state the statistic. At the stations it shares with the Nitrate Directive report
(`pipeline/quality_obs_nitrate_at.py`, means 2015-2019) the value is about 1.1 times the mean; `--to-mean` divides by it.

The stations are placed by their published catchment (`pipeline/quality_obs_snap.py`); those whose catchment the grid
misses by more than 30 % are dropped.

Writes OUT.csv: code, name, river, unit, upstream_km2, samples (years), no3_mean_mg_l (mg nitrate per litre).

Usage: uv run --project pipeline python -I pipeline/quality_obs_nitrate_ooe.py STATIONS_SHP UNITS_DIR OUT.csv
       [--to-mean 1.1] [--radius 3]
"""

import argparse
import csv
import pathlib
import sys

import geopandas as gpd
import pandas as pd

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import quality_obs_snap  # noqa: E402

# Mass of nitrate per mass of its nitrogen.
NITRATE_PER_N = 62.0 / 14.0


def number(column: pd.Series) -> pd.Series:
    return pd.to_numeric(column.astype(str).str.replace(",", "."), errors="coerce")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("stations", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--to-mean", type=float, default=1.1)
    parser.add_argument("--radius", type=int, default=3)
    args = parser.parse_args()
    network = quality_obs_snap.Network(args.units)
    points = gpd.read_file(args.stations).to_crs(network.crs)
    points["n"], points["km2"] = number(points["NO3_N_MG_L"]), number(points["EZG"])
    points = points[points.n.notna() & points.km2.gt(0)]
    rows = []
    for code, years in points.groupby("MESSSTELLE"):
        first = years.iloc[0]
        found = network.place(first.geometry.x, first.geometry.y, first.km2, args.radius)
        if found is None:
            continue
        rows.append([code, str(first["Messstel_1"]).replace(",", " "), str(first["GEWAESSERN"]).replace(",", " "), found[0],
                     f"{found[1]:.1f}", len(years), f"{years.n.mean() * NITRATE_PER_N / args.to_mean:.2f}"])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["code", "name", "river", "unit", "upstream_km2", "samples", "no3_mean_mg_l"])
        writer.writerows(rows)
    print(f"{points.MESSSTELLE.nunique()} stations with nitrate and catchment, {len(rows)} placed on the units")


if __name__ == "__main__":
    main()
