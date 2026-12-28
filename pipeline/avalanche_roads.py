"""Laws for avalanches that close roads and that damage them, fitted on every spent record together, and their tests on Norwegian roads.

Protocol and criteria: docs/research/avalanche.md, section 35. `rows` samples the spent records (event cadastre of Austria, register of South
Tyrol, Sustenstrasse, British Columbia, slides on Norwegian roads before July 2018), `fit` writes the laws to docs/research/avalanche-2026c/,
`power` tries the criteria on invented records, `test` reads the slides from July 2018 on, once. Records: section 34.

Usage: uv run --project pipeline --with scikit-learn==1.10.0 python -I pipeline/avalanche_roads.py rows no|at|st|su|bc
       ... avalanche_roads.py left-out|fit|power
       uv run --project pipeline python -I pipeline/avalanche_roads.py test closed|damage
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import re
import resource
from pathlib import Path

import numpy as np
import pandas as pd
from scipy.optimize import minimize
from scipy.stats import spearmanr

ROOT = Path(__file__).resolve().parent.parent


def _module(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / f"pipeline/{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


af = _module("avalanche_forest")
LOGS = ROOT / "data/logs/avalanche-15"
OUT = ROOT / "docs/research/avalanche-2026c"
NO, BC = af.LOGS / "no", af.LOGS / "bc-day"
PARTS = ("south", "middle", "north")
DAYS = ROOT / "data/processed/austria/avalanche-2026/package/dates.txt"
SLIDES = {
    "dev": "109941b4b38493f63ce3da1f0609c535702803c6c17e2a8d40b33eca476df88e",
    "sealed": "4fc9963837e5b74e9868c8f00e9799b8401b54b0a9236c64e5dbe454c32c52d8",
    "columbia": "1697fa3ff242a42fd6a8e6843c34a9c0e57009f214d5f305c1cfa24facbaa8a4",
}
# SHA-256 of the frozen laws; the test refuses other ones.
LAWS = {
    "closures": "a408420c0087e20bc89188fe75e4054a7a0abe0506b4bc456ab087bb311bc5e4",
    "closed": "607d5d31e8bc5f8798f191c2d64327a3915599338ae70d177cf3bc438f258546",
    "damage": "f74ddc33a546f140e347bdb876506e9cd3adfb849c5387b2a2f82644bdfa5077",
}
NAMES = sorted(set(af.TREES + af.LINE + af.COUNTRY))
LINE, TREES = af.LINE + af.COUNTRY, af.TREES + af.COUNTRY
SETS = ("no", "at", "st", "su", "bc")
DEV, TEST = (1994, 2018), (2019, 2026)
RECENT = 2009  # first winter of the scale of the Norwegian record
HARM = ("Vesentlige skader", "Skade på bru", "Skade på rekkverk", "Skade på vegdekke/vegkropp", "Skade på drenering")
QUIET = {"closed": 3, "damage": 2}  # days without a second alarm at a place
SAMPLES = 2000


# ---------------------------------------------------------------- records

_whole = af.release_features


def release_features(means: np.ndarray, days: pd.DatetimeIndex, km2: np.ndarray, winters: range, block: int = 80) -> dict[str, np.ndarray]:
    """As avalanche_forest.release_features, in blocks of places: a tenth of the memory, the same numbers."""
    parts = []
    for a in range(0, len(km2), block):
        f = _whole(np.array(means[:, a : a + block]), days, km2[a : a + block], winters)
        parts.append({k: v for k, v in f.items() if not k.startswith("mean_")})
    f = {k: np.concatenate([p.pop(k) for p in parts], 1) for k in list(parts[0])}
    for n in ("t3", "t15", "t30", "snow_3d"):
        f[f"mean_{n}"] = np.repeat(((f[n] @ km2) / km2.sum())[:, None], len(km2), 1).astype("f4")
    return f


af.release_features = release_features


def parts_of(m: dict) -> range:
    return range(int(m["part"].max()) + 1)


def slides(name: str) -> pd.DataFrame:
    """Snow avalanches and slush flows on Norwegian roads (NVDB, type 445): day, middle of the stretch, full closure, damage to the road."""
    file = LOGS / f"nvdb/{name}.json"
    if hashlib.sha256(file.read_bytes()).hexdigest() != SLIDES[name]:
        raise SystemExit(f"{file} is not the file of the protocol")

    def middle(wkt: str) -> tuple[float, float]:
        p = re.findall(r"(-?[\d.]+) (-?[\d.]+)(?: -?[\d.]+)?", wkt)
        return tuple(float(v) for v in p[len(p) // 2]) if p else (np.nan, np.nan)

    q = pd.DataFrame(json.loads(file.read_text()))
    q["x"], q["y"] = zip(*(middle(w) for w in q.wkt), strict=True)
    q["day"] = pd.to_datetime(q["Skred dato"], errors="coerce")
    q["closed"] = q["Stengning"] == "Stengt for all trafikk"
    q["damage"] = np.any([q[k] == "Ja" for k in HARM if k in q], 0)
    return q


def norway(first: int, last: int) -> tuple[dict, dict]:
    """Features (days November to April x squares) and facts of the squares; no record."""
    days = pd.to_datetime(DAYS.read_text().split())
    win, month, _ = af.calendar(days)
    use = np.isin(month, af.MONTHS) & (win >= first) & (win <= last)
    f, m, groups = {k: [] for k in NAMES}, {k: [] for k in ("km2", "part", "group", "x", "y", "damage", "closed")}, 0
    for i, part in enumerate(PARTS):
        ids = pd.read_csv(NO / part / "tab/regions.csv").id.tolist()
        _, means, table = af.means_of(NO / part / "m.f32", len(ids))
        keep = (table.km2 > 2).to_numpy()
        unit, km2 = table.unit.to_numpy()[keep], table.km2.to_numpy()[keep]
        own = release_features(np.asarray(means[:, keep]), days, km2, range(1994, 2019))
        for k in NAMES:
            f[k].append(own[k][use])
        x = np.memmap(NO / part / "pkg/forcing.f32", "<f4", "r").reshape(len(days), -1, 6)[:, unit]
        # The rules of the game without their limit of height: 50 mm for damages, 95 mm for closures.
        warm = (x[:, :, 1] + x[:, :, 2]) / 2
        damage = af.present_rule(x[:, :, 0], warm, np.ones(len(unit), bool))[use]
        af.QUIET = QUIET["closed"]
        closed = af.above(af.total(np.where(warm < 1, x[:, :, 0], 0.0), 3), 95.0)[use]
        main = pd.read_csv(NO / part / "tab/region_cells.csv").groupby("unit").region.first()
        squares = pd.read_csv(NO / part / "squares.csv").set_index("unit").loc[unit]
        facts = (km2, np.full(len(unit), i), main.loc[unit].to_numpy() + groups, squares.x.to_numpy(), squares.y.to_numpy(), damage, closed)
        for k, v in zip(m, facts, strict=True):
            m[k].append(v)
        groups += len(ids)
    f = {k: np.concatenate(v, 1) for k, v in f.items()}
    m = {k: np.concatenate(v, 1 if k in QUIET else 0) for k, v in m.items()}
    # Valleys: blocks of 50 km.
    m["valley"] = pd.factorize(m["part"] * 10**6 + (m["x"] // 5) * 1000 + m["y"] // 5)[0]
    return f, m | {"days": days[use], "day": np.nonzero(use)[0], "win": win[use]}


def columbia(first: int, last: int) -> tuple[dict, dict]:
    """The same for the lines of British Columbia with at least 2 km2 of release terrain; parts: coast and interior."""
    days = pd.to_datetime(DAYS.read_text().split())
    win, month, _ = af.calendar(days)
    use = np.isin(month, af.MONTHS) & (win >= first) & (win <= last)
    lines = pd.read_csv(af.LOGS / "bc/lines.csv", dtype={"hwy": str})
    _, means, table = af.means_of(BC / "m.f32", len(pd.read_csv(BC / "tab/regions.csv")))
    keep = (table.km2 > 2).to_numpy()
    lines, km2 = lines.loc[table.unit[keep]], table.km2.to_numpy()[keep]
    f = release_features(np.asarray(means[:, keep]), days, km2, range(1994, 2027))
    f = {k: v[use] for k, v in f.items()}
    f |= {f"mean_{k}": f[k] for k in ("t3", "t15", "t30", "snow_3d")}  # every line lies in a country of its own
    af.QUIET = QUIET["closed"]
    line = (lines.hwy + "|" + lines.lat0.astype(str) + "|" + lines.lon0.astype(str)).to_numpy()
    m = {"km2": km2, "part": (lines.lon.to_numpy() > -122.5).astype(int), "group": pd.factorize((lines.lat0 // 2) * 1000 + lines.lon0 // 3)[0], "valley": np.arange(len(km2)), "line": line,
         "closed": af.above(f["snow_3d"], 95.0), "days": days[use], "day": np.nonzero(use)[0], "win": win[use]}  # fmt: skip
    return f, m


def begun(name: str, m: dict) -> np.ndarray:
    """Days and lines on which a closure begins (DriveBC); pauses of up to three days are one closure. `new`: sealed, winters 2019/20 to 2023/24."""
    if name == "new":
        file = LOGS / "bc/sealed.csv"
        if hashlib.sha256(file.read_bytes()).hexdigest() != SLIDES["columbia"]:
            raise SystemExit(f"{file} is not the file of the protocol")
        q = pd.read_csv(file, parse_dates=["start"])
    else:
        q = pd.concat([pd.read_csv(af.LOGS / f"bc/closures_{h}.csv", parse_dates=["start"]) for h in ("fit", "test")])
    out = np.zeros((len(m["day"]), len(m["km2"])), bool)
    for j, line in enumerate(m["line"]):
        d = m["days"].get_indexer(q[q.line == line].start.dt.normalize())
        last = -9
        for k in np.unique(d[d >= 0]):
            if m["day"][k] - last > 3:
                out[k, j] = True
            last = m["day"][k]
    return out


def recorded(q: pd.DataFrame, m: dict) -> dict[str, np.ndarray]:
    """Days and squares with a slide, a full closure, a damage."""
    at = {(int(a), int(b)): j for j, (a, b) in enumerate(zip(m["x"], m["y"], strict=True))}
    d = m["days"].get_indexer(q.day)
    u = np.array([at.get((int(a // 1e4), int(b // 1e4)), -1) if np.isfinite(a) else -1 for a, b in zip(q.x, q.y, strict=True)])
    out = {}
    for k, good in {"any": True, "closed": q.closed, "damage": q.damage}.items():
        out[k] = np.zeros((len(m["day"]), len(m["km2"])), bool)
        i = (d >= 0) & (u >= 0) & good
        out[k][d[i], u[i]] = True
    return out


def rows(name: str) -> None:
    """All recorded days, all days with 30 mm in three days and a share of the others."""
    if name in ("no", "late"):
        f, m = norway(*(DEV if name == "no" else TEST))
        hits, win, day, km2, group, part, share = recorded(slides("dev" if name == "no" else "sealed"), m), m["win"], m["day"], m["km2"], m["group"], m["part"], 0.05
    elif name == "at":
        r = af.Record()
        f, hits, win, day, km2, group, part, share = r.cold, {"any": r.hit[r.use]}, r.win[r.use], np.nonzero(r.use)[0], r.km2, pd.factorize(np.array([n[:8] for n in r.region]))[0], r.province, 0.04
    elif name == "st":
        s = af.south_tyrol(range(2008, 2027))
        u = s["use"]
        f = {k: v[u] for k, v in release_features(s["units"], s["days"], s["km2"], range(1994, 2027)).items()}
        hits, win, day, km2, group, part, share = {"any": af.register(s)[u]}, s["win"][u], np.nonzero(u)[0], s["km2"], pd.factorize(s["group"].loc[s["unit"]])[0], np.zeros(len(s["km2"]), int), 0.1
    elif name == "su":
        days = pd.date_range("1950-01-02", periods=27027)
        w, month, _ = af.calendar(days)
        _, means, t = af.means_of(af.LOGS / "susten/m.f32", 1)
        u = np.isin(month, af.MONTHS) & (w >= 1994) & (w <= 2014)
        f = {k: v[u] for k, v in release_features(np.asarray(means), days, t.km2.to_numpy(), range(1988, 2011)).items()}
        on = np.zeros((len(days), 1), bool)
        on[days.get_indexer(pd.read_csv(af.LOGS / "raw/uri/closures.csv", parse_dates=["begin"]).begin.dt.normalize()), 0] = True
        hits, win, day, km2, group, part, share = {"any": on[u]}, w[u], np.nonzero(u)[0], t.km2.to_numpy(), np.zeros(1, int), np.zeros(1, int), 1.0
    else:
        days = pd.to_datetime(DAYS.read_text().split())
        w, month, _ = af.calendar(days)
        u = np.isin(month, af.MONTHS) & (w >= 2007) & (w <= 2018)
        lines = pd.read_csv(af.LOGS / "bc/lines.csv", dtype={"hwy": str})
        names = (lines.hwy + "|" + lines.lat0.astype(str) + "|" + lines.lon0.astype(str)).to_numpy()
        _, means, t = af.means_of(BC / "m.f32", len(pd.read_csv(BC / "tab/regions.csv")))
        km2 = t.km2.to_numpy()
        # Every line lies in a country of its own: the means of the country are those of the line.
        f = release_features(np.asarray(means), days, km2, range(1994, 2027))
        f |= {f"mean_{k}": f[k] for k in ("t3", "t15", "t30", "snow_3d")}
        record = pd.concat([pd.read_csv(af.LOGS / f"bc/closures_{h}.csv", parse_dates=["start"]) for h in ("fit", "test")])
        on = np.zeros((len(days), len(t)), bool)
        for j, x in enumerate(t.unit):
            on[days.get_indexer(record[record.line == names[x]].start.dt.normalize()), j] = True
        keep = on[u].sum(0) >= 5
        f = {k: f[k][u][:, keep] for k in NAMES}
        hits, win, day, km2, group, part, share = {"any": on[u][:, keep]}, w[u], np.nonzero(u)[0], km2[keep], np.arange(keep.sum()), np.arange(keep.sum()), 0.3
    much = hits["any"] | (f["snow_3d"] >= 30)
    pick = much | (np.random.default_rng(1).random(much.shape) < share)
    d, u = np.nonzero(pick)
    x = np.stack([np.asarray(f[k])[pick] for k in NAMES], 1).astype("f4")
    y = np.stack([h[pick] for h in hits.values()], 1)
    np.savez(LOGS / f"rows_{name}.npz", X=x, Y=y, cols=list(hits), weight=np.where(much, 1, 1 / share)[pick], winter=win[d], day=day[d], place=u, km2=km2[u], group=group[u], part=part[u])
    print(name, x.shape, {k: int(v.sum()) for k, v in hits.items()})


# ---------------------------------------------------------------- laws


def load(target: str, late: bool = False) -> dict[str, np.ndarray]:
    """The samples of all records. Outside Norway every recorded avalanche counts for both laws: those records name no closure or damage."""
    out = []
    for n, name in [*enumerate(SETS), *([(0, "late")] if late else [])]:
        z = np.load(LOGS / f"rows_{name}.npz")
        cols = list(z["cols"])
        decade = np.clip((z["winter"] - 1962) // 10, 0, 6)
        out.append({"X": z["X"], "y": z["Y"][:, cols.index(target) if target in cols else 0].astype(float), "w": z["weight"].astype(float), "winter": z["winter"], "km2": z["km2"],
                    "set": np.full(len(z["X"]), n), "block": n * 1000 + decade * 20 + z["part"]})  # fmt: skip
    q = {k: np.concatenate([o[k] for o in out]) for k in out[0]}
    q["block"] = pd.factorize(q["block"])[0]
    return q | {"a": af.area(q["km2"])}


def completeness(q: dict, rate: np.ndarray, t: np.ndarray) -> np.ndarray:
    """Recorded over expected days by record, decade and part of the country, drawn to the mean of the record."""
    n = q["block"].max() + 1
    seen, expected = (np.bincount(q["block"][t], (v * q["w"])[t], n) for v in (q["y"], rate))
    share = np.ones(n)
    for k in np.unique(q["set"]):
        b = np.unique(q["block"][q["set"] == k])
        mean = seen[b].sum() / max(expected[b].sum(), 1e-9)
        if mean > 0:
            share[b] = (seen[b] + 3) / (expected[b] + 3 / mean)
    return share


def fit_law(q: dict, t: np.ndarray, weights: tuple[float, ...]) -> dict:
    """Log-linear law and trees from the rows t, `weights` by record; the form of the law of the events."""
    from sklearn.ensemble import HistGradientBoostingRegressor

    at = {k: i for i, k in enumerate(NAMES)}
    w = (q["w"] * np.array(weights)[q["set"]])[t]
    x = q["X"][:, [at[k] for k in LINE]].astype("f8")
    mean, sd = x[t].mean(0), x[t].std(0)
    z = np.c_[np.ones(len(x)), (x - mean) / sd, q["a"]]
    zt, yt = z[t], q["y"][t]
    b, share = np.zeros(z.shape[1]), np.ones(q["block"].max() + 1)
    b[0], b[-1] = -8.0, 1.0
    for _ in range(3):
        off = np.log(share[q["block"]])[t]

        def loss(b: np.ndarray, off: np.ndarray = off) -> tuple[float, np.ndarray]:
            e = np.clip(zt @ b + off, -30, 2)
            r = np.exp(e) * w
            inner = np.r_[0, b[1:-1], 0]
            return float((r - yt * w * e).sum() + 1.5 * (inner**2).sum()), zt.T @ (r - yt * w) + 3.0 * inner

        b = minimize(loss, b, jac=True, method="L-BFGS-B", options={"maxiter": 300}).x
        share = completeness(q, np.exp(np.clip(z @ b, -30, 2)), t)
    line = {"base": b[0], "area": b[-1], "features": {n: [mean[i], sd[i], b[i + 1]] for i, n in enumerate(LINE)}}
    x, share = q["X"][:, [at[k] for k in TREES]], np.ones(len(share))
    for _ in range(3):
        e = np.exp(1.2 * q["a"]) * share[q["block"]]
        model = HistGradientBoostingRegressor(
            loss="poisson", max_iter=80, learning_rate=0.1, max_leaf_nodes=8, min_samples_leaf=300, l2_regularization=5,
            monotonic_cst=af.monotone(TREES), early_stopping=False, random_state=0)  # fmt: skip
        model.fit(x[t], yt / e[t], sample_weight=e[t] * w)
        share = completeness(q, model.predict(x) * np.exp(1.2 * q["a"]), t)
    return json.loads(json.dumps({"line": line, "tree_features": TREES, "forest": af.plain(model)}))


def rate_of(law: dict, f: dict[str, np.ndarray], km2: np.ndarray, block: int = 400) -> np.ndarray:
    """avalanche_forest.rate_of in blocks of days."""
    n = len(f["snow_3d"])
    return np.concatenate([af.rate_of(law, {k: v[a : a + block].astype("f8") for k, v in f.items()}, km2) for a in range(0, n, block)]).astype("f4")


def clusters(rate: np.ndarray, hit: np.ndarray, m: dict) -> dict[str, float]:
    """Variances of the factors of a winter, a storm and a storm in a group, as avalanche_forest.clusters; every part has its own storms."""
    storm = pd.factorize(m["day"] // af.STORM)[0]
    win = pd.factorize(m["win"])[0]
    by = {k: np.stack([np.bincount(np.repeat(storm, (m["part"] == p).sum()), v[:, m["part"] == p].ravel().astype(float)) for p in parts_of(m)], 1) for k, v in (("e", rate), ("s", hit))}
    parts = [np.zeros((storm.max() + 1, m["group"].max() + 1)) for _ in range(2)]
    for v, out in zip((rate, hit), parts, strict=True):
        np.add.at(out, storm, np.stack([np.bincount(m["group"], x.astype(float), m["group"].max() + 1) for x in v]))
    winters = [np.bincount(win, v.sum(1).astype(float)) for v in (rate, hit)]
    v_winter, v_storm, v_group = af.spread(*winters), af.spread(by["e"], by["s"]), af.spread(*parts)
    effective = np.mean([(by["e"][np.unique(storm[win == w])].sum()) ** 2 / (by["e"][np.unique(storm[win == w])] ** 2).sum() for w in range(win.max() + 1)])
    winter = max(v_winter - v_storm / effective, 0.02)
    storm_ = max((v_storm - winter) / (1 + winter), 0.05)
    return {"winter": winter, "storm": storm_, "group": max(((v_group - winter) / (1 + winter) - storm_) / (1 + storm_), 0.05)}


WEIGHTS = {"closed": (1.0, 1.0, 1.0, 1.0, 1.0), "damage": (3.0, 1.0, 1.0, 0.0, 0.0)}


def left_out(target: str) -> None:
    """Rates of the Norwegian winters to 2018 from laws that have not seen the winter in any record."""
    q = load(target)
    f, m = norway(*DEV)
    rate = np.zeros((len(m["win"]), len(m["km2"])), "f4")
    winters = np.random.default_rng(3).permutation(np.arange(1962, 2027))
    for i in range(5):
        d = np.isin(m["win"], winters[i::5])
        law = fit_law(q, ~np.isin(q["winter"], winters[i::5]), WEIGHTS[target])
        rate[d] = rate_of(law, {k: v[d] for k, v in f.items()}, m["km2"])
    np.save(LOGS / f"left_out_{target}.npy", rate)


def fit(target: str) -> None:
    q = load(target)
    law = fit_law(q, np.ones(len(q["y"]), bool), WEIGHTS[target])
    f, m = norway(*DEV)
    hit, rate = recorded(slides("dev"), m)[target], np.load(LOGS / f"left_out_{target}.npy")
    scaled = scale(rate, hit, m)
    law["variance"] = clusters(scaled[0], hit, m)
    # Recorded days per unit of the rate in every part of the country since RECENT, for the order of size in the test.
    late = m["win"] >= RECENT
    own = rate_of(law, {k: v[late] for k, v in f.items()}, m["km2"])
    law["norway"] = [float(hit[late][:, m["part"] == p].sum() / own[:, m["part"] == p].sum()) for p in parts_of(m)]
    OUT.mkdir(exist_ok=True)
    text = json.dumps(af.rounded(law), separators=(",", ":")) + "\n"
    (OUT / f"{target}.json").write_text(text)
    print(target, "variance", law["variance"], "scale", law["norway"], hashlib.sha256(text.encode()).hexdigest())


def fit_columbia() -> None:
    """The law for closures on all records spent by now, the Norwegian slides to April 2026 with them, and its scale and clusters in British Columbia."""
    q = load("closed", late=True)
    f, m = columbia(2007, 2018)
    hit = begun("old", m)
    # Clusters and the spread of the lines from a law that has not seen British Columbia.
    apart = rate_of(fit_law(q, q["set"] != SETS.index("bc"), (1.0, 1.0, 1.0, 1.0, 0.0)), f, m["km2"])
    scaled = scale(apart, hit, m, 2007)[0]
    seen = hit.sum(0).astype(float)
    one = np.ones(hit.size)
    print("British Columbia 2006/07 to 2017/18, unseen by the law:", hit.sum(), "closures, area", round(af.curve(hit.ravel().astype(float), apart.ravel(), one), 4), "snowfall",
          round(af.curve(hit.ravel().astype(float), f["snow_3d"].ravel(), one), 4), "rank of the lines", round(spearmanr(scaled.sum(0), seen)[0], 3))  # fmt: skip
    law = fit_law(q, np.ones(len(q["y"]), bool), WEIGHTS["closed"])
    law["variance"] = clusters(scaled, hit, m)
    law["lines"] = af.spread(scaled.sum(0), seen)
    law["columbia"] = scale(rate_of(law, f, m["km2"]), hit, m, 2007)[1]
    text = json.dumps(af.rounded(law), separators=(",", ":")) + "\n"
    (OUT / "closures.json").write_text(text)
    print("variance", law["variance"], "lines", law["lines"], "scale", law["columbia"], hashlib.sha256(text.encode()).hexdigest())


def scale(rate: np.ndarray, hit: np.ndarray, m: dict, late: int = RECENT) -> tuple[np.ndarray, list[float]]:
    """Rate as recorded days: one factor for every part of the country from the winters since `late`."""
    recent, out, factor = m["win"] >= late, rate.astype("f8"), []
    for p in parts_of(m):
        c = m["part"] == p
        factor.append(hit[recent][:, c].sum() / rate[recent][:, c].sum())
        out[:, c] *= factor[-1]
    return out, factor


# ---------------------------------------------------------------- criteria


def equal(score: np.ndarray, m: dict, target: str) -> np.ndarray:
    """Alarms of a score, as many in every part of the country as the present rule of the game gives."""
    af.QUIET = QUIET[target]
    out = np.zeros(score.shape, bool)
    for p in parts_of(m):
        c = m["part"] == p
        n, low, high = m[target][:, c].sum(), 1e-9, float(score[:, c].max())
        for _ in range(35):
            mid = (low * high) ** 0.5
            low, high = (mid, high) if af.above(score[:, c], mid).sum() > n else (low, mid)
        out[:, c] = af.above(score[:, c], high)
    return out


def draws(rate: np.ndarray, variance: dict, m: dict, seed: int, n: int = SAMPLES) -> np.ndarray:
    """Expected days by winter and part of the country in draws of the clusters (parts x draws x winters)."""
    g = np.random.default_rng(seed)
    storm, win = pd.factorize(m["day"] // af.STORM)[0], m["win"] - m["win"].min()
    of = pd.Series(win).groupby(storm).first().to_numpy()
    out = np.zeros((len(parts_of(m)), n, win.max() + 1))
    for p in parts_of(m):
        c = m["part"] == p
        group = pd.factorize(m["group"][c])[0]
        parts = np.zeros((storm.max() + 1, group.max() + 1))
        np.add.at(parts, storm, np.stack([np.bincount(group, x, group.max() + 1) for x in rate[:, c]]))
        for i in range(n):
            x = (parts * g.gamma(1 / variance["group"], variance["group"], parts.shape)).sum(1) * g.gamma(1 / variance["storm"], variance["storm"], len(parts))
            out[p, i] = np.bincount(of, x, out.shape[2])
    return out * g.gamma(1 / variance["winter"], variance["winter"], out.shape[1:])


def by_part(x: np.ndarray, win: np.ndarray, m: dict) -> np.ndarray:
    return np.stack([np.bincount(win, x[:, m["part"] == p].sum(1).astype(float)) for p in parts_of(m)])


def prepare(rate: np.ndarray, snow: np.ndarray, variance: dict, m: dict, target: str) -> dict:
    """What the criteria need from the weather alone; `rate` in recorded days."""
    terrain = snow * (m["km2"] / 20.0) ** 1.2
    rule = "closed" if target == "columbia" else target
    alarm = {"law": equal(rate, m, rule), "present": m[rule]}
    winters = m["win"] - m["win"].min()
    flat = np.repeat(rate.mean(0)[None], len(rate), 0)
    return {"rate": rate, "snow": snow, "terrain": terrain, "place": flat, "alarm": alarm, "win": winters, "expected": by_part(rate, winters, m), "draws": draws(rate, variance, m, 11),
            "calm": draws(flat, variance, m, 11), "flat": by_part(flat, winters, m), "valley": np.bincount(m["valley"], rate.sum(0)), "target": target}  # fmt: skip


def day_areas(hit: np.ndarray, score: np.ndarray, m: dict) -> np.ndarray:
    """For every winter the recorded and the other days and squares by step of the score (steps of equal size)."""
    step = np.searchsorted(np.unique(np.quantile(score.ravel()[::7], np.linspace(0, 1, 2001))), score)
    win = m["win"] - m["win"].min()
    return np.stack([[np.bincount(step[win == w][hit[win == w] == k], minlength=step.max() + 1) for k in (True, False)] for w in np.unique(win)]).astype(float)


def pooled(steps: np.ndarray, draw: np.ndarray) -> np.ndarray:
    """Areas under the curve of samples of winters."""
    out = np.zeros(len(draw))
    for i, w in enumerate(draw):
        yes, no = steps[w].sum(0)
        out[i] = (yes * (np.cumsum(no) - no / 2)).sum() / max(yes.sum() * no.sum(), 1)
    return out


def judge(hit: np.ndarray, s: dict, m: dict) -> dict[str, tuple[bool, str]]:
    """The criteria of section 35."""
    d, u = np.nonzero(hit)
    winters = np.unique(s["win"])
    draw = np.random.default_rng(29).integers(0, len(winters), (SAMPLES, len(winters)))
    found = {k: af.beside(a)[d, u] for k, a in s["alarm"].items()}
    out = {}

    by = np.array([(found["law"].astype(int) - found["present"])[s["win"][d] == w].sum() for w in winters])
    share = float((by[draw].sum(1) > 0).mean())
    areas = {k: day_areas(hit, s[k], m) for k in ("rate", "snow", "terrain", "place")}
    better = {k: float((pooled(areas["rate"], draw) > pooled(areas[k], draw)).mean()) for k in ("snow", "terrain")}
    whole = {k: round(float(pooled(v, np.arange(len(winters))[None])[0]), 4) for k, v in areas.items()}
    out["order"] = (min(better.values()) >= 0.95, f"areas under the curve {whole}, larger in {better} of the samples")
    timing = float((pooled(areas["rate"], draw) > pooled(areas["place"], draw)).mean())
    out["timing"] = (timing >= 0.95, f"larger area than the mean of every square without weather in {timing:.3f} of the samples")
    out["found"] = (found["law"].sum() > found["present"].sum(), f"found {({k: round(float(v.mean()), 4) for k, v in found.items()})}, alarms {({k: int(a.sum()) for k, a in s['alarm'].items()})}, more in {share:.3f} of the samples")
    seen = np.bincount(m["valley"], hit.sum(0), len(s["valley"]))
    ranks = [spearmanr(x, seen)[0] for x in (s["valley"], np.bincount(m["valley"], s["terrain"].sum(0)))]
    out["valleys"] = (ranks[0] >= VALLEYS[s["target"]], f"rank correlation of {len(seen)} valleys {ranks[0]:.3f} (snowfall times terrain {ranks[1]:.3f})")
    by = by_part(hit, s["win"], m)
    # Every part of the country has one scale for its winters.
    chance = [sum(af.likelihood(by[p], s[e][p], s[k][p]) for p in parts_of(m) if by[p].any()) for e, k in (("expected", "draws"), ("flat", "calm"))]
    out["winters"] = (chance[0] > chance[1], f"logarithm of the chance of the winters {chance[0]:.1f} against {chance[1]:.1f} without weather")
    total, expected = by.sum(0), s["expected"].sum(0)
    ratio = total.sum() / expected.sum()
    low, high = np.quantile(np.random.default_rng(13).poisson(s["draws"].sum(0) * ratio), [0.05, 0.95], axis=0)
    n = int(((total >= low) & (total <= high)).sum())
    out["size"] = (n >= INSIDE[s["target"]], f"{n} of {len(total)} winters in the 90 % spread with one scale; record {total.astype(int).tolist()}, law {(expected * ratio).round(1).tolist()}, record over law {ratio:.2f} (reported)")
    return out


VALLEYS = {"closed": 0.8, "damage": 0.55, "columbia": 0.35}  # least rank correlation of the valleys, set from `power` before the protocol
INSIDE = {"closed": 6, "damage": 6, "columbia": 4}  # of eight winters, of five in British Columbia
LEAST = 60  # fewer recorded days and squares give no verdict
# With as few days as those with damage a right law beats the law without weather by winters in 7 of 10 records only: reported there.
DECIDE = {"closed": ("order", "timing", "found", "valleys", "winters", "size"), "damage": ("order", "timing", "found", "valleys", "size"),
          "columbia": ("order", "timing", "found", "valleys", "size")}


def invented(rate: np.ndarray, variance: dict, m: dict, g: np.random.Generator, lines: float = 0.0) -> np.ndarray:
    """A record drawn from a law with its clusters; `lines`: variance of a lasting factor of every place, which no law here knows."""
    x = rate * g.gamma(1 / lines, lines, rate.shape[1]) if lines else rate.copy()
    storm = pd.factorize(m["day"] // af.STORM)[0]
    for p in parts_of(m):
        c = m["part"] == p
        group = pd.factorize(m["group"][c])[0]
        own = g.gamma(1 / variance["group"], variance["group"], (storm.max() + 1, group.max() + 1))[storm][:, group]
        x[:, c] *= g.gamma(1 / variance["storm"], variance["storm"], storm.max() + 1)[storm][:, None] * own
    x *= g.gamma(1 / variance["winter"], variance["winter"], 60)[m["win"] - m["win"].min()][:, None]
    return g.random(x.shape) < 1 - np.exp(-x)


def frozen(target: str, check: bool = True) -> dict:
    text = (OUT / f"{target}.json").read_bytes()
    if check and hashlib.sha256(text).hexdigest() != LAWS[target]:
        raise SystemExit(f"{target}.json is not the frozen law")
    return json.loads(text)


def test_weather(target: str, check: bool = True) -> tuple[dict, dict, dict]:
    if target == "columbia":
        law = frozen("closures", check)
        f, m = columbia(2020, 2024)
        rate = rate_of(law, f, m["km2"]).astype("f8") * np.array(law["columbia"])[m["part"]]
        return law, m, prepare(rate, f["snow_3d"].astype("f8"), law["variance"], m, target)
    law = frozen(target, check)
    f, m = norway(*TEST)
    rate = rate_of(law, f, m["km2"]).astype("f8") * np.array(law["norway"])[m["part"]]
    return law, m, prepare(rate, f["snow_3d"].astype("f8"), law["variance"], m, target)


def power(target: str, records: int = 100) -> None:
    """How often the right law, and worlds in which it is wrong, meet the criteria on the real weather of the test. Reads no record of the test."""
    law, m, s = test_weather(target, check=False)
    g = np.random.default_rng(5)
    total = s["rate"].sum()
    mixed = {"law": s["rate"], "law, half the record": s["rate"] / 2, "snowfall is the law": s["terrain"] * total / s["terrain"].sum(), "no weather": np.repeat(s["rate"].mean(0)[None], len(s["rate"]), 0),
             "no places": np.repeat(s["rate"].mean(1)[:, None], s["rate"].shape[1], 1)}  # fmt: skip
    print(target, "expected days in the test", round(total, 1), "of", s["rate"].shape)
    for name, rate in mixed.items():
        got = [judge(invented(rate, law["variance"], m, g, law.get("lines", 0.0)), s, m) for _ in range(records)]
        rank = [float(x["valleys"][1].split()[5]) for x in got]
        print(f"{name:22s}", {k: round(float(np.mean([x[k][0] for x in got])), 2) for k in got[0]}, "all", round(float(np.mean([all(x[k][0] for k in DECIDE[target]) for x in got])), 2), "valleys", np.quantile(rank, [0.02, 0.05, 0.5]).round(3), flush=True)


def test(target: str) -> None:
    _, m, s = test_weather(target)
    hit = begun("new", m) if target == "columbia" else recorded(slides("sealed"), m)[target]
    out = judge(hit, s, m)
    for k, (ok, text) in out.items():
        af.verdict(k if k in DECIDE[target] else f"{k} (reported)", ok, text)
    print(target, hit.sum(), "days and squares:", "no verdict" if hit.sum() < LEAST else "PASS" if all(out[k][0] for k in DECIDE[target]) else "FAIL")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("step", choices=["rows", "left-out", "fit", "power", "test"])
    p.add_argument("what", choices=[*SETS, "late", "closed", "damage", "columbia"])
    a = p.parse_args()
    resource.setrlimit(resource.RLIMIT_AS, (6 << 30, 6 << 30))
    if (a.step, a.what) == ("fit", "columbia"):
        fit_columbia()
        return
    {"rows": rows, "left-out": left_out, "fit": fit, "power": power, "test": test}[a.step](a.what)


if __name__ == "__main__":
    main()
