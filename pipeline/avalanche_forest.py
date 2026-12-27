"""Laws of the avalanche model with boosted trees: danger level, release, limit for damages; and their tests on unseen records.

Protocol and criteria: docs/research/avalanche.md, sections 28 and 29. `fit` reads the development records only (Tyrol, event cadastre of
Austria) and writes the laws to docs/research/avalanche-2026b/; their hash belongs into LAWS below before a test is run. The tests read the
means of the model for South Tyrol and for the road Wassen-Meien, whose packages come from the scripts named in section 30.

Usage: uv run --project pipeline --with scikit-learn==1.10.0 python -I pipeline/avalanche_forest.py fit [--part level|release|damage]
       uv run --project pipeline python -I pipeline/avalanche_forest.py test release|damage|level|closures
Before: avalanche_hindcast --means (docs/modules/avalanche.md) for the packages of 1950 to 2023 and 1993 to 2026.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path

import geopandas as gpd
import numpy as np
import pandas as pd
from scipy.optimize import minimize
from scipy.special import gammaln
from scipy.stats import spearmanr

ROOT = Path(__file__).resolve().parent.parent
LOGS = ROOT / "data/logs/avalanche"
FROZEN = ROOT / "docs/research/avalanche-2026b"
# SHA-256 of the files in FROZEN; a test refuses other ones.
LAWS = {
    "level": "329ad11b978757e871c79bfef50039160fe22fb397d4585a267dc18cdbc3fda1",
    "release": "7784a9b26acdcb665499d483d84e99551c7412594eaa3903020b0af5e43f5b71",
}
_spec = importlib.util.spec_from_file_location("avalanche_blind", ROOT / "pipeline/avalanche_blind.py")
blind = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(blind)

MEANS = [
    "new_snow",
    "rain",
    "drift",
    "natural_mean",
    "natural_worst",
    "skier_mean",
    "skier_worst",
    "persistent",
    "natural_exp",
    "wet",
    "depth",
    "wet_worst",
    "crack",
    "crack_worst",
    "weak_load",
    "natural_share",
    "skier_share",
    "air_c",
]
MONTHS = blind.MONTHS
NEAR_KM = 50.0
LEVEL = [
    "new_snow",
    "snow_y",
    "snow_3d",
    "snow_7d",
    "snow_15d",
    "snow_30d",
    "drift",
    "drift_3d",
    "rain_3d",
    "natural_worst",
    "skier_worst",
    "skier_mean",
    "persistent",
    "natural_share",
    "skier_share",
    "weak_load",
    "crack",
    "crack_worst",
    "wet",
    "wet_worst",
    "wetting_worst",
    "wet_old",
    "depth",
    "old_depth",
    "air_c",
    "warming_3d",
    "air_7d",
    "day",
    "natural_worst_max3",
    "skier_worst_max3",
]
NEAR = ["snow_3d", "snow_10d", "wet_worst", "crack"]
CUTS = [0.65, 0.45, 0.35]  # chance of level 2, 3 and 4 or more from which a day has it
TREES = [
    "new_snow",
    "snow_y",
    "snow_3d",
    "snow_7d",
    "snow_15d",
    "snow_30d",
    "drift",
    "drift_3d",
    "rain_3d",
    "natural_worst",
    "natural_mean",
    "skier_worst",
    "skier_mean",
    "persistent",
    "natural_share",
    "weak_load",
    "crack",
    "crack_worst",
    "wet",
    "wet_worst",
    "wetting_worst",
    "wet_old",
    "depth",
    "old_depth",
    "air_c",
    "warming_3d",
    "day",
    "t3",
    "t15",
    "t30",
]
LINE = [
    "l1",
    "l3",
    "l30",
    "ld",
    "season_sin",
    "season_cos",
    "rr",
    "wet",
    "wet_worst",
    "wetting_worst",
    "natural_mean",
    "natural_worst",
    "skier_mean",
    "skier_worst",
    "persistent",
    "crack",
    "crack_worst",
    "t3",
    "t15",
    "t30",
    "ts",
    "tl",
]
COUNTRY = ["mean_t3", "mean_t15", "mean_t30", "mean_snow_3d"]
# More of these never lowers the danger or the rate.
RISING = set(["new_snow", "snow_3d", "snow_7d", "snow_10d", "snow_15d", "drift", "drift_3d", "natural_share", "skier_share", "t3", "t15", "t30"])
RISING |= {f"near_{k}" for k in RISING} | set(COUNTRY)
STORM = 5
QUIET = 3  # days without a second damage in a unit
SAMPLES = 2000


# ---------------------------------------------------------------- features


def calendar(days: pd.DatetimeIndex) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    return blind.winter(days), np.array(days.month), np.array(days.day_of_year)


def total(x: np.ndarray, n: int) -> np.ndarray:
    """Sum of the last n days."""
    c = np.cumsum(np.concatenate([np.zeros((1, x.shape[1])), x]), 0)
    out = c[1:].copy()
    out[n:] -= c[1:-n]
    return out


def lag(x: np.ndarray, n: int) -> np.ndarray:
    return np.concatenate([np.zeros((n, x.shape[1])), x[:-n]])


def largest(x: np.ndarray, n: int) -> np.ndarray:
    out = x.copy()
    for k in range(1, n):
        out = np.maximum(out, lag(x, k))
    return out


def features(means: np.ndarray, days: pd.DatetimeIndex, names: set[str]) -> dict[str, np.ndarray]:
    """The quantities `names` (days x places) from the means of the model. Summer is zero there, so winters do not mix."""
    m = {k: means[:, :, i].astype("f8") for i, k in enumerate(MEANS)}
    yd = calendar(days)[2]
    snow, wet, depth = m["new_snow"], m["wet_worst"], m["depth"]

    def worst(k: str) -> np.ndarray:
        before = [np.where(lag(depth, n) > 0, lag(m[k], n), -9.0) for n in (1, 2)]
        return np.maximum(m[k], np.maximum(*before))

    def same(x: np.ndarray) -> np.ndarray:
        return np.repeat(x[:, None], means.shape[1], 1)

    make = {f"snow_{n}d": lambda n=n: total(snow, n) for n in (3, 7, 10, 15, 30)}
    make |= {k: lambda k=k: m[k] for k in MEANS}
    make |= {
        "snow_y": lambda: lag(snow, 1),
        "drift_3d": lambda: total(m["drift"], 3),
        "rain_3d": lambda: total(m["rain"], 3),
        "old_depth": lambda: lag(depth, 3),
        "wet_old": lambda: largest(lag(wet, 1), 30),
        "wetting_worst": lambda: np.maximum(wet - largest(lag(wet, 1), 5), 0),
        "warming_3d": lambda: m["air_c"] - lag(m["air_c"], 3),
        "air_7d": lambda: total(m["air_c"], 7) / 7,
        "natural_worst_max3": lambda: worst("natural_worst"),
        "skier_worst_max3": lambda: worst("skier_worst"),
        "day": lambda: same(((yd - 245) % 366).astype("f8")),
        "season_sin": lambda: same(np.sin(2 * np.pi * yd / 365)),
        "season_cos": lambda: same(np.cos(2 * np.pi * yd / 365)),
        "l1": lambda: np.log1p(snow / 10),
        "l3": lambda: np.log1p(total(snow, 3) / 10),
        "l30": lambda: np.log1p(total(snow, 30) / 50),
        "ld": lambda: np.log1p(5 * depth),
        "rr": lambda: np.sqrt(np.maximum(total(m["rain"], 3), 0)),
    }
    return {k: make[k]() for k in names if k in make}


def kernel(places_km: np.ndarray, km2: np.ndarray) -> np.ndarray:
    """Weights of the regions around every region: normal in the distance, times release terrain."""
    d = np.hypot(places_km[:, None, 0] - places_km[None, :, 0], places_km[:, None, 1] - places_km[None, :, 1])
    k = np.exp(-0.5 * (d / NEAR_KM) ** 2) * km2[None]
    return k / k.sum(1, keepdims=True)


def gumbel(x: np.ndarray, win: np.ndarray, cold: np.ndarray, winters: range) -> tuple[np.ndarray, np.ndarray]:
    top = np.stack([x[cold & (win == w)].max(0) for w in winters])
    scale = np.maximum(top.std(0), 1.0) * 6**0.5 / np.pi
    return top.mean(0) - 0.5772 * scale, scale


def release_features(means: np.ndarray, days: pd.DatetimeIndex, km2: np.ndarray, winters: range) -> dict[str, np.ndarray]:
    """Features of the release law; the return periods come from the winters given."""
    win, month, _ = calendar(days)
    cold = np.isin(month, MONTHS)
    f = {k: v.astype("f4") for k, v in features(means, days, set(TREES + LINE)).items()}
    for n in (3, 15, 30):
        place, scale = gumbel(f[f"snow_{n}d"], win, cold, winters)
        above = 1 - np.exp(-np.exp(-np.clip((f[f"snow_{n}d"] - place) / scale, -5, 50)))
        f[f"t{n}"] = np.log(1 / np.maximum(above, 1e-4)).astype("f4")
    f["ts"], f["tl"] = f["t3"] * f["l3"], f["t30"] * f["l3"]
    for n in ("t3", "t15", "t30", "snow_3d"):
        f[f"mean_{n}"] = np.repeat(((f[n] @ km2) / km2.sum())[:, None], len(km2), 1)
    return f


# ---------------------------------------------------------------- trees


def plain(model) -> dict:
    """Trees of a scikit-learn model as numbers: a node is [feature, limit, left, right], a leaf [value]; x <= limit goes left."""
    trees = []
    for (tree,) in model._predictors:
        nodes = []
        for n in tree.nodes:
            leaf = [round(float(n["value"]), 7)]
            nodes.append(leaf if n["is_leaf"] else [int(n["feature_idx"]), float(n["num_threshold"]), int(n["left"]), int(n["right"])])
        trees.append(nodes)
    return {"base": float(np.ravel(model._baseline_prediction)[0]), "trees": trees}


def grow(forest: dict, x: np.ndarray) -> np.ndarray:
    """Sum of the trees for the rows of x."""
    out = np.full(len(x), forest["base"])
    for nodes in forest["trees"]:
        at = np.zeros(len(x), int)
        inner = np.array([len(n) == 4 for n in nodes])
        feature, limit, left, right = (np.array([n[i] if len(n) == 4 else 0 for n in nodes]) for i in range(4))
        value = np.array([n[0] if len(n) == 1 else 0.0 for n in nodes])
        while inner[at].any():
            go = np.nonzero(inner[at])[0]
            a = at[go]
            at[go] = np.where(x[go, feature[a]] <= limit[a], left[a], right[a]).astype(int)
        out += value[at]
    return out


def monotone(names: list[str]) -> list[int]:
    return [int(n in RISING) for n in names]


# ---------------------------------------------------------------- danger level


def tyrol() -> tuple[pd.DatetimeIndex, np.ndarray, np.ndarray, np.ndarray, list[str]]:
    """Days, levels of all Austrian regions (0: none), positions and weights of the regions of Tyrol, names of all."""
    ids = pd.read_csv(LOGS / "tables/austria/avalanche/regions.csv").id.tolist()
    days = pd.to_datetime((ROOT / "data/processed/austria/avalanche-2026/package/dates.txt").read_text().split())
    old = np.load(LOGS / "out/ext_labels.npz")
    level = np.zeros((len(days), len(ids)), int)
    at = days.get_indexer(pd.date_range(end="2023-12-31", periods=len(old["Y"])))
    level[at[at >= 0]] = np.where(old["S"] > 0, old["Y"], 0)[at >= 0]
    for a, b, folder in (("2024-01-01", "2024-04-30", ""), ("2024-11-01", "2025-04-30", "-2025"), ("2025-11-01", "2026-04-30", "-2026")):
        m = np.asarray((days >= a) & (days <= b))
        level[m] = blind.ratings(LOGS / f"raw/eaws-ratings{folder}", days[m], ids)
    state = np.array([i[3:5] for i in ids])
    own = np.nonzero(state == "07")[0]
    group = old["G"][0]
    weight = np.array([1 / ((group == group[j]) & (state == "07")).sum() for j in own])
    return days, level, own, weight, ids


def means_of(path: Path, regions: int) -> tuple[np.ndarray, np.ndarray, pd.DataFrame]:
    """Means of the regions and of the units (days x places x 18), and the units with their release terrain."""
    units = pd.read_csv(f"{path}.csv")
    m = np.memmap(path, "<f4", "r").reshape(-1, regions + len(units), len(MEANS))
    return m[:, :regions], m[:, regions:], units


def places(files: list[Path], ids: list[str]) -> np.ndarray:
    """Centres of the regions, km (EPSG:3035)."""
    g = pd.concat([gpd.read_file(f).to_crs(3035) for f in files]).drop_duplicates("id").set_index("id").loc[ids]
    return np.round(np.c_[g.geometry.centroid.x, g.geometry.centroid.y] / 1000, 1)


def region_km2(tables: Path, regions: int) -> np.ndarray:
    cells = pd.read_csv(tables / "region_cells.csv")
    return np.bincount(cells.region, cells.km2, regions)


def level_table(means: np.ndarray, days: pd.DatetimeIndex, around: np.ndarray, use: np.ndarray) -> np.ndarray:
    """Rows of the level law for the days and regions `use`."""
    f = features(means, days, set(LEVEL + NEAR))
    return np.stack([f[k][use] for k in LEVEL] + [(f[k] @ around.T)[use] for k in NEAR], 1)


def level_of(law: dict, x: np.ndarray) -> np.ndarray:
    q = [1 / (1 + np.exp(-grow(forest, x))) for forest in law["forests"]]
    return np.where(q[2] >= CUTS[2], 4, 1 + (q[0] >= CUTS[0]).astype(int) + (q[1] >= CUTS[1]))


def fit_level() -> dict:
    from sklearn.ensemble import HistGradientBoostingClassifier

    days, level, own, weight, ids = tyrol()
    win, month, _ = calendar(days)
    tables = LOGS / "tables/austria/avalanche"
    places_km = places(sorted((LOGS / "raw/eaws-regions").glob("AT-*.geojson")), ids)
    use = np.zeros(level.shape, bool)
    use[:, own] = (level[:, own] > 0) & np.isin(month, MONTHS)[:, None] & (win != 2021)[:, None]
    means = np.asarray(means_of(LOGS / "out/m26.f32", len(ids))[0])
    x = level_table(means, days, kernel(places_km, region_km2(tables, len(ids))), use).astype("f4")
    di, ri = np.nonzero(use)
    y, w = level[use], win[di]
    every = np.zeros(len(ids))
    every[own] = weight
    sample = every[ri] * np.where(w >= 2022, 4.0, np.where(w >= 2006, 1.0, 0.3))
    names = LEVEL + [f"near_{k}" for k in NEAR]
    out = {"features": names, "near_km": NEAR_KM, "cuts": CUTS, "places_km": dict(zip(ids, places_km.tolist(), strict=True)), "laws": {}}
    for left in ["none", *range(2019, 2027)]:
        t = np.ones(len(y), bool) if left == "none" else w != left
        forests = []
        for q in (2, 3, 4):
            model = HistGradientBoostingClassifier(
                max_iter=60, learning_rate=0.12, max_leaf_nodes=8, min_samples_leaf=400, l2_regularization=20,
                monotonic_cst=monotone(names), early_stopping=False, random_state=0)  # fmt: skip
            forests.append(plain(model.fit(x[t], y[t] >= q, sample_weight=sample[t])))
        law = {"forests": forests}
        out["laws"][str(left)] = law
        if left != "none" and (~t).any():
            p = level_of(law, x[~t].astype("f8"))
            print(f"Tyrol, winter {left} left out: same {np.average(p == y[~t], weights=every[ri][~t]):.3f}", flush=True)
    return out


# ---------------------------------------------------------------- release


class Record:
    """Development rows of the event cadastre: all avalanche days, all days with 30 mm in three days, one in 25 of the others."""

    def __init__(self) -> None:
        self.days = pd.date_range("1950-01-02", periods=27027)
        self.win, month, _ = calendar(self.days)
        _, means, units = means_of(LOGS / "out/m50.f32", 140)
        cells = pd.read_csv(LOGS / "tables/austria/avalanche/region_cells.csv")
        # Units abroad have no region and no cadastre.
        keep = ((units.km2 > 2) & units.unit.isin(cells.unit)).to_numpy()
        self.units, self.km2 = units.unit.to_numpy()[keep], units.km2.to_numpy()[keep]
        self.use = np.isin(month, MONTHS) & (self.win >= 1962) & (self.win <= 2023)
        at = pd.Series(range(keep.sum()), self.units)
        events = pd.read_csv(LOGS / "out/wlv_avalanches.csv", parse_dates=["date"])
        # The first of a month stands for an unknown day in the cadastre.
        events = events[(events.date.dt.day != 1) & events.unit.isin(self.units)]
        d = (events.date - self.days[0]).dt.days
        events, d = events[(d > 0) & (d < len(self.days))], d[(d > 0) & (d < len(self.days))]
        self.hit = np.zeros((len(self.days), len(self.units)), bool)
        self.hit[d, at[events.unit]] = True
        ids = pd.read_csv(LOGS / "tables/austria/avalanche/regions.csv").id
        cells = cells[cells.unit.isin(self.units)]
        main = cells.groupby(["unit", "region"]).km2.sum().reset_index().sort_values("km2").groupby("unit").region.last()
        self.region = ids.loc[main.loc[self.units]].to_numpy()
        self.province = np.array([int(r[3:5]) - 2 for r in self.region])
        f = release_features(np.asarray(means[:, keep]), self.days, self.km2, range(1951, 2024))
        rest = np.random.default_rng(0).random(self.hit.shape) < 0.04
        much = self.hit | (f["snow_3d"] >= 30)
        pick = self.use[:, None] & (much | rest)
        self.day, self.unit = np.nonzero(pick)
        self.weight = np.where(much, 1.0, 25.0)[pick]
        self.y = self.hit[pick].astype(float)
        self.winter = self.win[self.day]
        self.decade = np.clip((self.winter - 1962) // 10, 0, 5)
        self.table = {k: f[k][pick].astype("f8") for k in set(TREES + LINE + COUNTRY)}
        self.cold = {k: f[k][self.use].copy() for k in set(TREES + LINE + COUNTRY)}

    def rows(self, names: list[str]) -> np.ndarray:
        return np.stack([self.table[k] for k in names], 1)

    def completeness(self, rate: np.ndarray, t: np.ndarray) -> np.ndarray:
        """Recorded over expected avalanche days by decade and province, drawn to the mean of all."""
        at = (self.decade[t], self.unit_province[t])
        seen, expected = np.zeros((6, 7)), np.zeros((6, 7))
        np.add.at(seen, at, self.y[t])
        np.add.at(expected, at, (rate * self.weight)[t])
        return (seen + 3) / (expected + 3 * expected.sum() / seen.sum())

    @property
    def unit_province(self) -> np.ndarray:
        return self.province[self.unit]


def area(km2: np.ndarray) -> np.ndarray:
    return np.log(km2 / 20.0)


def rate_of(law: dict, f: dict[str, np.ndarray], km2: np.ndarray) -> np.ndarray:
    """Expected avalanche days by place and day: geometric mean of the log-linear law and the trees."""
    line = law["line"]
    a = area(km2)
    z = line["base"] + line["area"] * a
    for name, (mean, sd, w) in line["features"].items():
        z = z + w * (f[name] - mean) / sd
    x = np.stack([np.broadcast_to(f[k], z.shape).ravel() for k in law["tree_features"]], 1)
    trees = grow(law["forest"], x).reshape(z.shape) + 1.2 * a
    return np.exp(0.5 * (np.clip(z, -30, 2) + np.clip(trees, -30, 2)))


def fit_release(r: Record, t: np.ndarray) -> tuple[dict, np.ndarray]:
    """The law from the rows t, and the completeness of the record against it."""
    from sklearn.ensemble import HistGradientBoostingRegressor

    names = LINE + COUNTRY
    x = r.rows(names)
    mean, sd = x[t].mean(0), x[t].std(0)
    a = area(r.km2)[r.unit]
    z = np.c_[np.ones(len(x)), (x - mean) / sd, a]
    b, share = np.zeros(z.shape[1]), np.ones((6, 7))
    b[0], b[-1] = -8.0, 1.0
    for _ in range(3):
        off = np.log(share[r.decade, r.unit_province])[t]

        def loss(b: np.ndarray, off: np.ndarray = off) -> tuple[float, np.ndarray]:
            e = np.clip(z[t] @ b + off, -30, 2)
            q = np.exp(e) * r.weight[t]
            inner = np.r_[0, b[1:-1], 0]
            return float((q - r.y[t] * e).sum() + 1.5 * (inner**2).sum()), z[t].T @ (q - r.y[t]) + 3.0 * inner

        b = minimize(loss, b, jac=True, method="L-BFGS-B", options={"maxiter": 300}).x
        share = r.completeness(np.exp(np.clip(z @ b, -30, 2)), t)
    line = {"base": b[0], "area": b[-1], "features": {n: [mean[i], sd[i], b[i + 1]] for i, n in enumerate(names)}}
    trees = TREES + COUNTRY
    x, share = r.rows(trees).astype("f4"), np.ones((6, 7))
    for _ in range(3):
        e = np.exp(1.2 * a) * share[r.decade, r.unit_province]
        model = HistGradientBoostingRegressor(
            loss="poisson", max_iter=80, learning_rate=0.1, max_leaf_nodes=8, min_samples_leaf=300, l2_regularization=5,
            monotonic_cst=monotone(trees), early_stopping=False, random_state=0)  # fmt: skip
        model.fit(x[t], r.y[t] / e[t], sample_weight=(e * r.weight)[t])
        share = r.completeness(model.predict(x) * np.exp(1.2 * a), t)
    law = json.loads(json.dumps({"line": line, "tree_features": trees, "forest": plain(model)}))
    return law, r.completeness(rate_of(law, r.table, r.km2[r.unit]), t)


def spread(expected: np.ndarray, seen: np.ndarray) -> float:
    """Variance of a gamma factor on the counts (negative binomial, best of a grid)."""
    ks = np.geomspace(0.02, 50, 80)
    a, b = expected.ravel(), seen.ravel()
    nll = [-(gammaln(b + k) - gammaln(k) + k * np.log(k / (k + a)) + b * np.log(np.maximum(a, 1e-12) / (k + a))).sum() for k in ks]
    return 1 / ks[int(np.argmin(nll))]


def clusters(r: Record, q: np.ndarray) -> dict[str, float]:
    """Variances of the factors of a winter, a storm in the country and a storm in a group of regions, from expected days q by row."""
    of_winter = [np.bincount(r.winter - 1962, v, 62) for v in (q, r.y)]
    block = (r.day // STORM) * 1000
    storms = pd.factorize(block)[0]
    group = pd.factorize(np.array([n[:8] for n in r.region]))[0]
    parts = pd.factorize(block + group[r.unit])[0]
    v_winter = spread(*of_winter)
    v_storm = spread(np.bincount(storms, q), np.bincount(storms, r.y))
    v_group = spread(np.bincount(parts, q), np.bincount(parts, r.y))
    storms_a_winter = np.mean([of_winter[0][w] ** 2 / (np.bincount(storms[r.winter == w + 1962], q[r.winter == w + 1962]) ** 2).sum() for w in range(62)])
    winter = max(v_winter - v_storm / storms_a_winter, 0.02)
    storm = max((v_storm - winter) / (1 + winter), 0.05)
    own = max(((v_group - winter) / (1 + winter) - storm) / (1 + storm), 0.05)
    return {"winter": winter, "storm": storm, "group": own}


def fit_all_release() -> dict:
    r = Record()
    winters = np.random.default_rng(3).permutation(np.arange(1962, 2024))
    rate, expected = np.zeros(len(r.y)), np.zeros(len(r.y))
    days = np.nonzero(r.use)[0]
    whole = np.zeros((len(days), len(r.units)), "f4")
    for i in range(10):
        out = np.isin(r.winter, winters[i::10])
        law, share = fit_release(r, ~out)
        rate[out] = rate_of(law, {k: v[out] for k, v in r.table.items()}, r.km2[r.unit][out])
        expected[out] = (rate * share[r.decade, r.unit_province])[out]
        d = np.isin(r.win[days], winters[i::10])
        whole[d] = rate_of(law, {k: v[d].astype("f8") for k, v in r.cold.items()}, r.km2)
    q = expected * r.weight
    of_winter = [np.bincount(r.winter - 1962, v, 62) for v in (q, r.y)]
    variance = clusters(r, q)
    loss = (q - r.y * np.log(np.maximum(expected, 1e-12))).sum()
    print(f"left out: loss {loss:.0f}, area under the curve {curve(r.y, rate, r.weight):.4f}, rank of the winters {spearmanr(*of_winter)[0]:.3f}")
    snow = r.table["snow_3d"]
    print(f"three-day snowfall: {curve(r.y, snow, r.weight):.4f}, times terrain {curve(r.y, snow * r.km2[r.unit] ** 1.2, r.weight):.4f}")
    limit = damage_limit(r, days, whole)
    law, _ = fit_release(r, np.ones(len(r.y), bool))
    return law | {"variance": variance, "damage_limit": limit}


def curve(y: np.ndarray, score: np.ndarray, weight: np.ndarray) -> float:
    """Area under the ROC curve with weights."""
    _, at = np.unique(score, return_inverse=True)
    pos, neg = np.bincount(at, weight * y), np.bincount(at, weight * (1 - y))
    return float((pos * (np.cumsum(neg) - neg / 2)).sum() / (pos.sum() * neg.sum()))


# ---------------------------------------------------------------- damages


def present_rule(p: np.ndarray, mean_c: np.ndarray, high: np.ndarray) -> np.ndarray:
    """Triggers of hazards.toml: 50 mm of snowfall in three days in units from 1,200 m; the sum starts again after one."""
    snow = np.where(mean_c < 1, p, 0.0)
    out, last = np.zeros(p.shape, bool), np.zeros((3, p.shape[1]))
    for i, new in enumerate(snow):
        last = np.vstack([last[1:], new])
        out[i] = (new > 0) & (last.sum(0) >= 50) & high
        last[:, out[i]] = 0
    return out


def above(rate: np.ndarray, limit: float) -> np.ndarray:
    """Days with a rate from `limit` on, QUIET days without a second one."""
    out, since = np.zeros(rate.shape, bool), np.full(rate.shape[1], 99)
    for i, q in enumerate(rate):
        out[i] = (q >= limit) & (since >= QUIET)
        since = np.where(out[i], 0, since + 1)
    return out


def beside(p: np.ndarray) -> np.ndarray:
    """The days with a trigger, the day before and the day after."""
    out = p.copy()
    out[1:] |= p[:-1]
    out[:-1] |= p[1:]
    return out


def compare_rules(old: np.ndarray, new: np.ndarray, hit: np.ndarray, win: np.ndarray) -> dict[str, float]:
    """Both rules on the recorded avalanche days: share found, triggers, found per trigger, share of the samples of winters with more found."""
    d, u = np.nonzero(hit)
    a, b = beside(old)[d, u], beside(new)[d, u]
    winters = np.unique(win)
    more = np.array([(b.astype(int) - a)[win[d] == w].sum() for w in winters])
    draw = np.random.default_rng(29).integers(0, len(winters), (SAMPLES, len(winters)))
    return {
        "found_present": a.mean(), "found_new": b.mean(), "triggers_present": int(old.sum()), "triggers_new": int(new.sum()),
        "per_trigger_present": a.sum() / old.sum(), "per_trigger_new": b.sum() / new.sum(), "samples_more": (more[draw].sum(1) > 0).mean(),
    }  # fmt: skip


def damage_limit(r: Record, days: np.ndarray, rate: np.ndarray) -> float:
    """Limit of the rate that gives as many triggers as the present rule in Austria, from winters left out."""
    package = ROOT / "data/export/austria"
    height = pd.read_csv(package / "units.csv").mean_elevation_m.to_numpy()
    x = np.memmap(package / "forcing.f32", "<f4", "r").reshape(len(r.days), len(height), 6)
    old = present_rule(x[:, :, 0], (x[:, :, 1] + x[:, :, 2]) / 2, height >= 1200)[days]
    low, high = float(np.quantile(rate, 0.5)), float(rate.max())
    for _ in range(30):
        mid = (low * high) ** 0.5
        low, high = (mid, high) if above(rate, mid).sum() > old.sum() else (low, mid)
    new = np.zeros(old.shape, bool)
    new[:, r.units] = above(rate, high)
    hit = np.zeros(old.shape, bool)
    hit[:, r.units] = r.hit[days]
    print("damages, Austria, winters left out:", {k: round(float(v), 5) for k, v in compare_rules(old, new, hit, r.win[days]).items()})
    return high


# ---------------------------------------------------------------- interval of a winter (criterion R1b)

# Share of the avalanches of size 2 and more that a carefully kept inventory holds: 0.46 in January 2018, 0.82 in January 2019 (Hafner et al.
# 2021, The Cryosphere 15, 983, Davos). The scale of the test carries the mean of the two; a winter has any share between them.
REPORTED = (0.46, 0.82)
SNOW_VARIANCE = {"winter": 0.62265810, "storm": 2.20714210, "group": 1.59352147}  # of the snowfall in Austria, as `power` prints it
WIDEST = 20.0  # largest upper over lower end (geometric mean over the seven winters), from the invented records of `power`


def factors(variance: dict[str, float], rate: np.ndarray, group: np.ndarray, storm: np.ndarray, winter: np.ndarray, seed: int) -> np.ndarray:
    """Expected days by winter in SAMPLES draws of the clusters and the reported share (samples x winters)."""
    g = np.random.default_rng(seed)
    cell = pd.factorize(storm * 1000 + winter)[0]
    parts = np.zeros((cell.max() + 1, group.max() + 1))
    np.add.at(parts, cell, np.stack([np.bincount(group, x, group.max() + 1) for x in rate]))
    of = pd.Series(winter).groupby(cell).first().to_numpy()
    out = np.zeros((SAMPLES, winter.max() + 1))

    def gamma(v: float, size: tuple | int) -> np.ndarray:
        return g.gamma(1 / v, v, size)

    for i in range(SAMPLES):
        x = (parts * gamma(variance["group"], parts.shape)).sum(1) * gamma(variance["storm"], len(parts))
        share = g.uniform(*REPORTED, out.shape[1]) / np.mean(REPORTED)
        out[i] = np.bincount(of, x, out.shape[1]) * gamma(variance["winter"], out.shape[1]) * share
    return out


def intervals(draws: np.ndarray, expected: np.ndarray, size: float) -> tuple[np.ndarray, np.ndarray]:
    """Ends of the central 90 % interval of the avalanche days of every winter; one scale: all winters together hold `size` days."""
    count = np.random.default_rng(7).poisson(draws * size / expected.sum())
    low, high = np.quantile(count, [0.05, 0.95], axis=0)
    return low, high


def inside_and_width(seen: np.ndarray, expected: np.ndarray, draws: np.ndarray) -> tuple[int, float]:
    """Of the seven winters with the most days those inside their interval, and the geometric mean of upper over lower end."""
    great = np.argsort(-seen, kind="stable")[:7]
    low, high = (e[great] for e in intervals(draws, expected, seen.sum()))
    wide = np.log(np.maximum(high, 1) / np.maximum(low, 1))
    return int(((seen[great] >= low) & (seen[great] <= high)).sum()), float(np.exp(wide.mean()))


def likelihood(seen: np.ndarray, expected: np.ndarray, draws: np.ndarray) -> float:
    """Sum over the winters of the logarithm of the chance of the recorded number, at the scale of all winters."""
    m = np.maximum(draws * seen.sum() / expected.sum(), 1e-9)
    log = seen * np.log(m) - m - gammaln(seen + 1)
    top = log.max(0)
    return float((top + np.log(np.exp(log - top).mean(0))).sum())


def snow_rate(f: dict[str, np.ndarray], km2: np.ndarray) -> np.ndarray:
    """The comparison without a model: three-day snowfall times release terrain."""
    return f["snow_3d"].astype("f8") * (km2 / 20.0) ** 1.2


def power(records: int = 500, size: int = 900) -> None:
    """How often the right law and laws without skill meet R1 and R1b on invented records of South Tyrol; no real record is read.
    `size`: avalanche days in the 19 winters, the order that 1,292 dated avalanches allow."""
    law = json.loads((FROZEN / "release.json").read_text())
    r = Record()
    share = r.completeness(snow_rate(r.table, r.km2[r.unit]), np.ones(len(r.y), bool))
    v_snow = clusters(r, snow_rate(r.table, r.km2[r.unit]) * share[r.decade, r.unit_province] * r.weight)
    del r
    s = south_tyrol(range(2008, 2027))
    f = release_features(s["units"], s["days"], s["km2"], range(1994, 2027))
    use = s["use"]
    rates = {"law": rate_of(law, {k: v.astype("f8") for k, v in f.items()}, s["km2"])[use], "snowfall": snow_rate(f, s["km2"])[use]}
    rates["snowfall, spread of the law"] = rates["snowfall"]
    rates["no skill"] = np.repeat(rates["law"].mean(0)[None], use.sum(), 0)
    variance = {"law": law["variance"], "snowfall": v_snow, "no skill": law["variance"], "snowfall, spread of the law": law["variance"]}
    print("variance of the clusters", variance)
    winter = s["win"][use] - 2008
    storm = np.nonzero(use)[0] // STORM
    group = pd.factorize(s["group"].loc[s["unit"]])[0]
    expected = {k: np.bincount(winter, v.sum(1), 19) for k, v in rates.items()}
    draws = {k: factors(variance[k], v, group, storm, winter, 11) for k, v in rates.items()}
    for source in ("law", "snowfall"):
        # Records of the law itself, and of a world in which the snowfall is the law.
        truth = factors(variance[source], rates[source], group, storm, winter, 12)[:records]
        seen = np.random.default_rng(14).poisson(truth * size / expected[source].sum())
        print(f"--- {records} records drawn from: {source}")
        chance = {k: np.array([likelihood(x, expected[k], draws[k]) for x in seen]) for k in rates}
        for k in rates:
            q = np.array([within_two(x, expected[k], draws[k]) for x in seen])
            n, w = np.array([inside_and_width(x, expected[k], draws[k]) for x in seen]).T
            best = np.all([chance[k] > chance[j] for j in rates if j not in (k, "snowfall, spread of the law" if k == "snowfall" else "")], 0)
            met = (n >= 5) & (w <= WIDEST) & best
            print(f"{k:27s} R1, winters of 7: {np.bincount(q, minlength=8) / records}, met {(q >= 5).mean():.3f}")
            print(f"{'':27s} inside, of 7: {np.bincount(n.astype(int), minlength=8) / records}, a {(n >= 5).mean():.3f}; width {np.quantile(w, [0.05, 0.5, 0.95]).round(1)}, "
                  f"b {(w <= WIDEST).mean():.3f}; c {best.mean():.3f}; R1b {met.mean():.3f}")  # fmt: skip


def within_two(seen: np.ndarray, expected: np.ndarray, draws: np.ndarray) -> int:
    """R1: great winters whose median draw lies within a factor of 2, with the scale of the other winters."""
    great = np.argsort(-seen, kind="stable")[:7]
    rest = np.setdiff1d(range(len(seen)), great)
    ratio = np.median(draws[:, great], 0) * seen[rest].sum() / expected[rest].sum() / np.maximum(seen[great], 1)
    return int(((ratio >= 0.5) & (ratio <= 2)).sum())


# ---------------------------------------------------------------- tests


def south_tyrol(win: range) -> dict:
    """Squares of South Tyrol: weather, means of the model, release terrain, groups. No record."""
    days = pd.to_datetime((LOGS / "st/pkg/dates.txt").read_text().split())
    ids = pd.read_csv(LOGS / "st/tab/regions.csv").id.tolist()
    regions, units, table = means_of(LOGS / "st/m.f32", len(ids))
    keep = (table.km2 > 2).to_numpy()
    winter, month, _ = calendar(days)
    use = np.isin(month, MONTHS) & np.isin(winter, list(win))
    cells = pd.read_csv(LOGS / "st/tab/region_cells.csv")
    main = cells.groupby(["unit", "region"]).km2.sum().reset_index().sort_values("km2").groupby("unit").region.last()
    return {"days": days, "ids": ids, "regions": regions, "units": np.asarray(units[:, keep]), "unit": table.unit.to_numpy()[keep],
            "km2": table.km2.to_numpy()[keep], "win": winter, "use": use, "group": main}  # fmt: skip


def register(s: dict) -> np.ndarray:
    """Days and squares with a dated avalanche of the register of South Tyrol; the day is in the code of the event."""
    g = gpd.read_file(LOGS / "raw/laka/Events.json").to_crs(3035)
    code = g.EVENT_CODE.astype(str).str.extract(r"^\d{5}(\d{8})")[0]
    g = g[code.notna()]
    day = pd.to_datetime(code[code.notna()], format="%Y%m%d", errors="coerce")
    head = json.loads((LOGS / "st/labels/labels.json").read_text())
    labels = np.fromfile(LOGS / "st/labels/labels.bin", "<u4").reshape(head["rows"], head["cols"])
    t, c = head["transform"], g.geometry.centroid
    row, col = np.floor((c.y - t[3]) / t[5]).astype(int), np.floor((c.x - t[0]) / t[1]).astype(int)
    inside = row.between(0, head["rows"] - 1) & col.between(0, head["cols"] - 1) & day.notna()
    unit = labels[row[inside], col[inside]]
    at = pd.Series(range(len(s["unit"])), s["unit"])
    d = s["days"].get_indexer(day[inside])
    good = (d >= 0) & pd.Series(unit).isin(s["unit"]).to_numpy()
    hit = np.zeros((len(s["days"]), len(s["unit"])), bool)
    hit[d[good], at[unit[good]]] = True
    print(f"register: {len(code)} avalanches, {day.notna().sum()} with a day, {good.sum()} in the squares and days, {hit[s['use']].sum()} square days")
    return hit


def verdict(name: str, ok: bool, text: str) -> bool:
    print(f"{name}: {'PASS' if ok else 'FAIL'}: {text}")
    return ok


def test_release() -> None:
    law = frozen("release")
    s = south_tyrol(range(2008, 2027))
    f = release_features(s["units"], s["days"], s["km2"], range(1994, 2027))
    rate = rate_of(law, {k: v.astype("f8") for k, v in f.items()}, s["km2"])
    hit = register(s)
    last = s["win"][(hit.any(1)) & s["use"]].max()
    winters = np.arange(2008, last + 1)
    use = s["use"] & (s["win"] <= last)
    w, q, y = s["win"][use], rate[use], hit[use]
    snow = f["snow_3d"][use].astype("f8")
    seen = np.array([y[w == k].sum() for k in winters])
    expected = np.array([q[w == k].sum() for k in winters])
    great = np.argsort(-seen, kind="stable")[:7]
    rest = np.setdiff1d(range(len(winters)), great)
    scale = seen[rest].sum() / expected[rest].sum()
    draws = drawn(law, s, use, rate * scale, winters)
    middle, low, high = np.quantile(draws, [0.5, 0.05, 0.95], axis=0)
    print(f"scale {scale:.3f}")
    print(pd.DataFrame({"winter": winters, "record": seen, "expected": (scale * expected).round(1), "median": middle, "5 %": low, "95 %": high}).to_string(index=False))
    ratio = middle[great] / np.maximum(seen[great], 1)
    index = s["win"][use] - 2008, np.nonzero(use)[0] // STORM, pd.factorize(s["group"].loc[s["unit"]])[0]
    laws = {"law": q, "snowfall": snow_rate({"snow_3d": snow}, s["km2"]), "no skill": np.repeat(q.mean(0)[None], len(q), 0)}
    of = {k: np.bincount(index[0], v.sum(1), len(winters)) for k, v in laws.items()}
    chance = {}
    for k, v in laws.items():
        for spread_of in ("law", "snowfall"):
            chance[k, spread_of] = likelihood(seen, of[k], factors(law["variance"] if spread_of == "law" else SNOW_VARIANCE, v, index[2], index[1], index[0], 11))
    own = factors(law["variance"], q, index[2], index[1], index[0], 11)
    n_inside, wide = inside_and_width(seen, of["law"], own)
    low_b, high_b = intervals(own, of["law"], seen.sum())
    print("R1b, intervals of the great winters", {int(winters[g]): (int(seen[g]), int(low_b[g]), int(high_b[g])) for g in great})
    rivals = {"snowfall": chance["snowfall", "snowfall"], "snowfall, spread of the law": chance["snowfall", "law"], "no skill": chance["no skill", "law"]}
    best = all(chance["law", "law"] > v for v in rivals.values())
    inside = ((seen >= low) & (seen <= high)).sum()
    one = np.ones(y.size)
    score = {"law": q, "snow": snow, "snow and terrain": snow * s["km2"] ** 1.2}
    areas = {k: curve(y.ravel().astype(float), v.ravel(), one) for k, v in score.items()}
    better = {k: samples_curve(y, q, v, w, winters) for k, v in score.items() if k != "law"}
    total_snow = np.array([snow[w == k].max(0).mean() for k in winters])
    ranks = spearmanr(expected, seen)[0], spearmanr(total_snow, seen)[0]
    verdict("R1 (reported, does not decide)", ((ratio >= 0.5) & (ratio <= 2)).sum() >= 5, f"{((ratio >= 0.5) & (ratio <= 2)).sum()} of 7: {dict(zip(winters[great].tolist(), ratio.round(2).tolist(), strict=True))}")  # fmt: skip
    ok = [
        verdict("R1b", n_inside >= 5 and wide <= WIDEST and best, f"{n_inside} of 7 inside, width {wide:.1f}, logarithm of the chance {chance['law', 'law']:.1f} against {({k: round(v, 1) for k, v in rivals.items()})}"),
        verdict("R2", inside >= np.ceil(16 / 19 * len(winters)), f"{inside} of {len(winters)} winters within the 90 % spread"),
        verdict("R3", all(b >= 0.95 for b in better.values()), f"areas {({k: round(v, 4) for k, v in areas.items()})}, samples with a larger area {better}"),
        verdict("R4", ranks[0] > ranks[1], f"rank correlation of the winters {ranks[0]:.3f}, largest snowfall {ranks[1]:.3f}"),
    ]  # fmt: skip
    print("release", "PASS" if all(ok) else "FAIL")


def drawn(law: dict, s: dict, use: np.ndarray, rate: np.ndarray, winters: np.ndarray) -> np.ndarray:
    """Avalanche days by winter in 2,000 draws with the clusters of the law (samples x winters)."""
    g = np.random.default_rng(13)
    group = pd.factorize(s["group"].loc[s["unit"]])[0]
    v, day = law["variance"], np.nonzero(use)[0]
    storm = pd.factorize(day // STORM)[0]
    out = np.zeros((SAMPLES, len(winters)))

    def gamma(variance: float, size: tuple | int) -> np.ndarray:
        return g.gamma(1 / variance, variance, size)

    for i in range(SAMPLES):
        factor = gamma(v["storm"], storm.max() + 1)[storm][:, None] * gamma(v["group"], (storm.max() + 1, group.max() + 1))[storm][:, group]
        k = g.random((len(day), len(group))) < 1 - np.exp(-rate[day] * factor * gamma(v["winter"], len(winters))[s["win"][day] - winters[0]][:, None])
        out[i] = np.bincount(s["win"][day] - winters[0], k.sum(1), len(winters))
    return out


def samples_curve(y: np.ndarray, a: np.ndarray, b: np.ndarray, win: np.ndarray, winters: np.ndarray) -> float:
    """Share of the samples of whole winters in which `a` has the larger area under the curve than `b`."""
    n = len(winters)

    def pairs(score: np.ndarray) -> np.ndarray:
        """Won pairs of the avalanche days of one winter and the other days of another."""
        others = [np.sort(score[win == k][~y[win == k]]) for k in winters]
        won = np.zeros((n, n))
        for i, k in enumerate(winters):
            x = score[win == k][y[win == k]]
            for j, o in enumerate(others):
                won[i, j] = (np.searchsorted(o, x, "left") + np.searchsorted(o, x, "right")).sum() / 2
        return won

    draw = np.random.default_rng(29).multinomial(n, np.ones(n) / n, SAMPLES)
    won = pairs(a) - pairs(b)
    return float((np.einsum("si,ij,sj->s", draw, won, draw) > 0).mean())


def test_damage() -> None:
    law = frozen("release")
    s = south_tyrol(range(2008, 2027))
    f = release_features(s["units"], s["days"], s["km2"], range(1994, 2027))
    rate = rate_of(law, {k: v.astype("f8") for k, v in f.items()}, s["km2"])
    hit = register(s)
    use = s["use"] & (s["win"] <= s["win"][hit.any(1) & s["use"]].max())
    n = int(pd.read_csv(LOGS / "st/inputs/unit_points.csv").unit.max()) + 1
    height = pd.read_csv(LOGS / "st/pkg/units.csv").mean_elevation_m.to_numpy()[:n]
    x = np.memmap(LOGS / "st/pkg/forcing.f32", "<f4", "r").reshape(len(s["days"]), -1, 6)[:, :n]
    old = present_rule(x[:, :, 0], (x[:, :, 1] + x[:, :, 2]) / 2, height >= 1200)[use]
    new, seen = np.zeros(old.shape, bool), np.zeros(old.shape, bool)
    new[:, s["unit"]] = above(rate, law["damage_limit"])[use]
    seen[:, s["unit"]] = hit[use]
    r = compare_rules(old, new, seen, s["win"][use])
    print({k: round(float(v), 5) for k, v in r.items()})
    ok = [
        verdict("S1", r["samples_more"] >= 0.95, f"found {r['found_new']:.4f} against {r['found_present']:.4f}, more in {r['samples_more']:.3f} of the samples"),
        verdict("S2", r["triggers_new"] <= 1.1 * r["triggers_present"] and r["per_trigger_new"] >= r["per_trigger_present"], f"triggers {r['triggers_new']} against {r['triggers_present']}"),
    ]  # fmt: skip
    print("damages", "PASS" if all(ok) else "FAIL")


def spells(on: np.ndarray) -> list[tuple[int, int]]:
    """First and last day of the closures; a pause of up to three days is one closure."""
    d = np.nonzero(on)[0]
    return [(int(g[0]), int(g[-1])) for g in np.split(d, np.nonzero(np.diff(d) > 3)[0] + 1)] if len(d) else []


def test_closures(file: Path) -> None:
    """`file`: `begin,end` (dates) of the recorded closures, typed from the document."""
    law = frozen("release")
    days = pd.date_range("1950-01-02", periods=27027)
    win, month, _ = calendar(days)
    _, means, table = means_of(LOGS / "susten/m.f32", 1)
    record = pd.read_csv(file, parse_dates=["begin", "end"])
    first, last = win[days.get_loc(record.begin.min())], win[days.get_loc(record.begin.max())]
    winters = np.arange(first, last + 1)
    f = release_features(np.asarray(means), days, table.km2.to_numpy(), range(1988, 2011))
    rate = rate_of(law, {k: v.astype("f8") for k, v in f.items()}, table.km2.to_numpy())[:, 0]
    use = np.isin(month, MONTHS) & np.isin(win, winters)
    on = np.zeros(len(days), bool)
    for a, b in zip(record.begin, record.end, strict=True):
        on[days.get_loc(a.normalize()) : days.get_loc(b.normalize()) + 1] = True
    closed = spells(on & use)
    result = {}
    for name, score in (("law", rate), ("snow", f["snow_3d"][:, 0])):
        limits = np.unique(np.quantile(score[use], np.linspace(0.8, 0.9999, 3000)))
        count = np.array([len(spells((score >= h) & use)) for h in limits])
        limit = limits[int(np.argmin(np.abs(count - len(closed))))]
        found = spells((score >= limit) & use)
        hit = np.array([any(a - 1 <= c <= b + 1 for a, b in found) for c, _ in closed])
        wrong = sum(not any(a - 1 <= d and c <= b + 1 for c, d in closed) for a, b in found)
        by = [np.array([sum(win[x[0]] == k for x in v) for k in winters]) for v in (found, closed)]
        result[name] = {"hit": hit, "wrong": wrong, "rank": float(spearmanr(*by)[0]), "n": len(found), "limit": float(limit)}
        print(name, {k: v for k, v in result[name].items() if k != "hit"}, "found", int(hit.sum()), "of", len(closed))
    a, b = result["law"], result["snow"]
    more = np.array([(a["hit"].astype(int) - b["hit"])[[win[c] == k for c, _ in closed]].sum() for k in winters])
    draw = np.random.default_rng(29).integers(0, len(winters), (SAMPLES, len(winters)))
    share = float((more[draw].sum(1) > 0).mean())
    ok = [
        verdict("C1", a["hit"].sum() > b["hit"].sum() and share >= 0.8, f"{a['hit'].sum()} against {b['hit'].sum()} of {len(closed)}, more in {share:.3f} of the samples"),
        verdict("C2", a["wrong"] <= b["wrong"], f"alarms without a closure {a['wrong']} against {b['wrong']}"),
        verdict("C3", a["rank"] >= b["rank"], f"rank correlation {a['rank']:.3f} against {b['rank']:.3f}"),
    ]  # fmt: skip
    print("closures", "PASS" if all(ok) else "FAIL")


def ratings(folders: list[Path], days: pd.DatetimeIndex, ids: list[str]) -> np.ndarray:
    """Highest level by day and region of South Tyrol, 4 for 4 and 5, 0 without one; a coarser or finer code of a region counts for it."""
    out = np.zeros((len(days), len(ids)), int)
    for i, day in enumerate(days):
        path = next((f for d in folders if (f := d / f"{day.date()}.json").exists()), None)
        if path is None:
            continue
        given = json.loads(path.read_text())["maxDangerRatings"]
        given = {k: int(v) for k, v in given.items() if k.startswith("IT-32-BZ") and ":" not in k and v and v > 0}
        for j, region in enumerate(ids):
            near = [v for k, v in given.items() if k == region or region.startswith(f"{k}-") and len(k) > 8]
            near = near or [v for k, v in given.items() if k.startswith(f"{region}-")]
            out[i, j] = min(max(near, default=0), 4)
    return out


def test_level(folders: list[Path]) -> None:
    laws = frozen("level")
    s = south_tyrol(range(2019, 2027))
    use = s["use"] & np.asarray(s["days"] >= "2018-12-01")
    record = ratings(folders, s["days"][use], s["ids"])
    old = np.fromfile(LOGS / "st/d.f32.levels", "u1").reshape(-1, len(s["ids"]))[use].astype(int)
    around = kernel(places([LOGS / "raw/st-eaws/IT-32-BZ.geojson"], s["ids"]), region_km2(LOGS / "st/tab", len(s["ids"])))
    x = level_table(np.asarray(s["regions"]), s["days"], around, np.repeat(use[:, None], len(s["ids"]), 1))
    win = s["win"][use]
    new = np.zeros(old.shape, int)
    x = x.reshape(*old.shape, -1)
    for w in np.unique(win):
        new[win == w] = level_of(laws["laws"][str(w)], x[win == w].reshape(-1, x.shape[-1])).reshape(-1, old.shape[1])
    rated = record > 0
    print("region days by winter", {int(w): int(rated[win == w].sum()) for w in np.unique(win)})

    def share(ok: np.ndarray, of: np.ndarray) -> float:
        return float(ok[of].mean()) if of.any() else float("nan")

    figures = {}
    for name, p in (("present", old), ("new", new)):
        four = p == 4
        figures[name] = {
            "same": share(p == record, rated), "within one": share(abs(p - record) <= 1, rated),
            **{f"level {k}": share(p == k, rated) for k in (1, 2, 3, 4)}, "3 or 4": share(p >= 3, rated),
            "found 3 or 4": share(p >= 3, rated & (record >= 3)), "found 4": share(four, rated & (record == 4)),
            "false 4": share(record != 4, rated & four), "same by winter": [round(share(p == record, rated & (win == w)[:, None]), 3) for w in np.unique(win)],
        }  # fmt: skip
    figures["bulletin"] = {f"level {k}": share(record == k, rated) for k in (1, 2, 3, 4)} | {"3 or 4": share(record >= 3, rated)}
    print(pd.DataFrame(figures).to_string())
    a, b, c = figures["new"], figures["present"], figures["bulletin"]
    count = blind.samples(s["days"][use])
    gain = count @ (((new == record) & rated).sum(1) - ((old == record) & rated).sum(1))
    four = rated & (record == 4)
    gain4 = count @ ((four & (new == 4)).sum(1) - (four & (old == 4)).sum(1))
    off_old, off_new = abs(b["3 or 4"] - c["3 or 4"]), abs(a["3 or 4"] - c["3 or 4"])
    first = [
        verdict("L1", a["same"] >= b["same"] + 0.01 and (gain > 0).mean() >= 0.9, f"{a['same']:.3f} against {b['same']:.3f}, more in {(gain > 0).mean():.3f} of the samples"),
        verdict("L2", off_new <= (off_old * 2 / 3 if off_old >= 0.02 else off_old + 0.01), f"share of level 3 and 4 off by {off_new:.3f} against {off_old:.3f}"),
        verdict("L3", a["found 3 or 4"] >= b["found 3 or 4"] - 0.05, f"{a['found 3 or 4']:.3f} against {b['found 3 or 4']:.3f}"),
    ]  # fmt: skip
    print("levels 1 to 3", "PASS" if all(first) else "FAIL")
    enough = four.sum() >= 60 and four.any(1).sum() >= 4
    good = a["found 4"] >= b["found 4"] + 0.05 and (gain4 > 0).mean() >= 0.8 and not a["false 4"] > b["false 4"]
    verdict(
        "L4",
        bool(enough and good),
        f"{int(four.sum())} region days on {int(four.any(1).sum())} days; found {a['found 4']:.3f} against {b['found 4']:.3f}, more in {(gain4 > 0).mean():.3f} of the samples; false {a['false 4']:.3f} against {b['false 4']:.3f}",
    )


# ---------------------------------------------------------------- main


def rounded(x):
    if isinstance(x, float):
        return float(f"{x:.9g}")
    if isinstance(x, dict):
        return {k: rounded(v) for k, v in x.items()}
    return [rounded(v) for v in x] if isinstance(x, list) else x


def fit(part: str) -> None:
    FROZEN.mkdir(parents=True, exist_ok=True)
    law = fit_level() if part == "level" else fit_all_release()
    file = FROZEN / f"{part}.json"
    file.write_text(json.dumps(rounded(json.loads(json.dumps(law, default=float))), separators=(",", ":")) + "\n")
    print(file.relative_to(ROOT), hashlib.sha256(file.read_bytes()).hexdigest())


def frozen(part: str) -> dict:
    file = FROZEN / f"{part}.json"
    if hashlib.sha256(file.read_bytes()).hexdigest() != LAWS.get(part):
        raise SystemExit(f"{file} is not the frozen law")
    return json.loads(file.read_text())


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="step", required=True)
    sub.add_parser("fit").add_argument("part", choices=["level", "release"])
    sub.add_parser("power")
    p = sub.add_parser("test")
    p.add_argument("part", choices=["release", "damage", "closures", "level"])
    p.add_argument("--closures", type=Path, default=LOGS / "raw/uri/closures.csv")
    p.add_argument("--ratings", type=Path, nargs="+", default=[LOGS / f"raw/{k}" for k in ("st-ratings", "eaws-ratings-2025", "eaws-ratings-2026")])
    args = parser.parse_args()
    if args.step == "fit":
        fit(args.part)
    elif args.step == "power":
        power()
    elif args.part == "closures":
        test_closures(args.closures)
    elif args.part == "level":
        test_level(args.ratings)
    else:
        {"release": test_release, "damage": test_damage}[args.part]()


if __name__ == "__main__":
    main()
