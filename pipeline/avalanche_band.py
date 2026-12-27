"""Law of level 3 with less weight on small snowfalls, the display "2 to 3", and their one test on the winter 2025/26.

Protocol and criteria: docs/research/avalanche.md, section 27. Weather, features and ratings are read as in avalanche_blind.py (section 25);
the features come from its step `weather --to 2026`. No rating after April 2025 is read before `test`, and `test` needs the frozen laws.

Usage: uv run --project pipeline python -I pipeline/avalanche_band.py fit
       uv run --project pipeline python -I pipeline/avalanche_band.py download
       uv run --project pipeline python -I pipeline/avalanche_band.py test
`fit` leaves out each of four winters of Tyrol in turn, applies the conditions of the choice and writes docs/research/avalanche-2026/laws.json,
whose hash belongs into LAWS below. `download` fetches the ratings of the winter 2025/26 after the freeze and prints their hash and no level.
The hash belongs into RATINGS before `test`, which prints the verdicts, once.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np
import pandas as pd

sys.path.insert(0, str(Path(__file__).resolve().parent))
import avalanche_blind as blind

FROZEN = blind.ROOT / "docs/research/avalanche-2026"
LAWS = "a74d0f33aa9e365ad868038f566f0d4dc808213c9f00526c8618805592bfbd76"  # SHA-256 of laws.json; empty until the laws are frozen
FEATURES = "c677d68ef610654da5df6f8d0cda8267fa4ad4f7025f0c615c5747605266840a"  # SHA-256 of the features of the model that the test reads; frozen with the laws
RATINGS = "ed24b010c2971ec38e0285ae7197fbe08d6036736cc818e310ecf5c546beab3c"  # hash of the ratings of the winter 2025/26 (rule of section 25); downloaded after the freeze e88cd3c2
RAW = blind.ROOT / "data/logs/avalanche/raw"
DATA = blind.ROOT / "data/processed/austria/avalanche-2026"
URL = "https://static.avalanche.report/eaws_bulletins/{0}/{0}.ratings.json"

HELD = (2022, 2023, 2024, 2025)  # winters left out in turn, by the year in which they end
SUM_MM, DAY_MM = 5.0, 2.0  # snowfall below which the threshold terms are zero: three days, one day
MARKED = 0.22  # share of the region days of Tyrol inside the band
DAILY = ("snow_today_root", "snow_yesterday_root", "snow_day_before_root")
DRY = ("persistent", "skier_worst", "natural_mean", "wet", "wetting", "season_sin", "season_cos")
VARIANTS = {"L1": (False, 0), "L2": (True, 0), "L3": (True, 2006), "L4": (True, 2012)}  # dry terms, first winter of the fit


def terms(x: np.ndarray, base: dict, dry: bool) -> np.ndarray:
    """Terms of the new law from the features of the present one (last axis)."""
    at = base["features"].index
    out = x[..., : len(base["features"])].copy()
    total = 40 * x[..., at("new_snow_3d")]
    out[..., at("new_snow_3d_root")] = np.sqrt(np.maximum(0, total - SUM_MM) / 40)
    for name in DAILY:
        out[..., at(name)] = np.sqrt(np.maximum(0, 20 * x[..., at(name)] ** 2 - DAY_MM) / 20)
    if not dry:
        return out
    q = np.maximum(0, 1 - total / SUM_MM)
    more = [q] + [q * (x[..., at(n)] - base["mean"][at(n)]) / base["sd"][at(n)] for n in DRY]
    return np.concatenate([out, np.stack(more, -1)], -1)


def score(law: dict, x: np.ndarray) -> np.ndarray:
    """Score of levels 1 to 3 from the features of the present law, or from the terms of the new one if the law has a `base`."""
    t = terms(x, law["base"], law["dry"]) if "base" in law else x[..., : len(law["mean"])]
    return ((t - np.array(law["mean"])) / np.array(law["sd"])) @ np.array(law["weight"])


def levels(law: dict, x: np.ndarray) -> np.ndarray:
    """Levels; the law of level 4 is that of the present law and decides first."""
    old = law.get("base", law)
    level = 1 + np.searchsorted(law["cuts"], score(law, x), side="right")
    z = (x[..., : len(old["mean"])] - np.array(old["mean"])) / np.array(old["sd"])
    return np.where(z @ np.array(old["extreme"]["weight"]) >= old["extreme"]["limit"], 4, level)


def distance(law: dict, x: np.ndarray, level: np.ndarray) -> np.ndarray:
    """Distance of the score from the limit between 2 and 3; infinite at the levels 1 and 4, which are never marked."""
    return np.where((level == 2) | (level == 3), np.abs(score(law, x) - law["cuts"][1]), np.inf)


def variant(name: str, x: np.ndarray, y: np.ndarray, w: np.ndarray, base: dict, fit: np.ndarray) -> dict:
    """A variant of section 27 from the region days `fit` of Tyrol."""
    dry, first = VARIANTS[name]
    use = fit & (w >= first)
    late = use & (w >= 2006)
    t = terms(x, base, dry)
    n, at = len(base["features"]), base["features"].index
    mean = np.concatenate([base["mean"], np.zeros(t.shape[1] - n)])
    sd = np.concatenate([base["sd"], np.ones(t.shape[1] - n)])
    fresh = [at("new_snow_3d_root"), *(at(k) for k in DAILY), *range(n, t.shape[1])]
    mean[fresh], sd[fresh] = blind.rounded(t[use][:, fresh].mean(0)), blind.rounded(t[use][:, fresh].std(0))
    z = (t - mean) / sd
    weight = blind.rounded(blind.ordinal(z[use], y[use]))
    cuts = blind.rounded(np.quantile(z[late] @ np.array(weight), [np.mean(y[late] <= k) for k in (1, 2)]))
    names = [*base["features"], *(["dry", *(f"dry_{k}" for k in DRY)] if dry else [])]
    return {"features": names, "mean": mean.tolist(), "sd": sd.tolist(), "weight": weight, "cuts": cuts, "dry": dry, "base": base}


def held_figures(p: np.ndarray, y: np.ndarray, snow: np.ndarray) -> dict[str, float]:
    """Counts of the choice: `snow` is the snowfall of three days in mm."""
    small = (snow >= 5) & (snow <= 20)
    return blind.tyrol_figures(p, y) | {
        "right": int((p == y).sum()),
        "missed_dry": int(((p <= 2) & (y >= 3) & (snow < 5)).sum()),
        "false_small": int(((p >= 3) & (y <= 2) & small).sum()),
        "missed_all": int(((p <= 2) & (y >= 3)).sum()),
        "false_all": int(((p >= 3) & (y <= 2)).sum()),
    }


def choose(table: dict[str, dict[str, float]]) -> str | None:
    """The rule of section 27: all three conditions against the present law, then the most region days at the same level."""
    now = table["present"]
    ok = [
        k
        for k in VARIANTS
        if table[k]["same"] >= now["same"] + 0.01
        and table[k]["missed_dry"] <= 0.8 * now["missed_dry"]
        and table[k]["false_small"] <= 0.8 * now["false_small"]
    ]
    return max(ok, key=lambda k: table[k]["right"]) if ok else None


def tyrol(labels: Path) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Features, level of the bulletin and winter of the rated region days of Tyrol, 1994 to 2020 and November 2021 to April 2025."""
    days = pd.to_datetime((DATA / "package/dates.txt").read_text().split())
    x, level = blind.features(DATA / "features.f32", days)
    keep = np.asarray(days <= "2025-04-30")
    days, x, level = days[keep], x[keep], level[keep]
    regions = pd.read_csv(blind.PACKAGE / "avalanche/regions.csv").id.tolist()
    y = np.zeros(level.shape, int)
    record = np.load(labels)
    span = days.get_indexer(pd.date_range(end="2023-12-31", periods=len(record["Y"])))
    y[span] = np.where(record["S"] == 1, record["Y"], 0)
    w = blind.winter(days)
    y[w > 2020] = 0
    for first, last, folder in (("2021-11-01", "2024-04-30", "eaws-ratings"), ("2024-11-01", "2025-04-30", "eaws-ratings-2025")):
        part = np.asarray((days >= first) & (days <= last))
        y[part] = blind.ratings(RAW / folder, days[part], regions)
    use = (y > 0) & (level > 0) & np.array([r.startswith("AT-07") for r in regions])
    if (blind.levels(blind.present(), x[use]) != level[use]).mean() > 0.0001:
        raise SystemExit("the features are not those of the present law")
    return x[use], y[use], np.repeat(w[:, None], len(regions), 1)[use]


def fit(labels: Path) -> None:
    if LAWS:
        raise SystemExit("the laws are frozen")
    x, y, w = tyrol(labels)
    print("region days of Tyrol by winter:", {int(k): int(n) for k, n in zip(*np.unique(w, return_counts=True))})
    base = blind.present()
    held: dict[str, list[np.ndarray]] = {}
    for k in HELD:
        out = w == k
        held.setdefault("present", []).append(levels(base, x[out]))
        for name in VARIANTS:
            held.setdefault(name, []).append(levels(variant(name, x, y, w, base, ~out), x[out]))
    snow = 40 * x[:, base["features"].index("new_snow_3d")]
    truth, fell = (np.concatenate([v[w == k] for k in HELD]) for v in (y, snow))
    table = {name: held_figures(np.concatenate(p), truth, fell) for name, p in held.items()}
    print("\nTyrol, winters left out in turn\n" + pd.DataFrame(table).T.round(4).to_string())
    for i, k in enumerate(HELD):
        part = {n: held_figures(p[i], y[w == k], snow[w == k]) for n, p in held.items()}
        print(f"\nwinter {k - 1}/{k}\n" + pd.DataFrame(part).T.round(4).to_string())
    chosen = choose(table)
    print(f"\nchosen: {chosen}")
    laws = {"present": base, "a": variant(chosen, x, y, w, base, np.ones(len(y), bool)) if chosen else None}
    recent = x[np.isin(w, HELD)]
    width = {k: blind.rounded(np.quantile(distance(law, recent, levels(law, recent)), MARKED))[0] for k, law in laws.items() if law}
    print("half-width of the band:", width)
    regions = pd.read_csv(blind.PACKAGE / "avalanche/regions.csv").id.tolist()
    laws |= {"half_width": width, "chosen": chosen, "left_out": table, "regions": regions, "labels_sha256": blind.digest(labels)}
    FROZEN.mkdir(exist_ok=True)
    (FROZEN / "laws.json").write_text(json.dumps(laws, indent=1) + "\n")
    print(f"SHA-256 of laws.json: {blind.digest(FROZEN / 'laws.json')}")
    print(f"SHA-256 of the features: {blind.digest(DATA / 'features.f32')}")


def frozen() -> dict:
    path = FROZEN / "laws.json"
    if not LAWS or blind.digest(path) != LAWS or blind.digest(DATA / "features.f32") != FEATURES:
        raise SystemExit("the laws or the features are not the frozen ones")
    return json.loads(path.read_text())


def download(folder: Path) -> None:
    """Fetches the ratings of the test winter once and prints their number and hash, no level."""
    frozen()
    folder.mkdir(parents=True, exist_ok=True)
    days, missing = blind.season(2026), []
    for day in days:
        path = folder / f"{day.date()}.json"
        if path.exists():
            continue
        request = urllib.request.Request(URL.format(day.date()), headers={"User-Agent": "generic-research-client/1.0"})
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                path.write_bytes(answer.read())
        except OSError as error:
            missing.append(f"{day.date()} ({error})")
        time.sleep(0.15)
    print(f"{len(days) - len(missing)} of {len(days)} files; missing: {missing}")
    print(f"hash of the ratings: {blind.ratings_digest(folder, days)}")


def enough(record: np.ndarray) -> tuple[bool, bool]:
    """From the ratings alone: whether steps A and D can be judged, and whether level 4 may be quoted as shares."""
    high = record >= 3
    judged = (record > 0).sum() >= 5000 and high.sum() >= 500 and high.any(1).sum() >= 20
    return bool(judged), not blind.few(record)


def band_figures(level: np.ndarray, record: np.ndarray, marked: np.ndarray, use: np.ndarray) -> dict[str, float]:
    p, y, m = level[use], record[use], marked[use]
    same, false, missed = p == y, (p >= 3) & (y <= 2), (p <= 2) & (y >= 3)
    middle = (y == 2) | (y == 3)
    return {
        "days": len(y),
        "marked": float(m.mean()),
        "n_marked": int(m.sum()),
        "n_false": int(false.sum()),
        "false_in": blind.ratio(m & false, false),
        "missed_in": blind.ratio(m & missed, missed),
        "middle": blind.ratio(m & middle, m),
        "two": blind.ratio(m & (y == 2), m),
        "three": blind.ratio(m & (y == 3), m),
        "same": float(same.mean()),
        "inside": float(np.where(m, middle, same).mean()),
        "same_marked": blind.ratio(m & same, m),
        "same_other": blind.ratio(~m & same, ~m),
    }


def judge_a(old: dict, new: dict, nearer: float) -> dict[str, bool | None]:
    """A1 to A5 are those of section 25; A6 is A1 for the states besides Tyrol (group "others")."""
    checks = blind.judge_a({k: v for k, v in old.items() if k != "others"}, {k: v for k, v in new.items() if k != "others"}, nearer)
    a, b = old["others"], new["others"]
    excess = a["share_3_4"] - a["bulletin_3_4"]
    third = abs(b["share_3_4"] - b["bulletin_3_4"]) <= 2 / 3 * excess if excess >= 0.02 else None
    return checks | {"A6 distance a third smaller besides Tyrol": third}


def judge_d(f: dict[str, float], low: float) -> dict[str, bool | None]:
    """`f`: figures of the band over all states; `low`: gain of the range that 90 % of the samples reach."""
    many, days = f["n_marked"] >= 500, f["days"] >= 5000
    return {
        "D1 between 5 and 25 % marked": 0.05 <= f["marked"] <= 0.25 if days else None,
        "D2 at least a third of the false days marked": f["false_in"] >= 1 / 3 if f["n_false"] >= 300 else None,
        "D3 bulletin 2 or 3 on 80 % of the marked days": f["middle"] >= 0.8 if many else None,
        "D4 range 4 points more often right, 3 in 90 % of the samples": f["inside"] - f["same"] >= 0.04 and low >= 0.03 if days else None,
        "D5 level right 5 points less often where marked": f["same_marked"] <= f["same_other"] - 0.05 if many else None,
        "D6 bulletin 2 and 3 on at least 10 % each": min(f["two"], f["three"]) >= 0.1 if many else None,
    }


def decide(laws: dict, x: np.ndarray, use: np.ndarray, record: np.ndarray, state: np.ndarray, days: pd.DatetimeIndex) -> dict[str, str]:
    """Both steps on the region days `use` with a level of the model."""
    rated, times = (record > 0) & use, blind.samples(days)
    of = {k: levels(laws[k], x) for k in ("present", "a") if laws[k]}
    groups = {"all": np.ones(len(state), bool), "others": state != "T", **{s: state == s for s in np.unique(state)}}
    none = np.zeros_like(rated)
    result = {k: {g: blind.figures(v, record, rated & where, none) for g, where in groups.items()} for k, v in of.items()}
    for k, table in result.items():
        print(f"\n{k}\n{pd.DataFrame(table).T.drop(columns=['stays', 'n_leaves']).round(3).to_string()}")

    def total(mask: np.ndarray) -> np.ndarray:
        return times @ (mask & rated).sum(1)

    outcome, name = {}, "present"
    if "a" in of:
        gap = [abs(total(of[k] >= 3) - total(record >= 3)) for k in ("present", "a")]
        nearer = float(np.mean(gap[1] < gap[0]))
        print(f"\nStep A against the present law (distance smaller in {nearer:.3f} of the samples)")
        outcome["a"] = blind.verdict(judge_a(result["present"], result["a"], nearer))
        name = "a" if outcome["a"] == "PASSED" else "present"
    marked = distance(laws[name], x, of[name]) < laws["half_width"][name]
    month = np.asarray(days.month)[:, None]
    parts = {g: rated & where for g, where in groups.items()} | {f"month {m}": rated & (month == m) for m in blind.MONTHS}
    table = {g: band_figures(of[name], record, marked, part) for g, part in parts.items()}
    print(f"\nBand on the law `{name}`\n{pd.DataFrame(table).T.round(3).to_string()}")
    middle, same = (record == 2) | (record == 3), of[name] == record
    gain = (total(marked & middle) - total(marked & same)) / total(np.ones_like(rated))
    low = float(np.quantile(gain, 0.1))
    print(f"\nStep D (90 % of the samples gain at least {100 * low:.2f} points)")
    outcome["d"] = blind.verdict(judge_d(table["all"], low))
    return outcome


def test(folder: Path) -> None:
    laws, period = frozen(), blind.season(2026)
    if not RATINGS or blind.ratings_digest(folder, period) != RATINGS:
        raise SystemExit("the ratings of the winter 2025/26 are not the recorded files")
    record = blind.ratings(folder, period, laws["regions"])
    for k in (1, 3, 4):
        high = record >= k
        print(f"bulletins at level {k} or more: {high.sum()} region days on {high.any(1).sum()} days")
    judged, four = enough(record)
    print(f"steps judged: {judged}; level 4 as shares: {four}")
    if not judged:
        raise SystemExit("too few days: nothing is judged, and no level of the model is read")
    days = pd.to_datetime((DATA / "package/dates.txt").read_text().split())
    x, level = blind.features(DATA / "features.f32", days)
    at = days.get_indexer(period)
    x, level = x[at], level[at].astype(int)
    wrong = (levels(laws["present"], x) != level)[level > 0]
    print(f"present law against the model: {wrong.sum()} of {wrong.size} region days differ")
    if wrong.mean() > 0.0001:
        raise SystemExit("the model does not have the present law")
    print(decide(laws, x, level > 0, record, np.array([blind.STATES[r[3:5]] for r in laws["regions"]]), period))


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("step", choices=("fit", "download", "test"))
    p.add_argument("--labels", type=Path, default=blind.ROOT / "data/logs/avalanche/out/ext_labels.npz")
    p.add_argument("--ratings", type=Path, default=RAW / "eaws-ratings-2026")
    a = p.parse_args()
    if a.step == "fit":
        fit(a.labels)
    elif a.step == "download":
        download(a.ratings)
    else:
        test(a.ratings)


if __name__ == "__main__":
    main()
