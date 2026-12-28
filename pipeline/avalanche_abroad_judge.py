"""Tests of the release, the damages and the closures abroad. Protocol and sources: docs/research/avalanche.md, section 32.

Usage: uv run --project pipeline python -I pipeline/avalanche_abroad_judge.py weather    counts of triggers and hashes, no record is read
       uv run --project pipeline python -I pipeline/avalanche_abroad_judge.py power      invented records only
       uv run --project pipeline python -I pipeline/avalanche_abroad_judge.py test release|damage|closures
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import avalanche_forest as af
import numpy as np
import pandas as pd
from scipy.stats import spearmanr

NO, BC = af.LOGS / "no", af.LOGS / "bc-day"
PARTS = ("south", "middle", "north")
WINTERS = np.arange(1994, 2027)
BC_WINTERS = np.arange(2007, 2019)
QUIET = 2  # days without a second damage at a place
SIZE = 1500  # avalanche days of an invented record
# Precision of the time that still gives the day.
DAY = {"Eksakt", "1 min", "5 min", "15 min", "30 min", "1 time", "2 timer", "4 timer", "6 timer", "12 timer", "Ukjent nar pa dagen"}


def norway() -> dict:
    """Weather, rates and rules of the three parts of Norway side by side. No record."""
    law = af.frozen("release")
    days = pd.to_datetime((af.ROOT / "data/processed/austria/avalanche-2026/package/dates.txt").read_text().split())
    win, month, _ = af.calendar(days)
    use = np.isin(month, af.MONTHS) & np.isin(win, WINTERS)
    out = {k: [] for k in ("rate", "snow", "km2", "part", "old", "group")}
    at, n_groups = {}, 0
    for i, part in enumerate(PARTS):
        ids = pd.read_csv(NO / part / "tab/regions.csv").id.tolist()
        _, means, table = af.means_of(NO / part / "m.f32", len(ids))
        keep = (table.km2 > 2).to_numpy()
        unit, km2 = table.unit.to_numpy()[keep], table.km2.to_numpy()[keep]
        f = af.release_features(np.asarray(means[:, keep]), days, km2, range(1994, 2027))
        rate = af.rate_of(law, {k: v.astype("f8") for k, v in f.items()}, km2)
        x = np.memmap(NO / part / "pkg/forcing.f32", "<f4", "r").reshape(len(days), -1, 6)[:, unit]
        old = af.present_rule(x[:, :, 0], (x[:, :, 1] + x[:, :, 2]) / 2, np.ones(len(unit), bool))
        main = pd.read_csv(NO / part / "tab/region_cells.csv").groupby("unit").region.first()
        squares = pd.read_csv(NO / part / "squares.csv").set_index("unit").loc[unit]
        first = sum(len(k) for k in out["km2"])
        at |= {(int(a), int(b)): first + j for j, (a, b) in enumerate(zip(squares.x, squares.y, strict=True))}
        for k, v in {"rate": rate[use], "snow": f["snow_3d"][use].astype("f8"), "km2": km2, "part": np.full(len(unit), i), "old": old[use], "group": main.loc[unit].to_numpy() + n_groups}.items():  # fmt: skip
            out[k].append(v)
        n_groups += len(ids)
    return {k: np.concatenate(v, 1 if v[0].ndim == 2 else 0) for k, v in out.items()} | {"at": at, "days": days, "use": use, "win": win[use]}


def register(s: dict) -> tuple[np.ndarray, np.ndarray]:
    """Days and squares with a snow avalanche, and those with a damage other than to roads or forest, in the register of NVE without regObs."""
    rows = json.loads((af.LOGS / "raw/nve/events.json").read_text())
    q = pd.DataFrame(rows)
    q = q[q.noySkredTidspunkt.isin(DAY) & q.skredTidspunkt_dag.notna()]
    day = pd.to_datetime({"year": q.skredTidspunkt_aar, "month": q.skredTidspunkt_mnd, "day": q.skredTidspunkt_dag}, errors="coerce")
    d = s["days"].get_indexer(day)
    u = np.array([s["at"].get((int(a // 1e4), int(b // 1e4)), -1) for a, b in zip(q.x, q.y, strict=True)])
    good = (d >= 0) & (u >= 0)
    bad = (q[["bygnSkadet", "baneSkadet", "annetSkadet"]] == "Ja").any(axis=1).to_numpy()
    hit, harm = np.zeros((2, len(s["days"]), len(s["km2"])), bool)
    hit[d[good], u[good]] = True
    harm[d[good & bad], u[good & bad]] = True
    print(f"register: {len(rows)} avalanches, {len(q)} with a day, {good.sum()} in the squares and days; "
          f"{hit[s['use']].sum()} square days November to April, {harm[s['use']].sum()} with damage")  # fmt: skip
    return hit[s["use"]], harm[s["use"]]


def block(winters: np.ndarray) -> np.ndarray:
    """Decade of the record, as in the Austrian law."""
    return (winters - 1962) // 10


def reported(s: dict, rate: np.ndarray, hit: np.ndarray) -> np.ndarray:
    """Rate times the reported share of every decade and part of the country, recorded over expected."""
    out = np.zeros(rate.shape)
    for p in range(3):
        for b in np.unique(block(WINTERS)):
            i = np.ix_(block(s["win"]) == b, s["part"] == p)
            out[i] = rate[i] * hit[i].sum() / rate[i].sum()
    return out


def by_winter(s: dict, x: np.ndarray) -> np.ndarray:
    return np.bincount(s["win"] - WINTERS[0], x.sum(1), len(WINTERS))


def drawn(s: dict, variance: dict, rate: np.ndarray, seed: int) -> np.ndarray:
    """Expected days by winter in draws of the clusters (storms of each part apart, winters and reported share common)."""
    calm = variance | {"winter": 1e-6}
    storm, winter = np.nonzero(s["use"])[0] // af.STORM, s["win"] - WINTERS[0]
    keep, af.REPORTED = af.REPORTED, (1.0, 1.0)
    total = sum(af.factors(calm, rate[:, s["part"] == p], pd.factorize(s["group"][s["part"] == p])[0], storm, winter, seed + p) for p in range(3))
    af.REPORTED = keep
    g = np.random.default_rng(seed + 9)
    return total * g.gamma(1 / variance["winter"], variance["winter"], total.shape) * g.uniform(*keep, total.shape) / np.mean(keep)


def judge(s: dict, hit: np.ndarray, laws: dict[str, np.ndarray], variance: dict[str, dict], seed: int = 11) -> dict:
    """R1, R1b and R2 for the first of the laws; every law has its own reported shares."""
    seen = by_winter(s, hit)
    of = {k: reported(s, v, hit) for k, v in laws.items()}
    expected = {k: by_winter(s, v) for k, v in of.items()}
    draws = {k: drawn(s, variance[k], v, seed) for k, v in of.items()}
    chance = {k: af.likelihood(seen, expected[k], draws[k]) for k in laws}
    own = next(iter(laws))
    inside, width = af.inside_and_width(seen, expected[own], draws[own])
    count = np.random.default_rng(13).poisson(draws[own])
    middle, low, high = np.quantile(count, [0.5, 0.05, 0.95], axis=0)
    great = np.argsort(-seen, kind="stable")[:7]
    ratio = middle[great] / np.maximum(seen[great], 1)
    return {"seen": seen, "expected": expected[own], "middle": middle, "low": low, "high": high, "great": great, "ratio": ratio, "inside": inside, "width": width,
            "chance": chance, "best": all(chance[own] > v for k, v in chance.items() if k != own), "in": int(((seen >= low) & (seen <= high)).sum())}  # fmt: skip


def rivals(s: dict) -> tuple[dict, dict]:
    v = af.frozen("release")["variance"]
    snow = af.snow_rate({"snow_3d": s["snow"]}, s["km2"])
    laws = {"law": s["rate"], "snowfall": snow, "snowfall, spread of the law": snow, "no weather": np.repeat(s["rate"].mean(0)[None], len(s["win"]), 0)}
    return laws, {"law": v, "snowfall": af.SNOW_VARIANCE, "snowfall, spread of the law": v, "no weather": v}


def power(records: int = 60) -> None:
    s = norway()
    laws, variance = rivals(s)
    g = np.random.default_rng(5)
    for source in ("law", "snowfall"):
        rate = laws[source] * SIZE / laws[source].sum()
        out = []
        for i in range(records):
            x = rate.copy()
            v = variance[source]
            storm = pd.factorize(np.nonzero(s["use"])[0] // af.STORM)[0]
            for p in range(3):
                c = s["part"] == p
                group = pd.factorize(s["group"][c])[0]
                f = g.gamma(1 / v["storm"], v["storm"], storm.max() + 1)[storm][:, None] * g.gamma(1 / v["group"], v["group"], (storm.max() + 1, group.max() + 1))[storm][:, group]
                x[:, c] *= f
            x *= g.gamma(1 / v["winter"], v["winter"], len(WINTERS))[s["win"] - WINTERS[0]][:, None]
            q = judge(s, g.random(x.shape) < 1 - np.exp(-x), laws, variance, 100 + i)
            out.append([(np.abs(np.log2(q["ratio"])) <= 1).sum() >= 5, q["inside"] >= 5, q["width"] <= af.WIDEST, q["best"], q["inside"] >= 5 and q["width"] <= af.WIDEST and q["best"], q["in"] >= 28])
        print(f"{records} records from {source}: R1, a, b, c, R1b, R2", np.mean(out, 0).round(2), flush=True)


def triggers(s: dict) -> tuple[np.ndarray, np.ndarray]:
    """The new trigger with the number of the present rule in every part; the limits come from the weather alone."""
    af.QUIET = QUIET
    new, limits = np.zeros(s["old"].shape, bool), np.zeros(3)
    for p in range(3):
        c = s["part"] == p
        n, q = s["old"][:, c].sum(), s["rate"][:, c]
        low, high = 1e-6, q.max()
        for _ in range(40):
            m = (low * high) ** 0.5
            low, high = (m, high) if af.above(q, m).sum() > n else (low, m)
        new[:, c], limits[p] = af.above(q, high), high
    return new, limits


def weather() -> None:
    s = norway()
    new, limits = triggers(s)
    for p, name in enumerate(PARTS):
        c = s["part"] == p
        print(f"{name}: {c.sum()} squares, {s['km2'][c].sum():.0f} km2, triggers {s['old'][:, c].sum()} and {new[:, c].sum()}, limit {limits[p]:.5f}, snowfall {s['snow'][:, c].mean():.1f} mm in three days")
    files = [NO / p / f for p in PARTS for f in ("pkg/forcing.f32", "m.f32", "tab/cells.csv")] + [BC / "m.f32", BC / "tab/cells.csv", af.LOGS / "raw/nve/events.json"]
    for f in files:
        print(hashlib.sha256(f.read_bytes()).hexdigest()[:16], f.relative_to(af.LOGS))


def test_release() -> None:
    s = norway()
    hit, _ = register(s)
    laws, variance = rivals(s)
    q = judge(s, hit, laws, variance)
    print(pd.DataFrame({"winter": WINTERS, "record": q["seen"].astype(int), "expected": q["expected"].round(1), "median": q["middle"], "5 %": q["low"], "95 %": q["high"]}).to_string(index=False))
    law, snow = reported(s, s["rate"], hit), reported(s, s["snow"], hit)
    terrain = reported(s, s["snow"] * s["km2"] ** 1.2, hit)
    one = np.ones(hit.size)
    areas = {k: af.curve(hit.ravel().astype(float), v.ravel(), one) for k, v in {"law": law, "snow": snow, "snow and terrain": terrain}.items()}
    better = {k: af.samples_curve(hit, law, v, s["win"], WINTERS) for k, v in {"snow": snow, "snow and terrain": terrain}.items()}
    # Largest three-day snowfall of a winter, mean of the squares, with the reported shares of the snowfall.
    largest = np.array([s["snow"][s["win"] == w].max(0).mean() for w in WINTERS])
    share = np.array([snow[s["win"] == w].sum() / s["snow"][s["win"] == w].sum() for w in WINTERS])
    ranks = spearmanr(q["expected"], q["seen"])[0], spearmanr(largest * share, q["seen"])[0]
    within = int((np.abs(np.log2(np.maximum(q["ratio"], 1e-9))) <= 1).sum())
    af.verdict("R1 (reported, does not decide)", within >= 5, f"{within} of 7: {dict(zip(WINTERS[q['great']].tolist(), q['ratio'].round(2).tolist(), strict=True))}")
    ok = [
        af.verdict("R1b", q["inside"] >= 5 and q["width"] <= af.WIDEST and q["best"], f"{q['inside']} of 7 inside, width {q['width']:.1f}, logarithm of the chance {({k: round(v, 1) for k, v in q['chance'].items()})}"),
        af.verdict("R2", q["in"] >= np.ceil(16 / 19 * len(WINTERS)), f"{q['in']} of {len(WINTERS)} winters within the 90 % spread"),
        af.verdict("R3", all(v >= 0.95 for v in better.values()), f"areas {({k: round(v, 4) for k, v in areas.items()})}, samples with a larger area {better}"),
        af.verdict("R4", ranks[0] > ranks[1], f"rank correlation of the winters {ranks[0]:.3f}, largest snowfall {ranks[1]:.3f}"),
    ]  # fmt: skip
    print("release, Norway", "PASS" if all(ok) else "FAIL")


def test_damage() -> None:
    s = norway()
    _, harm = register(s)
    new, _ = triggers(s)
    r = af.compare_rules(s["old"], new, harm, s["win"])
    print({k: round(float(v), 5) for k, v in r.items()}, "by part", [[round(float(af.beside(t[:, s["part"] == p])[harm[:, s["part"] == p]].mean()), 3) for t in (s["old"], new)] for p in range(3)])
    ok = [
        af.verdict("enough", harm.sum() >= 100, f"{harm.sum()} square days with damage"),
        af.verdict("S1", r["samples_more"] >= 0.95, f"found {r['found_new']:.4f} against {r['found_present']:.4f}, more in {r['samples_more']:.3f} of the samples"),
        af.verdict("S2", r["triggers_new"] <= 1.1 * r["triggers_present"] and r["per_trigger_new"] >= r["per_trigger_present"], f"triggers {r['triggers_new']} against {r['triggers_present']}"),
    ]  # fmt: skip
    print("damages, Norway", "PASS" if all(ok) else "FAIL")


def test_closures(half: str) -> None:
    """Closures by line of British Columbia; `half`: test, or fit for the half that was seen before the protocol."""
    law = af.frozen("release")
    days = pd.to_datetime((af.ROOT / "data/processed/austria/avalanche-2026/package/dates.txt").read_text().split())
    win, month, _ = af.calendar(days)
    use = np.isin(month, af.MONTHS) & np.isin(win, BC_WINTERS)
    lines = pd.read_csv(af.LOGS / "bc/lines.csv", dtype={"hwy": str})
    names = lines.hwy + "|" + lines.lat0.astype(str) + "|" + lines.lon0.astype(str)
    record = pd.read_csv(af.LOGS / f"bc/closures_{half}.csv", parse_dates=["start"])
    _, means, table = af.means_of(BC / "m.f32", len(pd.read_csv(BC / "tab/regions.csv")))
    f = af.release_features(np.asarray(means), days, table.km2.to_numpy(), range(1994, 2027))
    f |= {f"mean_{k}": f[k] for k in ("t3", "t15", "t30", "snow_3d")}  # a line stands alone
    rate = np.stack([af.rate_of(law, {k: v[:, [i]].astype("f8") for k, v in f.items()}, table.km2.to_numpy()[[i]])[:, 0] for i in range(len(table))], 1)
    more, result = np.zeros(len(BC_WINTERS)), {k: np.zeros(4) for k in ("law", "snow")}
    count = {k: np.zeros(len(BC_WINTERS)) for k in ("law", "snow", "record")}
    for i, u in enumerate(table.unit):
        q = record[record.line == names[u]]
        on = np.zeros(len(days), bool)
        for a, d in zip(q.start, q.days, strict=True):
            on[days.get_loc(a.normalize()) : days.get_loc((a + pd.Timedelta(days=d)).normalize()) + 1] = True
        closed = af.spells(on & use)
        if len(closed) < 10:
            continue
        count["record"] += [sum(win[x[0]] == w for x in closed) for w in BC_WINTERS]
        text = f"{names[u]:12s} {len(closed):3d} closures"
        for name, score in (("law", rate[:, i]), ("snow", f["snow_3d"][:, i])):
            limits = np.unique(np.quantile(score[use], np.linspace(0.6, 0.9999, 1200)))
            n = np.array([len(af.spells((score >= h) & use)) for h in limits])
            alarms = af.spells((score >= limits[np.nonzero(np.abs(n - len(closed)) == np.abs(n - len(closed)).min())[0][-1]]) & use)
            hit = np.array([any(a - 1 <= c <= b + 1 for a, b in alarms) for c, _ in closed])
            wrong = sum(not any(a - 1 <= d and c <= b + 1 for c, d in closed) for a, b in alarms)
            result[name] += [len(closed), len(alarms), hit.sum(), wrong]
            count[name] += [sum(win[x[0]] == w for x in alarms) for w in BC_WINTERS]
            more += (1 if name == "law" else -1) * np.array([hit[[win[c] == w for c, _ in closed]].sum() for w in BC_WINTERS])
            text += f"; {name} found {hit.sum()}, false {wrong} of {len(alarms)}"
        print(text)
    draw = np.random.default_rng(29).integers(0, len(BC_WINTERS), (af.SAMPLES, len(BC_WINTERS)))
    share = float((more[draw].sum(1) > 0).mean())
    a, b = result["law"], result["snow"]
    ranks = {k: float(spearmanr(count[k], count["record"])[0]) for k in ("law", "snow")}
    ok = [
        af.verdict("C1", a[2] > b[2] and share >= 0.8, f"found {a[2]:.0f} against {b[2]:.0f} of {a[0]:.0f}, more in {share:.3f} of the samples"),
        af.verdict("C2", a[3] <= b[3], f"alarms without a closure {a[3]:.0f} of {a[1]:.0f} against {b[3]:.0f} of {b[1]:.0f}"),
        af.verdict("C3", ranks["law"] >= ranks["snow"], f"rank correlation {ranks['law']:.3f} against {ranks['snow']:.3f}"),
        af.verdict("K1", a[2] / a[0] > 0.56, f"found {a[2] / a[0]:.3f}, above 0.56"),
        af.verdict("K2", a[3] / a[0] <= 0.36, f"without a closure {a[3] / a[0]:.3f}, at most 0.36"),
        af.verdict("K3", ranks["law"] >= 0.825, f"rank correlation {ranks['law']:.3f}, at least 0.825"),
    ]  # fmt: skip
    print(f"closures, British Columbia ({half}): against the snowfall", "PASS" if all(ok[:3]) else "FAIL", "; all criteria", "PASS" if all(ok) else "FAIL")


if __name__ == "__main__":
    if sys.argv[1] == "weather":
        weather()
    elif sys.argv[1] == "power":
        power()
    elif sys.argv[2] == "closures":
        test_closures(sys.argv[3] if len(sys.argv) > 3 else "test")
    else:
        {"release": test_release, "damage": test_damage}[sys.argv[2]]()
