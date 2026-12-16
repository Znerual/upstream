"""Weights of the combined pressure index of the ecological status (docs/modules/ecology.md).

Two proportional-odds regressions (McCullagh 1980, Journal of the Royal Statistical Society B 42, 109-142), one per
component of the NGP 2021 status of the river water bodies: the habitat index on the component for hydromorphology
(assessed on the fish and the bed animals) and the pollution index on the component for the general physico-chemical
conditions (assessed on algae, plants and bed animals). The predictors are the surveyed pressures only: barriers,
impounded, residual-flow and hydropeaking reaches, corridor land use, straightened length, built banks and the cropland
and built-up share of the catchment. Every weight is bounded at zero from below: a pressure never improves the status.
The status is the worse of the two classes, as in the plan (one out, all out).

Fitted on the training half of the rivers (half 0), weighted by length; the class limits maximise the linearly weighted
kappa of the out-of-fold class against the reported status within that half (five folds by river); the other half only
reports. Neither the reported status of neighbours nor the risk or pressure judgement of the plan is a predictor.
`--single` fits one index on the reported status instead (the earlier form, for the comparison).

With `--simulated` (waterbodies-simulated.csv of the country test of upstream-godot, column `elements`), the limits are
set for the class after one-out-all-out with the simulated elements, as the game scores it.

Prints the [combined] tables for regions/common/ecology.toml and the scores of both halves: all bodies by length, and
the bodies with measured biology (assessment A) by length and by number, against the reported status and against the
worse of the two components (the reported potential of a heavily modified body hides them).

Usage: uv run --project pipeline python -I pipeline/ecology_pressure_fit.py WATERBODIES_DIR REGIONS_ECOLOGY_TOML
       [--simulated CSV] [--single]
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
        "cropland_upstream": table.cropland_upstream_km / table.catchment_km.where(table.catchment_km > 0),
        "built_upstream": table.built_upstream_km / table.catchment_km.where(table.catchment_km > 0),
    }


# The terms of each index and the column it is fitted on. The catchment terms act through the water: fine sediment and
# nutrients of the fields reach the spawning beds too, the built-up land of the catchment only the pollution index.
LOCAL = ["barriers", "impounded", "residual_good", "residual_moderate", "residual_bad", "peaking", "urban", "arable",
         "straight", "built"]
INDICES = {
    "habitat": ("habitat", [*LOCAL, "cropland_upstream"]),
    "pollution": ("pollution", ["urban", "arable", "cropland_upstream", "built_upstream"]),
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
    """Worst class of the cumulative probabilities `below` (body, index, class boundary), not better than the simulated
    elements (`floor`)."""
    return np.maximum((below < limits).sum(2).max(1), floor)


def tune(below: np.ndarray, y: np.ndarray, w: np.ndarray, floor: np.ndarray, cut: np.ndarray,
         start: np.ndarray | None = None) -> np.ndarray:
    """Probability limits (index, boundary) that maximise the weighted kappa, by coordinate search from `start`
    (the median rule);
    the limits on an index, `cut - logit(limits)`, must not fall."""
    limits = np.full(cut.shape, 0.5) if start is None else start
    best = kappa(confusion(y, classes(below, limits, floor), w))
    for _ in range(4):
        for i in np.ndindex(limits.shape):
            for v in np.linspace(0.05, 0.95, 46):
                trial = limits.copy()
                trial[i] = v
                if (np.diff(cut - logit(trial), axis=1) < 0).any():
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
    parser.add_argument("--single", action="store_true", help="one index on the reported status")
    parser.add_argument("--out", type=pathlib.Path, help="CSV of the class and the probabilities per water body")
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
    indices = {"single": ("reported", list(named))} if args.single else INDICES
    y, w = table.reported.to_numpy(int) - 1, table.length_km.to_numpy()
    train = (table.half == 0).to_numpy()
    rivers = table.wb.str[:6].to_numpy()
    order = {r: i % FOLDS for i, r in enumerate(sorted(set(rivers[train])))}
    fold = np.array([order.get(r, -1) for r in rivers])

    # P(class of the index <= k) of every body: fitted on the training half, and out of fold within it.
    below, held = np.zeros((2, len(table), len(indices), 4))
    cuts, tables, starts = [], [], []
    for i, (column, names) in enumerate(indices.values()):
        x = np.nan_to_num(np.column_stack([named[n] for n in names]))
        target = table[column].to_numpy(int) - 1
        use = train & (target >= 0)
        scale = x[train].std(0) + 1e-9
        for k in range(FOLDS):
            rows = use & (fold != k)
            cut, weight = fit(x[rows] / scale, target[rows], w[rows])
            held[fold == k, i] = expit(cut[None, :] - (x[fold == k] / scale @ weight)[:, None])
        cut, weight = fit(x[use] / scale, target[use], w[use])
        below[:, i] = expit(cut[None, :] - (x / scale @ weight)[:, None])
        cuts.append(cut)
        # Start of the joint search: the limits of the index on its own component. From the median rule the search
        # stays where one index alone never lets a body be high.
        starts.append(tune(held[use, i:i + 1], target[use], w[use], floor[use] * 0, cut[None, :])[0])
        tables.append(dict(zip(names, weight / scale)))
    limits = tune(held[train], y[train], w[train], floor[train], np.array(cuts), np.array(starts))
    for name, weights, cut, limit in zip(indices, tables, cuts, limits):
        print(f"[combined.{name}]")
        for term in named:
            print(f"{term} = {weights.get(term, 0.0):.3g}")
        print("cuts = [" + ", ".join(f"{v:.2f}" for v in cut) + "]")
        print("limits = [" + ", ".join(f"{v:.2f}" for v in cut - logit(limit)) + "]")
    report("training half, out of fold", confusion(y[train], classes(held[train], limits, floor[train]), w[train]))
    score = classes(below, limits, floor)
    biology = np.maximum(table.habitat, table.pollution).to_numpy(int) - 1
    measured = (table.assessment == "A").to_numpy()
    for half, rows in (("training half", train), ("held-out half", ~train)):
        report(half, confusion(y[rows], score[rows], w[rows]))
        rows = rows & measured
        report(f"{half}, measured", confusion(y[rows], score[rows], w[rows]))
        report(f"{half}, measured, by number", confusion(y[rows], score[rows], np.ones(rows.sum())))
        rows = rows & (biology >= 0)
        report(f"{half}, measured components, by number", confusion(biology[rows], score[rows], np.ones(rows.sum())))
    # Reliability of the probability of failing good, 1 - P(both indices good or better).
    fails = 1.0 - below[:, :, 1].prod(1)
    for name, rows in (("all", ~train), ("measured", ~train & measured)):
        print(f"# held-out half, {name}: probability of failing good, number, mean, reported share")
        for lo in (0.0, 0.2, 0.4, 0.6, 0.8):
            q = rows & (fails >= lo) & (fails < lo + 0.2 + 1e-9 * (lo == 0.8))
            if q.any():
                print(f"#   {lo:.1f} to {lo + 0.2:.1f} {q.sum():5d} {fails[q].mean():.2f} {(y[q] >= 2).mean():.2f}")
    if args.out:
        pd.DataFrame({"wb": table.wb, "class": score + 1, "fails_good": fails.round(3)}).to_csv(args.out, index=False)


if __name__ == "__main__":
    main()
