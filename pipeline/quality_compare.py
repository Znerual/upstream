"""Compares simulated river nitrate with the monitoring stations, by the size of the stream (validation only).

SIM.csv is the table of `upstream-godot --example river_quality` (n_end_mg_l, mg N/L), the observations the tables of
pipeline/quality_obs_nitrate_at.py and pipeline/quality_obs_nitrate_ooe.py (unit, upstream_km2, no3_mean_mg_l in mg
nitrate per litre). A unit holds one simulated river: a station counts where its catchment is within `--tolerance` of the
catchment at the outlet of its unit, else it stands on a side stream that the unit does not resolve and is listed
apart. The stations are split into two halves by a hash of their river name, so that a river stays in one half: changes
are decided on half 0, half 1 reports.

Prints per half and size class: number, medians, median ratio simulated/observed, mean absolute logarithm of the ratio,
share within a factor of two and Spearman's rank correlation.

Usage: uv run --project pipeline python -I pipeline/quality_compare.py SIM.csv OBS.csv [OBS.csv ...]
       [--tolerance 0.5] [--out PAIRS.csv]
"""

import argparse
import pathlib
import zlib

import numpy as np
import pandas as pd

NITRATE_PER_N = 62.0 / 14.0
SIZES = [(0.0, 50.0), (50.0, 150.0), (150.0, 1000.0), (1000.0, np.inf)]


def scores(pairs: pd.DataFrame) -> str:
    if len(pairs) < 3:
        return f"{len(pairs):4d}"
    log = np.log(pairs.sim / pairs.obs)
    rank = pairs.sim.rank().corr(pairs.obs.rank())
    return (f"{len(pairs):4d} {pairs.obs.median():6.2f} {pairs.sim.median():6.2f} {np.exp(log.median()):6.2f} "
            f"{log.abs().mean():6.2f} {(log.abs() <= np.log(2.0)).mean():6.2f} {rank:6.2f}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("simulated", type=pathlib.Path)
    parser.add_argument("observed", type=pathlib.Path, nargs="+")
    parser.add_argument("--tolerance", type=float, default=0.5)
    parser.add_argument("--out", type=pathlib.Path)
    args = parser.parse_args()
    simulated = pd.read_csv(args.simulated).set_index("unit")
    tables = []
    for path in args.observed:
        table = pd.read_csv(path)
        table["source"] = path.stem
        tables.append(table)
    pairs = pd.concat(tables, ignore_index=True)
    pairs["obs"] = pairs.no3_mean_mg_l / NITRATE_PER_N
    pairs["sim"] = pairs.unit.map(simulated.n_end_mg_l).clip(lower=1e-3)
    pairs["unit_km2"] = pairs.unit.map(simulated.upstream_km2)
    pairs["half"] = [zlib.crc32(str(r).strip().lower().encode()) & 1 for r in pairs.river.fillna(pairs.name)]
    pairs = pairs[pairs.obs > 0].copy()
    pairs["resolved"] = (pairs.upstream_km2 / pairs.unit_km2 - 1.0).abs() <= args.tolerance
    print("mg N/L                        number    obs    sim  ratio  |log|  in x2   rank")
    for name, rows in (("half 0", pairs.half == 0), ("half 1", pairs.half == 1), ("all", pairs.half >= 0)):
        print(f"{name + ', resolved rivers':30s}{scores(pairs[rows & pairs.resolved])}")
        for low, high in SIZES:
            inside = rows & pairs.resolved & (pairs.upstream_km2 >= low) & (pairs.upstream_km2 < high)
            print(f"{f'  {low:.0f} to {high:.0f} km2':30s}{scores(pairs[inside])}")
        print(f"{name + ', side streams':30s}{scores(pairs[rows & ~pairs.resolved])}")
    if args.out:
        pairs.to_csv(args.out, index=False)


if __name__ == "__main__":
    main()
