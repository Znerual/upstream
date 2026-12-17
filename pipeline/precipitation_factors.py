"""Regional water balance: a factor on the precipitation of every unit of a country model, fitted to the gauges.

The precipitation grids miss snow and rain on exposed ridges (and the parameter sets carry the corrections of the
catchments they were calibrated in, which need not hold elsewhere). The long gauge records know the difference: over
decades, precipitation less evapotranspiration is runoff. This step reads the mean flow of the calibration period at every
gauge, observed and simulated, and finds the smooth field of factors that closes the difference (docs/modules/country.md,
1.3).

Method: Gaussian process conditioning. The logarithm `x_u` of the factor of unit `u` has mean zero and covariance

    cov(x_u, x_v) = s_d^2 [same parameter set] + s_r^2 exp(-d_uv / L)

(an error of the set the unit took over, and a regional error of the precipitation grid). Gauge `g` sees

    (Q_obs - Q_sim) / Q_obs = sum over u upstream of  c_u P_u A_u E_u x_u / Q_obs  + noise (standard deviation `s_n`)

with the corrected precipitation `c_u P_u` and the marginal runoff `E_u = dR/dP` of the Budyko curve of Fu (1981) with
omega = 2.6. The conditional mean is the factor field. The model is not linear, so the field is fitted in rounds: the
country model runs with the factors so far and the rest of the difference is fitted again. The four numbers of the
covariance are chosen by leave-one-gauge-out prediction in the calibration period.

Only days of `[precipitation_factors] period` (1963-1992) enter. Gauges with fewer than `min_days` days in it, those of
`exclude` (gauges that a canal, a scheme or the groundwater bypasses) and the days after it stay out: they show what the
factors are worth.

Usage: python -I precipitation_factors.py UNITS_DIR --validation VALIDATION.csv --gauges gauges.csv
       [--previous FACTORS.csv] --donors donors.csv --unit-donors unit_donors.csv --out FACTORS.csv [--exclude ID,...] [--hold-out ID,...]
"""
import argparse
import csv
import json
import pathlib

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
OMEGA = 2.6  # Fu's parameter of the Budyko curve, the usual value for mixed land (Zhang et al. 2004)


def read(path):
    with open(path, newline="") as handle:
        return list(csv.DictReader(handle))


def mean_flow(path: str, first: int, last: int) -> float:
    total, days = 0.0, 0
    with open(ROOT / path, newline="") as handle:
        for r in csv.DictReader(handle):
            if first <= int(r["date"][:4]) <= last and r["q_m3s"] not in ("", "NaN", "nan"):
                total, days = total + float(r["q_m3s"]), days + 1
    return total / max(days, 1)


def marginal_runoff(aridity: np.ndarray) -> np.ndarray:
    """dR/dP of Fu's curve: ET/P = 1 + phi - (1 + phi^w)^(1/w), so dR/dP = (1 + phi^w)^(1/w - 1)."""
    return (1.0 + aridity ** OMEGA) ** (1.0 / OMEGA - 1.0)


class Network:
    def __init__(self, folder: pathlib.Path):
        rows = read(folder / "units.csv")
        self.n = len(rows)
        self.downstream = np.array([int(r["downstream"]) for r in rows])
        self.area = np.array([float(r["area_km2"]) for r in rows])
        self.cell = json.loads((folder / "labels.json").read_text())["transform"][1] / 1000.0
        centre = {int(r["unit"]): (float(r["centroid_row"]), float(r["centroid_col"])) for r in read(folder / "country.csv")}
        self.xy = np.array([centre[u] for u in range(self.n)]) * self.cell
        self.children = [[] for _ in range(self.n)]
        for u, d in enumerate(self.downstream):
            if d >= 0:
                self.children[d].append(u)

    def upstream(self, unit: int) -> list:
        found = [unit]
        for u in found:
            found.extend(self.children[u])
        return found


def covariance(net: Network, sets: np.ndarray, s_set: float, s_region: float, length_km: float) -> np.ndarray:
    d = np.sqrt(((net.xy[:, None, :] - net.xy[None, :, :]) ** 2).sum(axis=2))
    return s_set ** 2 * (sets[:, None] == sets[None, :]) + s_region ** 2 * np.exp(-d / length_km)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("--validation", type=pathlib.Path, required=True, help="validation.csv of the run with --previous")
    parser.add_argument("--gauges", type=pathlib.Path, required=True, help="gauges.csv (the observed series)")
    parser.add_argument("--previous", type=pathlib.Path, help="factors of that run (none: 1 everywhere)")
    parser.add_argument("--donors", type=pathlib.Path, required=True)
    parser.add_argument("--unit-donors", type=pathlib.Path, required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--period", default="1963_1992")
    parser.add_argument("--min-days", type=int, default=3650)
    parser.add_argument("--exclude", default="")
    parser.add_argument("--hold-out", default="", help="further gauges left out (cross-validation)")
    parser.add_argument("--limits", default="0.7,1.45")
    parser.add_argument("--covariance", help="s_set,s_region,length_km,s_noise (default: chosen by leave-one-out)")
    args = parser.parse_args()

    net = Network(args.units)
    donors = {}
    unit_rows = sorted(read(args.unit_donors), key=lambda r: int(r["unit"]))
    names = sorted({r["donor"] for r in unit_rows})
    for r in read(args.donors):
        if r["name"] not in names:
            continue
        values = {}
        path = pathlib.Path(r["params"])
        path = path if path.is_absolute() else ROOT / path
        for line in path.read_text().splitlines():
            name, _, value = line.partition("=")
            if value:
                values[name.strip()] = float(value)
        donors[r["name"]] = values
    sets = np.array([names.index(r["donor"]) for r in unit_rows])
    previous = np.zeros(net.n)
    if args.previous:
        for r in read(args.previous):
            previous[int(r["unit"])] = np.log(float(r["factor"]))
    # Corrected precipitation: the mean of the rain and the snow correction weighted by a snow share that grows with
    # elevation (0.1 below 500 m to 0.5 at 2,000 m; only the sensitivity depends on it, the rounds close the balance).
    elevation = np.array([float(r["elevation_m"]) for r in unit_rows])
    snow = np.clip(0.1 + (elevation - 500.0) / 1500.0 * 0.4, 0.1, 0.5)
    correction = np.array([(1 - s) * donors[r["donor"]].get("rain_correction", 1.0) + s * donors[r["donor"]]["snow_correction"]
                           for r, s in zip(unit_rows, snow)]) * np.exp(previous)
    precipitation = np.array([float(r["precipitation_mm"]) for r in unit_rows])
    gain = correction * precipitation * net.area * marginal_runoff(
        np.array([float(r["aridity"]) for r in unit_rows]) / correction) / 31557.6  # m3/s per unit of x

    out_ids = {g for g in (args.exclude + "," + args.hold_out).split(",") if g}
    series = {r["hzb"]: r["series"] for r in read(args.gauges)}
    first, last = (int(v) for v in args.period.split("_"))
    rows, y, ids = [], [], []
    for r in read(args.validation):
        if r["hzb"] in out_ids or int(r[f"days_{args.period}"]) < args.min_days:
            continue
        observed = mean_flow(series[r["hzb"]], first, last)
        flow = observed * float(r["unit_area_km2"]) / float(r["area_km2"])
        simulated = observed * float(r[f"beta_{args.period}"])
        a = np.zeros(net.n)
        up = net.upstream(int(r["unit"]))
        a[up] = gain[up] / flow
        rows.append(a)
        y.append((flow - simulated) / flow + float(a @ previous))
        ids.append(r["hzb"])
    a, y = np.array(rows), np.array(y)

    def leave_one_out(k: np.ndarray, noise: float) -> float:
        inverse = np.linalg.inv(a @ k @ a.T + noise ** 2 * np.eye(len(y)))
        miss = (inverse @ y) / np.diag(inverse)
        return float(np.mean(np.abs(miss)))

    if args.covariance:
        best = tuple(float(v) for v in args.covariance.split(","))
    else:
        trials = {}
        for s_set in (0.0, 0.05, 0.1, 0.15):
            for s_region in (0.05, 0.1, 0.15, 0.2):
                for length in (15.0, 30.0, 60.0, 120.0):
                    k = covariance(net, sets, s_set, s_region, length)
                    for noise in (0.03, 0.06, 0.1):
                        trials[(s_set, s_region, length, noise)] = leave_one_out(k, noise)
        best = min(trials, key=trials.get)
        print(f"leave-one-out error of the mean flow: {trials[best]:.4f} with set {best[0]}, region {best[1]}, length "
              f"{best[2]} km, noise {best[3]}; without factors {np.mean(np.abs(y)):.4f}")
    k = covariance(net, sets, *best[:3])
    x = k @ a.T @ np.linalg.solve(a @ k @ a.T + best[3] ** 2 * np.eye(len(y)), y)
    low, high = (np.log(float(v)) for v in args.limits.split(","))
    x = np.clip(x, low, high)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["unit", "factor"])
        writer.writerows([u, f"{np.exp(v):.4f}"] for u, v in enumerate(x))
    (args.out.with_suffix(".json")).write_text(json.dumps({
        "gauges": len(y), "period": args.period, "covariance": dict(zip(("set", "region", "length_km", "noise"), best)),
        "at_limit": int(np.sum((x <= low + 1e-9) | (x >= high - 1e-9)))}, indent=1) + "\n")
    q = np.exp(np.quantile(x, [0.05, 0.25, 0.5, 0.75, 0.95]))
    print(f"{len(y)} gauges; mean |rest| of the fit {np.mean(np.abs(y - a @ x)):.4f}; factor quantiles "
          f"{', '.join(f'{v:.3f}' for v in q)}; {np.sum((x <= low + 1e-9) | (x >= high - 1e-9))} units at a limit")
    for s, name in enumerate(names):
        m = sets == s
        print(f"  {name}: {m.sum()} units, mean factor {np.exp(np.average(x[m], weights=net.area[m])):.3f}, with the set's "
              f"corrections {np.average((correction * np.exp(x - previous))[m], weights=net.area[m]):.3f}")


if __name__ == "__main__":
    main()
