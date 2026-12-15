"""Weights of the combined pressure index of the ecological status (docs/modules/ecology.md).

A proportional-odds regression (McCullagh 1980, Journal of the Royal Statistical Society B 42, 109-142) of the reported
NGP 2021 class of the river water bodies on the surveyed pressures only: barriers, impounded, residual-flow and
hydropeaking reaches, corridor land use, straightened length and built banks. Every weight is bounded at zero from below:
a pressure never improves the status. Fitted on the training half of the rivers (half 0), weighted by length; the class
limits maximise the linearly weighted kappa of the out-of-fold predictions within that half (five folds by river); the
other half only reports. Neither the reported status of neighbours nor the risk or pressure judgement of the plan is a
predictor.

With `--simulated` (waterbodies-simulated.csv of the country test of upstream-godot, column `elements`), the limits are
set for the class after one-out-all-out with the simulated elements, as the game scores it.

Prints the [combined] table for regions/common/ecology.toml and the scores of both halves.

Usage: uv run --project pipeline python -I pipeline/ecology_pressure_fit.py WATERBODIES_DIR REGIONS_ECOLOGY_TOML
       [--simulated CSV]
"""

import argparse
import pathlib
import tomllib

import numpy as np
import pandas as pd
from scipy.optimize import minimize
from scipy.special import expit, logit

FOLDS = 5
RIDGE = 1.0


def terms(table: pd.DataFrame, barriers: pd.DataFrame, barrier_weight: dict) -> dict:
    """Terms of the index per water body (`Survey::pressures` of sim/upstream-sim/src/ecology/combined.rs)."""
    river = table.river_km.clip(lower=1e-9)
    corridor = table.corridor_km.where(table.corridor_km > 0)
    fish = barriers[barriers.fish_region > 0]
    weighted = (fish.impassable * fish.fish_region.map(lambda c: barrier_weight.get(c, 1.0))).groupby(fish.wb).sum()
    density = table.wb.map(weighted).fillna(0.0) / table.fish_km.where(table.fish_km > 0)
    return {
        "barriers": np.log10(1.0 + density),
        "impounded": table.impounded_km / river,
        "residual_good": table.residual_good_km / river,
        "residual_moderate": (table.residual_moderate_km + table.residual_poor_km) / river,
        "residual_bad": table.residual_bad_km / river,
        "peaking": (table.peaking_good_km + table.peaking_moderate_km + table.peaking_poor_km) / river,
        "urban": table.urban_km / corridor,
        "arable": table.arable_km / corridor,
        "straight": table.straight_km / table.sinuosity_km.where(table.sinuosity_km > 0),
        "built": (table.morph_3_km + table.morph_4_km + table.morph_5_km) / river,
    }


def fit(x: np.ndarray, y: np.ndarray, w: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Cut points (4) and weights of the proportional-odds model P(class <= k) = expit(cut_k - x b), b >= 0."""
    n, k = x.shape
    w = w / w.sum() * n
    rows = np.arange(n)

    def cuts(t):
        return np.concatenate([[t[0]], t[0] + np.cumsum(np.exp(t[1:4]))])

    def loss(t):
        a, b = cuts(t), t[4:]
        c = np.column_stack([np.zeros(n), expit(a[None, :] - (x @ b)[:, None]), np.ones(n)])
        p = np.clip(c[rows, y + 1] - c[rows, y], 1e-9, None)
        d = c * (1.0 - c)
        upper, lower = d[rows, y + 1] / p * w, d[rows, y] / p * w
        by_cut = np.array([upper[y == j].sum() - lower[y == j + 1].sum() for j in range(4)])
        g = np.empty_like(t)
        g[0] = -by_cut.sum()
        for j in range(1, 4):
            g[j] = -by_cut[j:].sum() * np.exp(t[j])
        g[4:] = x.T @ (upper - lower) + 2.0 * RIDGE * b
        return -(w * np.log(p)).sum() + RIDGE * (b**2).sum(), g

    start = np.concatenate([[-1.5, 0.5, 0.5, 0.5], np.zeros(k)])
    bounds = [(None, None)] * 4 + [(0.0, None)] * k
    best = minimize(loss, start, jac=True, method="L-BFGS-B", bounds=bounds, options={"maxiter": 1000})
    return cuts(best.x), best.x[4:]


def confusion(y: np.ndarray, p: np.ndarray, w: np.ndarray) -> np.ndarray:
    m = np.zeros((5, 5))
    np.add.at(m, (y, p), w)
    return m / m.sum()


def kappa(m: np.ndarray) -> float:
    """Linearly weighted kappa."""
    distance = np.abs(np.subtract.outer(np.arange(5), np.arange(5)))
    return 1.0 - (distance * m).sum() / (distance * np.outer(m.sum(1), m.sum(0))).sum()


def classes(below: np.ndarray, limits: np.ndarray, floor: np.ndarray) -> np.ndarray:
    """Class of the cumulative probabilities `below`, not better than the simulated elements (`floor`)."""
    return np.maximum((below < limits).sum(1), floor)


def tune(below: np.ndarray, y: np.ndarray, w: np.ndarray, floor: np.ndarray, cut: np.ndarray) -> np.ndarray:
    """Probability limits that maximise the weighted kappa, by coordinate search from the median rule; the limits on
    the index, `cut - logit(limits)`, must not fall."""
    limits = np.full(4, 0.5)
    best = kappa(confusion(y, classes(below, limits, floor), w))
    for _ in range(4):
        for i in range(4):
            for v in np.linspace(0.05, 0.95, 46):
                trial = limits.copy()
                trial[i] = v
                if (np.diff(cut - logit(trial)) < 0).any():
                    continue
                score = kappa(confusion(y, classes(below, trial, floor), w))
                if score > best:
                    best, limits = score, trial
    return limits


def worst_simulated(elements: str) -> int:
    """Worst class (1 to 5) of the simulated elements in `name=class;...`; 1 for none."""
    pairs = (e.rsplit("=", 1) for e in elements.split(";") if e.startswith("simulated "))
    return max((int(c) for _, c in pairs), default=1)


def report(name: str, m: np.ndarray) -> None:
    near = sum(m[i, j] for i in range(5) for j in range(5) if abs(i - j) <= 1)
    both = m[:2, :2].sum() + m[2:, 2:].sum()
    recall = " ".join(f"{m[i, i] / max(m[i].sum(), 1e-9):.2f}" for i in range(5))
    print(f"# {name}: kappa {kappa(m):.3f}, same class {np.trace(m):.3f}, within one {near:.3f}, "
          f"objective {both:.3f}, recall high to bad {recall}")
    for i in range(5):
        print("#   reported", i + 1, " ".join(f"{100 * v:5.1f}" for v in m[i]))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("waterbodies", type=pathlib.Path, help="folder of pipeline/ecology_reaches.py --status")
    parser.add_argument("ecology", type=pathlib.Path, help="regions/common/ecology.toml (barrier weights)")
    parser.add_argument("--simulated", type=pathlib.Path)
    args = parser.parse_args()
    table = pd.read_csv(args.waterbodies / "waterbodies.csv", dtype={"wb": str})
    barriers = pd.read_csv(args.waterbodies / "waterbody_barriers.csv", dtype={"wb": str})
    codes = tomllib.loads(args.ecology.read_text())["temperature"]["region_codes"]
    floor = np.zeros(len(table), dtype=int)
    if args.simulated:
        simulated = pd.read_csv(args.simulated, dtype={"wb": str}).set_index("wb").elements.fillna("").map(worst_simulated)
        table = table[table.wb.isin(simulated.index)].reset_index(drop=True)
        floor = table.wb.map(simulated).to_numpy(int) - 1
    named = terms(table, barriers[barriers.wb != "-1"], {c["code"]: c["barrier_weight"] for c in codes})
    x = np.nan_to_num(np.column_stack(list(named.values())))
    y, w = table.reported.to_numpy(int) - 1, table.length_km.to_numpy()
    train = (table.half == 0).to_numpy()
    scale = x[train].std(0) + 1e-9

    def below(rows, cut, weight):
        return expit(cut[None, :] - (x[rows] / scale @ weight)[:, None])

    rivers = table.wb.str[:6].to_numpy()
    order = {r: i % FOLDS for i, r in enumerate(sorted(set(rivers[train])))}
    fold = np.array([order.get(r, -1) for r in rivers])
    held = np.zeros((len(table), 4))
    for k in range(FOLDS):
        held[fold == k] = below(fold == k, *fit(x[train & (fold != k)] / scale, y[train & (fold != k)], w[train & (fold != k)]))
    cut, weight = fit(x[train] / scale, y[train], w[train])
    limits = tune(held[train], y[train], w[train], floor[train], cut)
    print("[combined]")
    for name, value in zip(named, weight / scale):
        print(f"{name} = {value:.3g}")
    print("limits = [" + ", ".join(f"{v:.2f}" for v in cut - logit(limits)) + "]")
    report("training half, out of fold", confusion(y[train], classes(held[train], limits, floor[train]), w[train]))
    for name, rows in (("training half", train), ("held-out half", ~train)):
        report(name, confusion(y[rows], classes(below(rows, cut, weight), limits, floor[rows]), w[rows]))


if __name__ == "__main__":
    main()
