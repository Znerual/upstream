"""Danger level by boosted trees, fitted on the bulletins of several services together, and its tests on unseen winters.

Protocol and criteria: docs/research/avalanche.md, section 35. `table` writes the rows of a service (at: Austria 1993 to April 2026, bz: South
Tyrol, no: Norway to 2019/20), `left-out` compares settings on winters left out, `fit` writes docs/research/avalanche-2026c/level.json.
Every service has its own practice: a column names it to the trees. The tests: Austria, winter 2026/27 to 22 December, and Norway from 2020/21 on.

Usage: uv run --project pipeline --with scikit-learn==1.10.0 python -I pipeline/avalanche_level.py table at|bz|no
       ... avalanche_level.py left-out|power|fit
       uv run --project pipeline python -I pipeline/avalanche_level.py predict|test at|test no
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import resource
import shutil
from pathlib import Path

import numpy as np
import pandas as pd
from pyproj import Transformer
from shapely.geometry import Point, Polygon

ROOT = Path(__file__).resolve().parent.parent
_spec = importlib.util.spec_from_file_location("avalanche_roads", ROOT / "pipeline/avalanche_roads.py")
roads = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(roads)
af, LOGS, OUT = roads.af, roads.LOGS, roads.OUT

OWN = ["air_c", "crack", "crack_worst", "day", "depth", "drift", "drift_3d", "natural_mean", "natural_share", "natural_worst", "new_snow", "old_depth", "persistent", "rain_3d", "skier_mean",
       "skier_worst", "snow_15d", "snow_30d", "snow_3d", "snow_7d", "snow_y", "warming_3d", "weak_load", "wet", "wet_old", "wet_worst", "wetting_worst"]  # fmt: skip
NEAR = ["snow_3d", "snow_15d", "wet_worst", "crack"]
SERVICES = ("at", "bz", "no")
CUTS = (0.65, 0.45, 0.35)
LAW = "1e5407dc1cb2f56b5f50a80a1d7a09ad1870b2163521a151cf131bc2a4b99666"  # SHA-256 of the frozen level.json
LAST = "2026-12-22"  # last whole day of the reanalysis on 28 December, last day of the test in Austria
VARSOM = {
    "dev": "bf0043281c8a56d431618d5d31d2bdddb3d39bb0dfd3deb0647b30bdcc1cdd82",
    "sealed": "c942b6df96ec8044acde75c485483e7f9178e565b4e86c0983043652233ae66e",
}


def weather() -> None:
    """Package with the weather from 1993 to LAST and the means of the model on it; reads no level of a bulletin."""
    blind = af.blind
    blind.PIECES = {2027: (LOGS / "era5/nodes", 2026, 2026, "2026-06-01")}
    work, base = LOGS / "w27", roads.DAYS.parent
    shutil.rmtree(work, ignore_errors=True)
    days, value = blind.pieces(2027, work)[2027]
    old_days = pd.to_datetime(roads.DAYS.read_text().split())
    basin = json.loads((base / "basin.json").read_text())
    old = np.memmap(base / "forcing.f32", "<f4", "r").reshape(len(old_days), basin["units"], 6)
    used = pd.read_csv(blind.PACKAGE / "avalanche/region_cells.csv").unit.unique()
    abroad = json.loads((work / "piece-2027/abroad/forcing.json").read_text())["reanalysis_units"]
    both = old_days.intersection(days)[1:-1]
    own = np.setdiff1d(used, abroad)
    worst = np.abs(old[old_days.get_indexer(both)][:, own] - value[days.get_indexer(both)][:, own]).max()
    print(len(both), "common days, largest difference", worst)
    if len(both) < 10 or worst > 0.01:
        raise SystemExit("the new weather is not that of the package on the common days")
    keep = (days >= "2026-06-01") & (days <= LAST)
    if not np.isfinite(value[keep][:, used]).all() or days[keep][-1] != pd.Timestamp(LAST):
        raise SystemExit("the weather has gaps")
    # From 2025 on: a whole winter before, so that the slopes and the memory of the features are right.
    late = old_days >= "2025-06-01"
    blind.package(work / "package", old_days[late].append(days[keep]), np.concatenate([old[late], value[keep]]), basin)
    out = work / "m.f32"
    blind.run(ROOT / "target/release/examples/avalanche_hindcast", work / "package", af.LOGS / "tables/austria/avalanche", "--means", out, "--dump", work / "d.f32")


def rows(means: np.ndarray, days: pd.DatetimeIndex, around: np.ndarray, use: np.ndarray) -> np.ndarray:
    f = af.features(means, days, set(OWN + NEAR))
    return np.stack([f[k][use] for k in OWN] + [(f[k] @ around.T)[use] for k in NEAR], 1).astype("f4")


def varsom(name: str, days: pd.DatetimeIndex, ids: np.ndarray) -> np.ndarray:
    """Levels of the Norwegian warning by day and region; 0: none."""
    text = (LOGS / f"varsom/{name}.json").read_bytes()
    if hashlib.sha256(text).hexdigest() != VARSOM[name]:
        raise SystemExit(f"varsom/{name}.json is not the file of the protocol")
    q = pd.DataFrame(json.loads(text), columns=["region", "day", "level"])
    out = np.zeros((len(days), len(ids)), int)
    d, r = days.get_indexer(pd.to_datetime(q.day)), pd.Series(range(len(ids)), ids).reindex(q.region).to_numpy()
    good = (d >= 0) & np.isfinite(r)
    out[d[good], r[good].astype(int)] = q.level[good]
    return out


def norway() -> dict:
    """Means of the Norwegian warning regions: their squares with release terrain, weighted with it."""
    days = pd.to_datetime(roads.DAYS.read_text().split())
    regions = json.loads((LOGS / "varsom/regions.json").read_text())
    to = Transformer.from_crs(4326, 25833, always_xy=True)
    shape = {r["Id"]: Polygon([to.transform(*reversed([float(v) for v in p.split(",")])) for p in r["Polygon"][0].split(" ") if p]).buffer(0) for r in regions}
    total, weight = {}, {}
    for part in roads.PARTS:
        ids = pd.read_csv(roads.NO / part / "tab/regions.csv").id.tolist()
        _, means, table = af.means_of(roads.NO / part / "m.f32", len(ids))
        squares = pd.read_csv(roads.NO / part / "squares.csv").set_index("unit").loc[table.unit]
        of = np.array([next((k for k, p in shape.items() if p.contains(Point(x * 1e4 + 5e3, y * 1e4 + 5e3))), 0) for x, y in zip(squares.x, squares.y, strict=True)])
        for k in np.unique(of[(of > 0) & (table.km2 > 2).to_numpy()]):
            i = np.nonzero((of == k) & (table.km2 > 2).to_numpy())[0]
            km2 = table.km2.to_numpy()[i]
            total[k] = total.get(k, 0) + np.einsum("dum,u->dm", np.asarray(means[:, i]), km2)
            weight[k] = weight.get(k, 0) + km2.sum()
    ids = np.array(sorted(total))
    km2 = np.array([weight[k] for k in ids])
    at = np.array([[shape[k].centroid.x / 1000, shape[k].centroid.y / 1000] for k in ids])
    return {"days": days, "ids": ids, "means": np.stack([total[k] / weight[k] for k in ids], 1), "around": af.kernel(at, km2)}


def table(name: str) -> None:
    if name == "at":
        days, level, _, _, ids = af.tyrol()
        means = af.means_of(af.LOGS / "out/m26.f32", len(ids))[0]
        around = af.kernel(af.places(sorted((af.LOGS / "raw/eaws-regions").glob("AT-*.geojson")), ids), af.region_km2(af.LOGS / "tables/austria/avalanche", len(ids)))
        old = np.fromfile(af.LOGS / "out/d26.f32.levels", "u1").reshape(-1, len(ids))
        state = np.array([i[3:5] for i in ids])
        group = np.load(af.LOGS / "out/ext_labels.npz")["G"][0]
        # The regions of Tyrol of today share the ratings of the larger ones of before.
        weight = np.array([1 / ((group == group[j]) & (state == "07")).sum() if state[j] == "07" else 0.0 for j in range(len(ids))])
    elif name == "bz":
        s = af.south_tyrol(range(2019, 2027))
        days, ids, means = s["days"], s["ids"], s["regions"]
        use = s["use"] & np.asarray(days >= "2018-12-01")
        level = np.zeros((len(days), len(ids)), int)
        level[use] = af.ratings([af.LOGS / f"raw/{k}" for k in ("st-ratings", "eaws-ratings-2025", "eaws-ratings-2026")], days[use], ids)
        around = af.kernel(af.places([af.LOGS / "raw/st-eaws/IT-32-BZ.geojson"], ids), af.region_km2(af.LOGS / "st/tab", len(ids)))
        old = np.fromfile(af.LOGS / "st/d.f32.levels", "u1").reshape(-1, len(ids))
        state, weight = np.full(len(ids), "BZ"), np.ones(len(ids))
    else:
        s = norway()
        days, ids, means, around = s["days"], s["ids"], s["means"], s["around"]
        level = varsom("dev", days, ids)
        old, state, weight = np.zeros(level.shape, "u1"), np.full(len(ids), "NO"), np.ones(len(ids))
    win, month, _ = af.calendar(days)
    use = (level > 0) & np.isin(month, af.MONTHS)[:, None]
    d, r = np.nonzero(use)
    np.savez(LOGS / f"level_rows_{name}.npz", x=rows(np.asarray(means), days, around, use), y=level[use], old=old[use].astype(int), day=days[d].to_numpy(), win=win[d], region=r, state=state[r], weight=weight[r])
    print(name, use.sum(), "region days", np.bincount(level[use], minlength=6)[1:])


# ---------------------------------------------------------------- law

SETTING = {"bz": 0.5, "no": 0.2, "trees": 100, "leaves": 8, "least": 400, "l2": 20.0, "rate": 0.12}


def load() -> dict[str, dict]:
    return {k: dict(np.load(LOGS / f"level_rows_{k}.npz")) for k in SERVICES}


def training(t: dict[str, dict], s: dict) -> tuple[np.ndarray, ...]:
    """Rows of all services; Tyrol stands for Austria. A service weighs as Tyrol times its factor; the last winters count more, because the practice moved."""
    x, y, w, g = [], [], [], []
    years = lambda v: np.where(v >= 2022, 4.0, np.where(v >= 2006, 1.0, 0.3))  # noqa: E731
    tyrol = (t["at"]["state"] == "07") & (t["at"]["win"] != 2021)
    size = (t["at"]["weight"] * years(t["at"]["win"]))[tyrol].sum()
    for n, name in enumerate(SERVICES):
        factor = 1.0 if name == "at" else s[name]
        if not factor:
            continue
        q = t[name]
        i = tyrol if name == "at" else np.ones(len(q["y"]), bool)
        own = (q["weight"] * (years(q["win"]) if name != "no" else 1.0))[i]
        x.append(np.c_[q["x"][i], np.full(i.sum(), n)])
        y.append(q["y"][i])
        w.append(q["win"][i])
        g.append(own * (1.0 if name == "at" else factor * size / own.sum()))
    return tuple(np.concatenate(v) for v in (x, y, w, g))


def forests(x: np.ndarray, y: np.ndarray, weight: np.ndarray, s: dict) -> list:
    from sklearn.ensemble import HistGradientBoostingClassifier

    rising = [*af.monotone(OWN), *af.monotone(NEAR), 0]
    return [
        HistGradientBoostingClassifier(max_iter=s["trees"], learning_rate=s["rate"], max_leaf_nodes=s["leaves"], min_samples_leaf=s["least"], l2_regularization=s["l2"], monotonic_cst=rising,
                                       early_stopping=False, random_state=0).fit(x, y >= k, sample_weight=weight)  # fmt: skip
        for k in (2, 3, 4)
    ]


def level_of(p: np.ndarray, cuts: tuple[float, ...] = CUTS) -> np.ndarray:
    """Levels from the chances of level 2, 3 and 4 or more."""
    return np.where(p[2] >= cuts[2], 4, 1 + (p[0] >= cuts[0]).astype(int) + (p[1] >= cuts[1]))


def figures(p: np.ndarray, y: np.ndarray) -> str:
    y = np.minimum(y, 4)
    four = (p == 4).sum()
    return (f"same {(p == y).mean():.3f}  3+ {(p >= 3).mean():.3f} of {(y >= 3).mean():.3f}, found {(p >= 3)[y >= 3].mean():.2f}  "
            f"4 found {(p == 4)[y == 4].mean() if (y == 4).any() else np.nan:.2f} false {(y != 4)[p == 4].mean() if four else np.nan:.2f}")  # fmt: skip


def left_out() -> None:
    """Settings on the winters 2021/22 to 2025/26 of the Alps and 2017/18 to 2019/20 of Norway, each left out of every service."""
    t = load()
    for tag, change in {"present": None, "Tyrol only": {"bz": 0, "no": 0}, "Alps": {"no": 0}, "all": {}, "all, Norway 0.5": {"no": 0.5}, "all, equal": {"bz": 1.0, "no": 1.0}}.items():
        p = {k: np.zeros((3, len(q["y"])), "f4") for k, q in t.items()}
        if change is not None:
            s = SETTING | change
            x, y, w, g = training(t, s)
            for v in (*range(2018, 2021), *range(2022, 2027)):
                m = forests(x[w != v], y[w != v], g[w != v], s)
                for n, k in enumerate(SERVICES):
                    i = t[k]["win"] == v
                    if i.any():
                        p[k][:, i] = [f.predict_proba(np.c_[t[k]["x"][i], np.full(i.sum(), n)])[:, 1] for f in m]
            np.savez(LOGS / f"level_left_out_{tag.replace(' ', '_').replace(',', '')}.npz", **p)
        print("---", tag)
        month = pd.DatetimeIndex(t["at"]["day"]).month
        for name, k, i in (("Tyrol", "at", t["at"]["state"] == "07"), ("other Austria", "at", t["at"]["state"] != "07"), ("Austria, Nov and Dec", "at", np.isin(month, [11, 12])), ("South Tyrol", "bz", True), ("Norway", "no", True)):  # fmt: skip
            i = i & (t[k]["win"] >= (2018 if k == "no" else 2022))
            if change is None and k == "no":
                continue
            level = t[k]["old"] if change is None else level_of(p[k])
            print(f"{name:24s}", figures(level[i], t[k]["y"][i]), flush=True)


def skill(p: np.ndarray, y: np.ndarray) -> float:
    """Days at level 3 or more given and shown, of those given or shown."""
    return float(((p >= 3) & (y >= 3)).sum() / max(((p >= 3) | (y >= 3)).sum(), 1))


def judge_austria(old: np.ndarray, new: np.ndarray, y: np.ndarray) -> dict[str, tuple[bool, str]]:
    same, share, of = [(p == y).mean() for p in (old, new)], [(p >= 3).mean() for p in (old, new)], (y >= 3).mean()
    csi = [skill(p, y) for p in (old, new)]
    return {
        "A1": (same[1] >= same[0] + 0.01, f"same level {same[1]:.3f} against {same[0]:.3f}"),
        "A2": (abs(share[1] - of) <= abs(share[0] - of) + 0.02, f"level 3 or 4 on {share[1]:.3f} against {share[0]:.3f}, bulletins {of:.3f}"),
        "A3": (csi[1] >= csi[0] - 0.02, f"level 3 or 4, given and shown of given or shown {csi[1]:.3f} against {csi[0]:.3f}"),
    }


def judge_norway(new: np.ndarray, climate: np.ndarray, y: np.ndarray) -> dict[str, tuple[bool, str]]:
    same, share, of = [(p == y).mean() for p in (climate, new)], (new >= 3).mean(), (y >= 3).mean()
    found, right = (new[y >= 3] >= 3).mean(), (y[new == 4] == 4).mean() if (new == 4).any() else 0.0
    return {
        "N1": (same[1] >= same[0] + 0.05, f"same level {same[1]:.3f}, most frequent level of region and month {same[0]:.3f}"),
        "N2": (abs(share - of) <= 0.10, f"level 3 or more on {share:.3f}, bulletins {of:.3f}"),
        "N3": (found >= 0.55, f"days at level 3 or more found {found:.3f}"),
        "N4": (right >= 5 * (y == 4).mean() and (new[y == 4] == 4).mean() >= 0.1, f"level 4: {(new == 4).sum()} shown, right {right:.3f}, given on {(y == 4).mean():.4f}, found {(new[y == 4] == 4).mean():.3f}"),
    }


def climate(q: dict, region: np.ndarray, month: np.ndarray, but: int = 0) -> np.ndarray:
    """Most frequent level of a region and month in the development rows of Norway, without the winter `but`."""
    i = q["win"] != but
    count = np.zeros((q["region"].max() + 1, 13, 5))
    np.add.at(count, (q["region"][i], pd.DatetimeIndex(q["day"][i]).month, np.minimum(q["y"][i], 4)), 1)
    count += count.sum(0, keepdims=True) * 1e-3
    return count[region, month].argmax(1)


def power() -> None:
    """The criteria on the winters left out: the law as it does in winters it has not seen."""
    t = load()
    p = np.load(LOGS / "level_left_out_all.npz")
    a, n = t["at"], t["no"]
    d = pd.DatetimeIndex(a["day"])
    early = (d.month == 11) | ((d.month == 12) & (d.day <= int(LAST[-2:])))
    for w in range(2022, 2027):
        i = (a["win"] == w) & early
        print(w, i.sum(), judge_austria(a["old"][i], level_of(p["at"][:, i]), np.minimum(a["y"][i], 4)))
    for w in range(2018, 2021):
        i = n["win"] == w
        print(w, i.sum(), judge_norway(level_of(p["no"][:, i]), climate(n, n["region"][i], pd.DatetimeIndex(n["day"][i]).month, w), np.minimum(n["y"][i], 4)))


def fit() -> None:
    x, y, _, g = training(load(), SETTING)
    law = {"features": OWN, "near": NEAR, "near_km": af.NEAR_KM, "services": list(SERVICES), "cuts": list(CUTS), "forests": [af.plain(m) for m in forests(x, y, g, SETTING)]}
    text = json.dumps(af.rounded(law), separators=(",", ":")) + "\n"
    OUT.mkdir(exist_ok=True)
    (OUT / "level.json").write_text(text)
    print("level", hashlib.sha256(text.encode()).hexdigest())


def frozen() -> dict:
    text = (OUT / "level.json").read_bytes()
    if hashlib.sha256(text).hexdigest() != LAW:
        raise SystemExit("level.json is not the frozen law")
    return json.loads(text)


def shown(law: dict, x: np.ndarray, service: str) -> np.ndarray:
    z = np.c_[x, np.full(len(x), law["services"].index(service))]
    return level_of(np.stack([1 / (1 + np.exp(-af.grow(forest, z))) for forest in law["forests"]]), tuple(law["cuts"]))


def predict() -> None:
    """Levels of both laws for every day and region of the Austrian test, before the ratings are downloaded."""
    ids = pd.read_csv(af.LOGS / "tables/austria/avalanche/regions.csv").id.tolist()
    days = pd.to_datetime((LOGS / "w27/package/dates.txt").read_text().split())
    means = np.asarray(af.means_of(LOGS / "w27/m.f32", len(ids))[0])
    around = af.kernel(af.places(sorted((af.LOGS / "raw/eaws-regions").glob("AT-*.geojson")), ids), af.region_km2(af.LOGS / "tables/austria/avalanche", len(ids)))
    old = np.fromfile(LOGS / "w27/d.f32.levels", "u1").reshape(len(days), len(ids))
    use = np.repeat(np.asarray((days >= "2026-11-01") & (days <= LAST))[:, None], len(ids), 1)
    n = int(use[:, 0].sum())
    new = shown(frozen(), rows(means, days, around, use), "at").reshape(n, -1)
    text = json.dumps({"first": "2026-11-01", "regions": ids, "present": ["".join(map(str, v)) for v in old[use].reshape(n, -1)], "new": ["".join(map(str, v)) for v in new]}, indent=0) + "\n"
    (OUT / "levels-2026-27.json").write_text(text)
    print(n, "days", hashlib.sha256(text.encode()).hexdigest())


def test(what: str) -> None:
    if what == "at":
        q = json.loads((OUT / "levels-2026-27.json").read_text())
        old, new = (np.array([list(map(int, row)) for row in q[k]]) for k in ("present", "new"))
        days = pd.date_range(q["first"], periods=len(new))
        y = af.blind.ratings(LOGS / "eaws-ratings-2027", days, q["regions"])
        i = y > 0
        out = judge_austria(old[i], new[i], y[i])
        print(i.sum(), "region days, bulletins", np.bincount(y[i], minlength=5)[1:], "present", np.bincount(old[i], minlength=5)[1:], "new", np.bincount(new[i], minlength=5)[1:])
    else:
        s = norway()
        y = varsom("sealed", s["days"], s["ids"])
        use = (y > 0) & np.isin(s["days"].month, af.MONTHS)[:, None]
        d, r = np.nonzero(use)
        new, given = shown(frozen(), rows(s["means"], s["days"], s["around"], use), "no"), np.minimum(y[use], 4)
        out = judge_norway(new, climate(load()["no"], r, s["days"][d].month), given)
        win = af.calendar(s["days"])[0][d]
        print(len(new), "region days; same level by winter", {int(w): round(float((new == given)[win == w].mean()), 3) for w in np.unique(win)})
    for k, (ok, text) in out.items():
        af.verdict(k, bool(ok), text)
    print("PASS" if all(v[0] for v in out.values()) else "FAIL")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("step", choices=["weather", "table", "left-out", "power", "fit", "predict", "test"])
    p.add_argument("what", nargs="?", choices=SERVICES)
    a = p.parse_args()
    resource.setrlimit(resource.RLIMIT_AS, (6 << 30, 6 << 30))
    if a.step == "table":
        table(a.what)
    elif a.step == "test":
        test(a.what)
    else:
        {"weather": weather, "left-out": left_out, "power": power, "predict": predict, "fit": fit}[a.step]()


if __name__ == "__main__":
    main()
