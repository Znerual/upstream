"""Parameter set of every unit of a country model, chosen by floods and low flows as well as by the KGE.

The choice of `parameter_sets.py` (every set runs over the whole country, each gauge scores each set, a unit takes the best set
of the gauges around it) with another score and more gauges (docs/research/flood-peaks.md, sections 18 and 19):

    S = sum(w_i m_i) / sum(w_i)    over
      kge       modified KGE of the daily flow (Gupta et al. 2009 form)
      log       KGE of the logarithms
      maximum   1 - |ln(mean annual maximum, simulated / observed)|
      floods    hits / (recorded + false alarms) of the floods above each side's own ten-year flood
      low_flow  1 - (|ln Q95 ratio| + |ln Q95 ratio, June to September|) / 2

over 1963 to 1992 alone. The ten-year floods come from a GEV with L-moments and one shape for all gauges (Hosking and Wallis
1997). The table GAUGES names the gauges and where they lie; a gauge inside a unit takes the units that drain through it and
its share of what its own unit adds.

Usage: python -I flood_sets.py measure UNITS_DIR --gauges CSV --discharge DIR --days dates.txt --outflow F32 --out NPY
       python -I flood_sets.py choose UNITS_DIR --gauges CSV --runs DIR --sets NAME,... --similar unit_donors.csv
              --weights kge=2,log=0,maximum=1,floods=3,low_flow=4 [--exclude ID,...] --out CSV
  DISCHARGE  folder with the daily means of eHYD (Q-Tagesmittel-<id>.csv)
  RUNS       one folder per set with the measures.npy of its run
"""
import argparse
import csv
import math
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from parameter_sets import ELEVATION_M, KARST, LENGTH_KM, OWN, OWN_AREA_KM2, PRIOR
from precipitation_factors import Network, read

FIRST, LAST, MIN_DAYS = 1963, 1992, 3650
RECORD_YEARS = range(1961, 2024)
RETURN_YEARS = 10
MEASURES = ("kge", "log", "maximum", "hits", "recorded", "false", "low", "low_summer")


def daily_means(path: pathlib.Path, first: np.datetime64, days: int) -> np.ndarray:
    """Daily means of an eHYD file, NaN in gaps."""
    out, data = np.full(days, np.nan), False
    for line in path.read_text(encoding="latin-1").splitlines():
        if not data:
            data = line.startswith("Werte")
            continue
        part = line.split(";")
        try:
            text, value = part[0].strip(), float(part[1].replace(",", "."))
            day = int((np.datetime64(f"{text[6:10]}-{text[3:5]}-{text[:2]}") - first).astype(int))
        except (ValueError, IndexError):
            continue  # a gap or an empty line
        if 0 <= day < days:
            out[day] = value if np.isnan(out[day]) else max(out[day], value)
    return out


def l_moments(x: np.ndarray) -> tuple:
    """Mean, L-scale and L-skewness."""
    x = np.sort(x)
    n, j = len(x), np.arange(len(x))
    b0, b1, b2 = x.mean(), (j * x).sum() / (n * (n - 1)), (j * (j - 1) * x).sum() / (n * (n - 1) * (n - 2))
    return b0, 2 * b1 - b0, (6 * b2 - 6 * b1 + b0) / (2 * b1 - b0)


def ten_year_floods(flow: np.ndarray, years: list, year: np.ndarray) -> list:
    """Ten-year flood of every row from its annual maxima, with one GEV shape for all."""
    moments = [l_moments(np.array([np.nanmax(q[year == y]) for y in own])) for q, own in zip(flow, years)]
    c = 2 / (3 + np.mean([m[2] for m in moments])) - math.log(2) / math.log(3)
    k = 7.859 * c + 2.9554 * c * c
    out = []
    for mean, scale, _ in moments:
        g = math.gamma(1 + k)
        s = scale * k / ((1 - 2 ** -k) * g)
        out.append(mean - s * (1 - g) / k + s / k * (1 - (-np.log(1 - 1 / RETURN_YEARS)) ** k))
    return out


def events(q: np.ndarray, threshold: float, gap: int = 7) -> list:
    """Days of the independent peaks above the threshold."""
    above = np.nonzero(np.nan_to_num(q) > threshold)[0]
    if not len(above):
        return []
    return [int(c[np.argmax(q[c])]) for c in np.split(above, np.nonzero(np.diff(above) > gap)[0] + 1)]


def kge(s: np.ndarray, o: np.ndarray) -> float:
    r = np.corrcoef(s, o)[0, 1]
    return 1 - np.sqrt((r - 1) ** 2 + (s.std() / o.std() - 1) ** 2 + (s.mean() / o.mean() - 1) ** 2)


def mean_maximum(q: np.ndarray, year: np.ndarray) -> float:
    return np.mean([q[year == y].max() for y in np.unique(year)])


def low_error(s: np.ndarray, o: np.ndarray, small: float) -> float:
    return abs(np.log((np.quantile(s, 0.05) + small) / (np.quantile(o, 0.05) + small)))


def flow_at(gauge: dict, outflow: np.ndarray, net: Network) -> np.ndarray:
    """Simulated flow at a gauge from the outflow of the units (days x units)."""
    unit = int(gauge["unit"])
    own = outflow[:, unit].astype(float)
    if gauge["through"] == "all":
        return own
    through = [int(u) for u in gauge["through"].split(";") if u]
    children = net.children[unit]
    added = own - (outflow[:, children].astype(float).sum(1) if children else 0)
    share = max(float(gauge["grid_km2"]) - float(gauge["through_km2"]), 0) / net.area[unit]
    return np.maximum((outflow[:, through].astype(float).sum(1) if through else 0) + added * share, 0)


def measure(net: Network, gauges: list, observed: np.ndarray, outflow: np.ndarray, day: np.ndarray) -> np.ndarray:
    """Gauges x MEASURES of one run; NaN for a gauge with less than ten years."""
    year, month = day.astype("datetime64[Y]").astype(int) + 1970, day.astype("datetime64[M]").astype(int) % 12 + 1
    simulated = np.array([flow_at(g, outflow, net) for g in gauges]).astype("f4").astype(float)
    years = [[y for y in RECORD_YEARS if np.isfinite(q[year == y]).mean() >= 0.9] for q in observed]
    limit_o, limit_s = ten_year_floods(observed, years, year), ten_year_floods(simulated, years, year)
    fit, summer = (year >= FIRST) & (year <= LAST), (month >= 6) & (month <= 9)
    out = np.full((len(gauges), len(MEASURES)), np.nan)
    for i, gauge in enumerate(gauges):
        known = fit & np.isfinite(observed[i])
        if known.sum() < MIN_DAYS:
            continue
        good = np.isin(year, years[i]) & np.isfinite(observed[i])
        o, s = np.where(good, observed[i], np.nan), np.where(good, simulated[i], np.nan)
        recorded = [d for d in events(o, limit_o[i]) if fit[d]]
        alarms = [d for d in events(s, limit_s[i]) if fit[d]]
        hits = sum(np.nanmax(s[max(0, d - 3):d + 4]) > limit_s[i] for d in recorded)
        false = sum(not np.nanmax(o[max(0, d - 3):d + 4]) > limit_o[i] for d in alarms)
        o, s, y, j = observed[i][known], simulated[i][known], year[known], summer[known]
        small = 2e-5 * float(gauge["area_km2"])  # 0.02 l/s/km2

        out[i] = (kge(s, o), kge(np.log(s + small), np.log(o + small)), mean_maximum(s, y) / mean_maximum(o, y),
                  hits, len(recorded), false, low_error(s, o, small), low_error(s[j], o[j], small))
    return out


def score(m: np.ndarray, weights: dict) -> float:
    k, log, peak, hits, recorded, false, low, summer = m
    if not np.isfinite(k):
        return np.nan
    p = 1 - abs(np.log(np.clip(peak, 0.05, 20)))
    total = weights["kge"] * max(k, -1) + weights["log"] * max(log, -1) + weights["maximum"] * max(p, -1)
    weight = weights["kge"] + weights["log"] + weights["maximum"]
    if weights["floods"] and recorded + false > 0:
        total, weight = total + weights["floods"] * hits / (recorded + false), weight + weights["floods"]
    if weights["low_flow"]:
        total, weight = total + weights["low_flow"] * max(1 - (low + summer) / 2, -1), weight + weights["low_flow"]
    return float(np.clip(total / weight, -0.5, 1))


def gauge_units(gauge: dict, net: Network) -> np.ndarray:
    unit = int(gauge["unit"])
    if gauge["through"] == "all":
        return np.array(sorted(net.upstream(unit)))
    found = {unit}
    for u in gauge["through"].split(";"):
        found.update(net.upstream(int(u)) if u else [])
    return np.array(sorted(found))


def choose(net: Network, gauges: list, measures: np.ndarray, sets: list, similar: list, weights: dict, base_of) -> list:
    """Set of every unit. `measures`: sets x gauges x MEASURES; `base_of(set)`: the set of the similarity it comes from."""
    attribute = [np.array([float(r[k]) for r in similar]) for k in ("elevation_m", "karst_share")]
    weight, value = [], []
    for i, gauge in enumerate(gauges):
        if not np.isfinite(measures[0, i, 0]):
            continue
        up = gauge_units(gauge, net)
        area = net.area[up]
        d = [np.abs(v - np.average(v[up], axis=0, weights=area)) for v in (net.xy, *attribute)]
        w = np.exp(-np.sqrt((d[0] ** 2).sum(1)) / LENGTH_KM - d[1] / ELEVATION_M - d[2] / KARST)
        w[up] = OWN * np.maximum(w[up], np.exp(-area.sum() / OWN_AREA_KM2))
        weight.append(w / np.sqrt(max(area.sum(), 100) / 100))
        s = np.array([score(m, weights) for m in measures[:, i]])
        value.append(s - s.mean())
    weight, value = np.array(weight), np.array(value)
    total = weight.sum(0)
    field = weight.T @ value
    field /= total.clip(1e-12)[:, None]
    field *= (total / (total + 0.05))[:, None]
    for u, row in enumerate(similar):
        for k, name in enumerate(sets):
            if base_of(name) == row["donor"]:
                field[u, k] += PRIOR
    return [sets[k] for k in field.argmax(1)]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    steps = parser.add_subparsers(dest="step", required=True)
    for step in ("measure", "choose"):
        p = steps.add_parser(step)
        p.add_argument("units", type=pathlib.Path)
        p.add_argument("--gauges", type=pathlib.Path, required=True)
        p.add_argument("--out", type=pathlib.Path, required=True)
        if step == "measure":
            p.add_argument("--discharge", type=pathlib.Path, required=True)
            p.add_argument("--days", type=pathlib.Path, required=True)
            p.add_argument("--outflow", type=pathlib.Path, required=True)
        else:
            p.add_argument("--runs", type=pathlib.Path, required=True)
            p.add_argument("--sets", required=True)
            p.add_argument("--similar", type=pathlib.Path, required=True)
            p.add_argument("--weights", required=True)
            p.add_argument("--exclude", default="")
    args = parser.parse_args()
    net = Network(args.units)
    gauges = read(args.gauges)
    if args.step == "measure":
        day = np.array(args.days.read_text().split(), "datetime64[D]")
        observed = np.array([daily_means(args.discharge / f"Q-Tagesmittel-{g['hzb']}.csv", day[0], len(day)) for g in gauges])
        outflow = np.fromfile(args.outflow, "<f4").reshape(len(day), net.n)
        np.save(args.out, measure(net, gauges, observed.astype("f4").astype(float), outflow, day))
        return
    left_out = set(args.exclude.split(","))
    keep = [i for i, g in enumerate(gauges) if g["hzb"] not in left_out]
    sets = args.sets.split(",")
    measures = np.array([np.load(args.runs / s / "measures.npy")[keep] for s in sets])
    weights = {k: float(v) for k, _, v in (w.partition("=") for w in args.weights.split(","))}
    chosen = choose(net, [gauges[i] for i in keep], measures, sets, sorted(read(args.similar), key=lambda r: int(r["unit"])),
                    weights, lambda name: name.split("+")[0])
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["unit", "donor"])
        writer.writerows(enumerate(chosen))
    print(f"{len(keep)} gauges, {len(sets)} sets, {len(set(chosen))} of them chosen")


if __name__ == "__main__":
    main()
