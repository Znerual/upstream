"""Parameter set of every unit of a country model, chosen by the gauges around it.

The similarity of climate and elevation (`upstream-cli country regionalise`) gives a unit the set of the catchment it looks
like. The gauges know more: the whole country is run once with every set on all units, and each gauge then says how well each
set describes its catchment. A unit takes the set with the highest weighted mean score of the gauges around it
(docs/modules/country.md, 1.3).

Score of set `k` at gauge `g`, over the calibration period only:

    S = (2 KGE' + KGE_log + P) / 4
    KGE' = 1 - sqrt((1 - r)^2 + (1 - alpha / beta)^2 + (1 - beta)^2)
    P = 1 - |ln(peak)|

with the modified KGE (Kling et al. 2012), the KGE of the logarithms, and `peak`, the median ratio of the annual maxima of the
daily flow. Without `P` the choice damps the rivers: a smooth flow scores well as long as the timing of the rain is
uncertain, and the annual maxima fall to three quarters of the observed (docs/modules/country.md, 1.3). With little weight on the
mean flow, left to the factors, sets with a third too much water win in the dry east and fail in other years. Weight of gauge
`g` for unit `u`:

    v = exp(-d / L) exp(-|dz| / H) exp(-|dk| / K),    v = OWN max(v, exp(-A / A0))  if u drains to g
    w = v / sqrt(A / 100 km2)

with the distance `d` of the unit from the centre of the gauge's catchment, the differences of mean elevation `z` and karst
share `k`, and the catchment's area `A`. A gauge on a small river speaks for the whole of its catchment; a gauge on a large one
only for the land near its centre (with the full weight on all units above them, the large gauges decide the sets of unmeasured
valleys, and those get worse than by similarity). `L`, `A0` and the weights of `S` were chosen by sets from 1963-1977 scored in 1978-1992, at the
gauges themselves and at gauges left out. The set by similarity keeps a small advantage (`PRIOR`).

Usage: python -I parameter_sets.py UNITS_DIR --runs DIR --gauges gauges.csv --similar unit_donors.csv --out CSV
       [--places validation.csv] [--exclude ID,...] [--hold-out ID,...]
DIR holds one folder per set with the validation.csv of its run.
"""
import argparse
import csv
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from precipitation_factors import Network, read

LENGTH_KM, ELEVATION_M, KARST = 40.0, 600.0, 0.25
OWN, OWN_AREA_KM2 = 4.0, 500.0
PRIOR = 0.02


def number(text: str) -> float:
    return float(text) if text not in ("", "NaN") else float("nan")


def score(r: dict, period: str) -> float:
    beta = number(r[f"beta_{period}"])
    if not beta > 0.01:  # the set dries the river out
        return -0.5
    kge = 1 - np.sqrt((1 - number(r[f"r_{period}"])) ** 2 + (1 - number(r[f"alpha_{period}"]) / beta) ** 2
                      + (1 - beta) ** 2)
    log_kge, peak = number(r[f"logkge_{period}"]), number(r[f"peak_{period}"])
    p = 1 - abs(np.log(np.clip(peak, 0.05, 20.0))) if np.isfinite(peak) else kge
    return float(np.clip((2 * max(kge, -1.0) + max(log_kge, -1.0) + max(p, -1.0)) / 4, -0.5, 1.0))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("--runs", type=pathlib.Path, required=True)
    parser.add_argument("--similar", type=pathlib.Path, required=True, help="unit_donors.csv by similarity (with attributes)")
    parser.add_argument("--places", type=pathlib.Path, help="validation.csv of a run on this network, for the units of "
                        "the gauges, when the runs are those of another network")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--period", default="1963_1992")
    parser.add_argument("--min-days", type=int, default=3650)
    parser.add_argument("--exclude", default="")
    parser.add_argument("--hold-out", default="")
    args = parser.parse_args()

    net = Network(args.units)
    left_out = {g for g in (args.exclude + "," + args.hold_out).split(",") if g}
    runs = {p.parent.name: {r["hzb"]: r for r in read(p)} for p in sorted(args.runs.glob("*/validation.csv"))}
    names = list(runs)
    units = sorted(read(args.similar), key=lambda r: int(r["unit"]))
    similar = [r["donor"] for r in units]
    attribute = {k: np.array([float(r[k]) for r in units]) for k in ("elevation_m", "karst_share")}
    places = {r["hzb"]: r["unit"] for r in read(args.places)} if args.places else {}
    total, gauges = np.zeros((net.n, len(names))), 0
    for hzb, row in runs[names[0]].items():
        if hzb in left_out or int(row[f"days_{args.period}"]) < args.min_days:
            continue
        if args.places and hzb not in places:
            continue
        up = np.array(net.upstream(int(places.get(hzb, row["unit"]))))
        area = net.area[up]
        mean = lambda v: np.average(v[up], axis=0, weights=area)
        d = np.sqrt(((net.xy - mean(net.xy)) ** 2).sum(axis=1))
        w = (np.exp(-d / LENGTH_KM) * np.exp(-np.abs(attribute["elevation_m"] - mean(attribute["elevation_m"])) / ELEVATION_M)
             * np.exp(-np.abs(attribute["karst_share"] - mean(attribute["karst_share"])) / KARST))
        w[up] = OWN * np.maximum(w[up], np.exp(-area.sum() / OWN_AREA_KM2))
        w /= np.sqrt(max(area.sum(), 100.0) / 100.0)
        s = np.array([score(runs[k][hzb], args.period) for k in names])
        total += w[:, None] * (s - s.mean())[None, :]
        gauges += 1
        if gauges == 1:
            weight = np.zeros(net.n)
        weight += w
    value = total / np.maximum(weight, 1e-12)[:, None]
    # Far from every gauge the evidence fades and the choice by similarity stays.
    value *= (weight / (weight + 0.05))[:, None]
    for u, name in enumerate(similar):
        if name in names:
            value[u, names.index(name)] += PRIOR
    chosen = [names[k] for k in value.argmax(axis=1)]
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["unit", "donor"])
        writer.writerows(enumerate(chosen))
    changed = sum(a != b for a, b in zip(chosen, similar))
    print(f"{gauges} gauges, {len(names)} sets; {changed} of {net.n} units change their set")
    for name in sorted(set(chosen)):
        m = np.array([c == name for c in chosen])
        print(f"  {name}: {m.sum()} units, {net.area[m].sum():.0f} km2")


if __name__ == "__main__":
    main()
