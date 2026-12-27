"""Refit of the avalanche danger level on Tyrol, and its one test on the winter 2024/25.

Protocol and criteria: docs/research/avalanche.md, section 25. (The test of section 24 on January to April 2024 is the script of
commit 916d4796.) No rating after April 2024 is read before `test`, and `test` needs the frozen laws.

Usage: uv run --project pipeline python -I pipeline/avalanche_blind.py weather [--to 2024|2026]
       uv run --project pipeline python -I pipeline/avalanche_blind.py fit [--labels FILE] [--ratings DIR]
       uv run --project pipeline python -I pipeline/avalanche_blind.py test [--test-ratings DIR] [--reserve DIR]
`weather` builds the weather after the end of the package with the tools of the country build and the temperatures of the units moved to
their height, compares its December 2023 with the package, runs the model from 1993 and writes features and levels to
data/processed/austria/avalanche-<to>/. `fit` needs `--to 2024`: it fits the variants on Tyrol, chooses by winters left out and writes
docs/research/avalanche-2025/laws.json, whose hash belongs into LAWS below. `test` needs `--to 2026` and prints the verdicts, once.
Before all: `cargo build --release -p upstream-cli -p upstream-godot --example avalanche_hindcast --bins`.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import numpy as np
import pandas as pd
from scipy.optimize import minimize

ROOT = Path(__file__).resolve().parent.parent
FROZEN = ROOT / "docs/research/avalanche-2025"
PACKAGE = ROOT / "data/export/austria"
UNITS = ROOT / "data/processed/austria/units-50"
LAWS = "8606e0c344f0574473c962d041241c730072005c1ec66ff3c017c932f92c5c82"  # SHA-256 of laws.json; empty until the laws are frozen
RATINGS = "4c3b32425788cfb743ba8f6dbc29bfea87962c91ca20ea340f2d68cd84774ebb"
STATES = {"02": "K", "03": "NOE", "04": "OOE", "05": "S", "06": "St", "07": "T", "08": "V"}
MONTHS = (11, 12, 1, 2, 3, 4)
FIRST = 1993  # the record of Tyrol starts in the winter 1993/94
# Pieces of weather after the package: nodes of ERA5-Land, first and last year of SPARTACUS, first day taken.
PIECES = {2024: ("nodes-2024", 2023, 2024, "2024-01-01"), 2026: ("nodes-2026", 2024, 2026, "2024-05-20")}
NEXT = "snow_tomorrow_root"
ADDED = (2022, 2023, 2024)  # winters by the year in which they end
SAMPLES, BLOCK = 2000, 5


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def levels(law: dict, x: np.ndarray) -> np.ndarray:
    """Levels of a law from features (last axis), whose first columns are those of the law."""
    z = (x[..., : len(law["features"])] - np.array(law["mean"])) / np.array(law["sd"])
    level = 1 + np.searchsorted(law["cuts"], z @ np.array(law["weight"]), side="right")
    if "extreme" in law:
        level = np.where(z @ np.array(law["extreme"]["weight"]) >= law["extreme"]["limit"], len(law["cuts"]) + 2, level)
    return level


def run(*command: object) -> None:
    print("$", *command, flush=True)
    subprocess.run([str(c) for c in command], check=True, cwd=ROOT)


def link(target: Path, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.unlink(missing_ok=True)
    path.symlink_to(target.resolve())


def pieces(to: int, out: Path) -> dict[int, tuple[pd.DatetimeIndex, np.ndarray]]:
    """New weather by piece. Units with SPARTACUS get the height correction of the package, whose gradients come from 1961 to 1990;
    units abroad (0.9 % of the release terrain) take the reanalysis, scaled to the nearest unit with SPARTACUS over the years of the piece."""
    raw = ROOT / "data/processed/austria/spartacus-raw"
    python = [sys.executable, "-I"]
    found = {}
    for piece, (nodes, y0, y1, _) in PIECES.items():
        if piece > to:
            continue
        work = out / f"piece-{piece}"
        for name in ("RR", "TN", "TX"):
            for y in range(y0, y1 + 1):
                file = f"SPARTACUS2-DAILY_{name}_{y}.nc"
                folders = [ROOT / "data/raw/spartacus" / d / name / file for d in ("austria-full", "austria-2024", "austria-2026")]
                have = [f for f in folders if f.exists()]
                if not have:
                    raise SystemExit(f"{file} is missing: section 25 of the research page")
                link(have[0], work / "national" / name / file)
        grid = ROOT / "data/processed/austria/grid/dem"
        run(*python, "pipeline/export_spartacus.py", work / "national", grid, work / "gridded", "--national")
        run(*python, "pipeline/export_era5land.py", ROOT / "data/raw/era5land" / nodes, UNITS / "labels", work / "reanalysis",
            "--lattice", "0.2,0.3", "--nearest-available")  # fmt: skip
        if (work / "gridded/index.bin").read_bytes() != (raw / "index.bin").read_bytes():
            raise SystemExit("the cells of the new SPARTACUS files are not those of the package")
        for name in ("index.bin", "spartacus.json"):
            link(work / "gridded" / name, work / "gridded-long" / name)
        for y in range(1961, 1991):
            link(raw / str(y), work / "gridded-long" / str(y))
        for y in range(y0, y1 + 1):
            link(work / "gridded" / str(y), work / "gridded-long" / str(y))
        years = [*range(1961, 1991), *range(y0, y1 + 1)]
        (work / "gridded-long/years.txt").write_text("".join(f"{y}\n" for y in years))
        value = {}
        for name, gridded, overlap in (("covered", "gridded-long", "1961-1990"), ("abroad", "gridded", f"{y0}-{y1}")):
            run(ROOT / "target/release/upstream-cli", "forcing", UNITS, "--gridded", work / gridded, "--reanalysis", work / "reanalysis",
                "--out", work / name, "--overlap", overlap, "--check", f"{y0}-{y1}", "--min-coverage", 0, "--reanalysis-below", 0.5,
                "--rain-day-start", 7, "--elevation-raster", grid)  # fmt: skip
            days = pd.to_datetime((work / name / "dates.txt").read_text().split())
            value[name] = np.fromfile(work / name / "forcing.bin", "<f4").reshape(len(days), -1, 6)
        abroad = json.loads((work / "abroad/forcing.json").read_text())["reanalysis_units"]
        value["covered"][:, abroad] = value["abroad"][:, abroad]
        found[piece] = (days, value["covered"])
    return found


def weather(to: int, out: Path) -> None:
    """Package with the weather from 1993 to May of `to`, and the levels of the present law on it. Prints no level."""
    shutil.rmtree(out, ignore_errors=True)
    basin = json.loads((PACKAGE / "basin.json").read_text())
    units = basin["units"]
    old_days = pd.to_datetime((PACKAGE / "dates.txt").read_text().split())
    old = np.memmap(PACKAGE / "forcing.f32", "<f4", "r").reshape(len(old_days), units, 6)
    new = pieces(to, out)
    abroad = json.loads((out / "piece-2024/abroad/forcing.json").read_text())["reanalysis_units"]
    used = np.setdiff1d(pd.read_csv(PACKAGE / "avalanche/region_cells.csv").unit.unique(), abroad)
    print("December 2023, package and new weather")
    compare(old_days, old, *new[2024], used)
    if to > 2024:
        print("May 2024, first and second piece")
        compare(*new[2024], *new[2026], used)
    keep = old_days >= pd.Timestamp(FIRST, 1, 1)
    days, value = old_days[keep], [old[keep]]
    for piece in new:
        start = pd.Timestamp(PIECES[piece][3])
        value = [np.concatenate(value)[days < start]]
        days = days[days < start].append(new[piece][0][new[piece][0] >= start])
        value.append(new[piece][1][new[piece][0] >= start])
    value = np.concatenate(value)
    if (days[1:] - days[:-1] != pd.Timedelta(days=1)).any() or days[-1] < pd.Timestamp(to, 4, 30) or len(days) != len(value):
        raise SystemExit(f"the weather has gaps or ends on {days[-1].date()}")
    package(out / "package", days, value, basin)
    hindcast(out / "package", out / "features.f32", FIRST)
    # The same with the new weather already in December 2023: the levels of the game have to come out of it.
    swap = value.copy()
    a, b = days.get_indexer(d := pd.date_range("2023-12-02", "2023-12-31")), new[2024][0].get_indexer(d)
    swap[a] = new[2024][1][b]
    package(out / "swapped", days, swap, basin)
    hindcast(out / "swapped", out / "swapped.f32", 2023)
    x, level = features(out / "features.f32", days)
    other = features(out / "swapped.f32", days)[1]
    print(f"levels of December 2023, new weather against package: {(level[a] != other[a]).sum()} of {level[a].size} region days differ")
    spent = (level > 0) & np.asarray(days < pd.Timestamp("2024-05-01"))[:, None]
    wrong = (levels(present(), x) != level)[spent]
    print(f"present law against the model, 1993 to April 2024: {wrong.sum()} of {wrong.size} region days differ")
    if (level[a] != other[a]).mean() > 0.01 or wrong.mean() > 0.0001:
        raise SystemExit("the levels are not those of the game")


def package(folder: Path, days: pd.DatetimeIndex, value: np.ndarray, basin: dict) -> None:
    for path in PACKAGE.iterdir():
        if path.name not in ("forcing.f32", "dates.txt", "basin.json", "discharge_m3s.f32", "manifest.json", "cache"):
            link(path, folder / path.name)
    value.astype("<f4").tofile(folder / "forcing.f32")
    (folder / "dates.txt").write_text("".join(f"{d.date()}\n" for d in days))
    np.full(len(days), np.nan, "<f4").tofile(folder / "discharge_m3s.f32")
    span = {"days": len(days), "first_date": str(days[0].date()), "last_date": str(days[-1].date())}
    (folder / "basin.json").write_text(json.dumps(basin | span))


def hindcast(folder: Path, dump: Path, start: int) -> None:
    run(ROOT / "target/release/examples/avalanche_hindcast", folder, PACKAGE / "avalanche", "--from", start, "--dump", dump)


def present() -> dict:
    """The law of the region table."""
    region = tomllib.loads((ROOT / "regions/austria/avalanche.toml").read_text())["region"]
    names = list(region["features"])
    mean, sd, weight = ([region["features"][n][i] for n in names] for i in range(3))
    extreme = {"limit": region["extreme"]["limit"], "weight": [region["extreme"]["weights"][n] for n in names]}
    return {"features": names, "mean": mean, "sd": sd, "weight": weight, "cuts": region["cuts"], "extreme": extreme}


def compare(old_days: pd.DatetimeIndex, old: np.ndarray, new_days: pd.DatetimeIndex, new: np.ndarray, units: np.ndarray) -> None:
    """The common days of the new weather and the package have to agree. The first day has no rain of the day before, the last no
    hours of the next morning."""
    both = old_days.intersection(new_days)[1:-1]
    a = old[old_days.get_indexer(both)][:, units]
    b = new[new_days.get_indexer(both)][:, units]
    worst = np.abs(a - b).max((0, 1))
    names = ("precipitation", "t_min", "t_max", "vapour pressure", "radiation", "wind")
    print(f"{len(both)} common days, {len(units)} units, largest differences:", dict(zip(names, worst.round(5).tolist())))
    if len(both) < 20 or (worst > 0.01).any():
        raise SystemExit("the new weather is not that of the package on the common days")


def features(dump: Path, days: pd.DatetimeIndex) -> tuple[np.ndarray, np.ndarray]:
    """Features of the present law and, last, the snowfall of the next day; no snowfall after the last day of the season."""
    level = np.fromfile(f"{dump}.levels", "u1").reshape(len(days), -1)
    n = len(present()["features"])
    x = np.fromfile(dump, "<f4").reshape(-1, level.shape[1], n).astype(float)
    x = np.concatenate([np.zeros((len(days) - len(x), *x.shape[1:])), x])
    today = x[..., present()["features"].index("snow_today_root")]
    return np.concatenate([x, np.concatenate([today[1:], 0 * today[:1]])[..., None]], 2), level


def ratings(folder: Path, days: pd.DatetimeIndex, ids: list[str]) -> np.ndarray:
    """Highest rating by day and region, 4 for 4 and 5, 0 without one. A coarser or finer code of a region counts for it."""
    out = np.zeros((len(days), len(ids)), int)
    for i, day in enumerate(days):
        path = folder / f"{day.date()}.json"
        if not path.exists():
            continue
        given = json.loads(path.read_text())["maxDangerRatings"]
        given = {k: int(v) for k, v in given.items() if k.startswith("AT") and ":" not in k and v and v > 0}
        for j, region in enumerate(ids):
            if region in given:
                value = given[region]
            else:
                near = [v for k, v in given.items() if region.startswith(f"{k}-") and len(k) > 5]
                near = near or [v for k, v in given.items() if k.startswith(f"{region}-")]
                value = max(near, default=0)
            out[i, j] = min(value, 4)
    return out


def winter(days: pd.DatetimeIndex) -> np.ndarray:
    return np.asarray(days.year + (days.month >= 9))


def ordinal(z: np.ndarray, y: np.ndarray) -> np.ndarray:
    """Weights of a proportional odds model of the levels 1 to 4, ridge penalty 1 (as the present law was fitted)."""
    y, n = y - 1, z.shape[1]

    def loss(t: np.ndarray) -> tuple[float, np.ndarray]:
        b, step = t[:n], np.exp(t[n + 1 :])
        cut = np.concatenate([[-1e3], t[n] + np.concatenate([[0], np.cumsum(step)]), [1e3]])
        e = z @ b
        hi, lo = (1 / (1 + np.exp(np.clip(e - cut[y + k], -500, 500))) for k in (1, 0))
        p = np.maximum(hi - lo, 1e-12)
        dh, dl = hi * (1 - hi) / p, lo * (1 - lo) / p
        gc = np.array([dl[y == j + 1].sum() - dh[y == j].sum() for j in range(3)])
        grad = [z.T @ (dh - dl) + b, [gc.sum()], step * [gc[1:].sum(), gc[2]]]
        return -np.log(p).sum() + 0.5 * b @ b, np.concatenate(grad)

    f = np.cumsum(np.bincount(y, minlength=4) / len(y))[:-1]
    c = np.log(f / (1 - f))
    start = np.concatenate([np.zeros(n), [c[0]], np.log(np.diff(c))])
    return minimize(loss, start, jac=True, method="L-BFGS-B", options={"maxiter": 500}).x[:n]


def logistic(z: np.ndarray, four: np.ndarray) -> np.ndarray:
    """Weights of the law of level 4, penalty 100 (section 22)."""

    def loss(b: np.ndarray) -> tuple[float, np.ndarray]:
        e = z @ b[1:] + b[0]
        g = 1 / (1 + np.exp(-e)) - four
        return np.logaddexp(0, e).sum() - four @ e + 50 * b[1:] @ b[1:], np.concatenate([[g.sum()], z.T @ g + 100 * b[1:]])

    start = np.concatenate([[-3], np.zeros(z.shape[1])])
    return minimize(loss, start, jac=True, method="L-BFGS-B", options={"maxiter": 500}).x[1:]


def rounded(v: np.ndarray) -> list[float]:
    return [float(f"{x:.6g}") for x in np.atleast_1d(v)]


def variants(x: np.ndarray, y: np.ndarray, w: np.ndarray, base: dict, added: tuple[int, ...]) -> dict[str, dict]:
    """The variants of section 25 from the region days `x`, `y` of Tyrol in the winters `w`; `added` of the new winters are used."""
    new = np.isin(w, added)
    fit = (w <= 2020) | new
    late = (w >= 2006) & fit
    mean, sd = np.array(base["mean"]), np.array(base["sd"])
    z = (x[:, :-1] - mean) / sd

    def limits(weight: list[float], use: np.ndarray) -> list[float]:
        return rounded(np.quantile(z[use] @ np.array(weight), [np.mean(y[use] <= k) for k in (1, 2)]))

    weight = rounded(ordinal(z[fit], y[fit]))
    out = {
        "A1": base | {"cuts": limits(base["weight"], new)},
        "A2": base | {"cuts": limits(base["weight"], late)},
        "A3": base | {"weight": weight, "cuts": limits(weight, late)},
    }
    m, s = rounded(x[fit, -1].mean()), rounded(x[fit, -1].std())
    longer = {"features": [*base["features"], NEXT], "mean": base["mean"] + m, "sd": base["sd"] + s, "weight": [*base["weight"], 0.0]}
    for name, law in (("B1", base), ("B2", base | longer)):
        q = (x[:, : len(law["features"])] - np.array(law["mean"])) / np.array(law["sd"])
        b = rounded(logistic(q[fit], (y[fit] == 4).astype(float)))
        limit = rounded(np.quantile(q[late] @ np.array(b), 1 - np.mean(y[late] == 4)))[0]
        out[name] = law | {"extreme": {"limit": limit, "weight": b}}
    return out


def choose(table: dict[str, dict[str, float]]) -> tuple[str | None, str | None]:
    """The rule of section 25 on the winters left out: A by the same level, B by the days at level 4 found without more false alarms."""
    now = table["present"]
    a = max(("A1", "A2", "A3"), key=lambda k: table[k]["same"])
    ok = [k for k in ("B1", "B2") if table[k]["found"] > now["found"] and table[k]["false"] <= now["false"]]
    b = max(ok, key=lambda k: table[k]["found"]) if ok else None
    return a if table[a]["same"] > now["same"] else None, b


def fit(out: Path, labels: Path, folder: Path) -> None:
    """Fits on Tyrol only, chooses, and writes the laws to freeze."""
    if LAWS:
        raise SystemExit("the laws are frozen")
    days = pd.to_datetime((out / "package/dates.txt").read_text().split())
    if days[-1] > pd.Timestamp("2024-05-31"):
        raise SystemExit("the fit takes no weather after May 2024: use the folder of `weather --to 2024`")
    x, level = features(out / "features.f32", days)
    regions = pd.read_csv(PACKAGE / "avalanche/regions.csv").id.tolist()
    tyrol = np.array([r.startswith("AT-07") for r in regions])
    y = np.zeros(level.shape, int)
    record = np.load(labels)  # Y: level by day and region up to 31 December 2023; S: 1 for the record of Tyrol
    span = days.get_indexer(pd.date_range(end="2023-12-31", periods=len(record["Y"])))
    y[span] = np.where(record["S"] == 1, record["Y"], 0)
    w = winter(days)
    y[w > 2020] = 0
    late = np.asarray((days >= "2021-11-01") & (days <= "2024-04-30"))
    y[late] = ratings(folder, days[late], regions)
    use = (y > 0) & (level > 0) & tyrol
    w = np.repeat(w[:, None], len(regions), 1)[use]
    x, y = x[use], y[use]
    print("region days of Tyrol by winter:", {int(k): int(n) for k, n in zip(*np.unique(w, return_counts=True))})
    base = present()
    held, given = {}, {}
    for k in ADDED:
        out_ = w == k
        laws = {"present": base} | variants(x, y, w, base, tuple(j for j in ADDED if j != k))
        for name, law in laws.items():
            held.setdefault(name, []).append(levels(law, x[out_]))
        given[k] = y[out_]
    truth = np.concatenate(list(given.values()))
    table = {name: tyrol_figures(np.concatenate(p), truth) for name, p in held.items()}
    print("\nTyrol, winters left out in turn\n" + pd.DataFrame(table).T.round(4).to_string())
    for i, k in enumerate(ADDED):
        print(f"\nwinter {k - 1}/{k}\n" + pd.DataFrame({n: tyrol_figures(p[i], given[k]) for n, p in held.items()}).T.round(4).to_string())
    a, b = choose(table)
    print(f"\nchosen: step A {a}, step B {b}")
    final = variants(x, y, w, base, ADDED)
    laws = {"present": base, "a": final[a] if a else None, "b": final[b] if b else None}
    # Step B on top of A: the law of level 4 does not depend on the other limits, so it is the same one with the first law of A.
    both = None
    if a and b:
        first = {k: final[a][k] for k in ("weight", "cuts")}
        both = final[b] | {"cuts": first["cuts"], "weight": first["weight"] + [0.0] * (len(final[b]["weight"]) - len(first["weight"]))}
    laws |= {"b_on_a": both, "chosen": {"a": a, "b": b}, "left_out": table, "regions": regions, "labels_sha256": digest(labels)}
    FROZEN.mkdir(exist_ok=True)
    (FROZEN / "laws.json").write_text(json.dumps(laws, indent=1) + "\n")
    print(f"SHA-256 of laws.json: {digest(FROZEN / 'laws.json')}")


def tyrol_figures(p: np.ndarray, y: np.ndarray) -> dict[str, float]:
    four, given = p == 4, y == 4
    return {
        "days": len(y),
        "same": float(np.mean(p == y)),
        "share_3_4": float(np.mean(p >= 3)),
        "bulletin_3_4": float(np.mean(y >= 3)),
        "share_4": float(four.mean()),
        "bulletin_4": float(given.mean()),
        "found": ratio(four & given, given),
        "false": ratio(four & ~given, four),
    }


def ratio(part: np.ndarray, whole: np.ndarray) -> float:
    return float(part.sum() / whole.sum()) if whole.any() else float("nan")


def frozen() -> dict:
    path = FROZEN / "laws.json"
    if not LAWS or digest(path) != LAWS:
        raise SystemExit("laws.json is not frozen: its hash is not the one in this script")
    return json.loads(path.read_text())


def ratings_digest(folder: Path, days: pd.DatetimeIndex) -> str:
    lines = [f"{d.date()} {digest(folder / f'{d.date()}.json')}\n" for d in days if (folder / f"{d.date()}.json").exists()]
    return hashlib.sha256("".join(lines).encode()).hexdigest()


def season(year: int) -> pd.DatetimeIndex:
    return pd.date_range(f"{year - 1}-11-01", f"{year}-04-30")


def few(record: np.ndarray) -> bool:
    """Too little at level 4 in the bulletins to judge step B: fewer than 60 region days or fewer than 4 days."""
    return (record == 4).sum() < 60 or (record == 4).any(1).sum() < 4


def samples(days: pd.DatetimeIndex, seed: int = 25) -> np.ndarray:
    """How often each day counts in 2,000 samples of the five-day blocks of the seasons (samples x days)."""
    start = pd.to_datetime([f"{w - 1}-11-01" for w in winter(days)])
    block = pd.factorize(winter(days) * 100 + np.asarray((days - start).days) // BLOCK)[0]
    n = block.max() + 1
    draw = np.random.default_rng(seed).integers(0, n, (SAMPLES, n))
    return np.array([np.bincount(d, minlength=n)[block] for d in draw])


def figures(level: np.ndarray, record: np.ndarray, use: np.ndarray, leaves: np.ndarray) -> dict[str, float]:
    """Agreement on the region days `use`; `leaves`: first days on which the bulletin leaves level 4."""
    p, y, left = level[use], record[use], leaves & use
    return tyrol_figures(p, y) | {
        "found_3_4": ratio((p >= 3) & (y >= 3), y >= 3),
        "n_3_4": int((y >= 3).sum()),
        "n_4": int((y == 4).sum()),
        "model_4": int((p == 4).sum()),
        "stays": ratio((level == 4) & left, left),
        "n_leaves": int(left.sum()),
    }


def judge_a(old: dict, new: dict, nearer: float) -> dict[str, bool | None]:
    """`old`, `new`: figures by state and for "all"; `nearer`: share of the samples in which the distance falls."""
    a, b = old["all"], new["all"]
    excess = a["share_3_4"] - a["bulletin_3_4"]
    states = [s for s in old if s != "all" and old[s]["days"] >= 1000]
    return {
        "A1 distance of the share at 3 or 4 a third smaller": abs(b["share_3_4"] - b["bulletin_3_4"]) <= 2 / 3 * excess if excess >= 0.02 else None,
        "A2 smaller in 90 % of the samples": nearer >= 0.9 if excess >= 0.02 else None,
        "A3 same level 1 point more": b["same"] >= a["same"] + 0.01 if a["days"] >= 5000 else None,
        "A4 days at 3 or 4 found at most 5 points fewer": b["found_3_4"] >= a["found_3_4"] - 0.05 if a["n_3_4"] >= 500 else None,
        "A5 same level in no state more than 1 point lower": all(new[s]["same"] >= old[s]["same"] - 0.01 for s in states) if states else None,
    }


def judge_b(old: dict, new: dict, more: float, enough: bool) -> dict[str, bool | None]:
    """`enough`: level 4 in the bulletins on enough region days and days; `more`: share of the samples in which more are found."""
    a, b = old["all"], new["all"]
    return {
        "B1 days at 4 found 5 points more": b["found"] >= a["found"] + 0.05 if enough else None,
        "B2 more in 80 % of the samples": more >= 0.8 if enough else None,
        "B3 false alarms at 4 not higher": b["false"] <= a["false"] if enough and min(a["model_4"], b["model_4"]) >= 30 else None,
        "B4 kept at 4 at most 3 points more": b["stays"] <= a["stays"] + 0.03 if a["n_leaves"] >= 30 else None,
        "B5 same level at most 0.5 points lower": b["same"] >= a["same"] - 0.005 if a["days"] >= 5000 else None,
    }


def verdict(checks: dict[str, bool | None]) -> str:
    """One criterion that fails decides; `None` could not be judged."""
    for name, ok in checks.items():
        print(f"  {name}: {'not judged' if ok is None else 'met' if ok else 'NOT met'}")
    outcome = "FAILED" if False in checks.values() else "UNDECIDED" if None in checks.values() else "PASSED"
    print(outcome)
    return outcome


def decide(of: dict[str, np.ndarray], record: np.ndarray, use: np.ndarray, state: np.ndarray, days: pd.DatetimeIndex) -> dict[str, str]:
    """`of`: levels of "present" and, where the step was not given up, "a", "b" (on the present law) and "b_on_a"."""
    rated = (record > 0) & use
    leaves = np.zeros_like(rated)
    leaves[1:] = (record[:-1] == 4) & (record[1:] > 0) & (record[1:] < 4)
    leaves[1:][winter(days)[1:] != winter(days)[:-1]] = False
    groups = {"all": np.ones(len(state), bool), **{s: state == s for s in np.unique(state)}}
    result = {name: {g: figures(level, record, rated & where, leaves) for g, where in groups.items()} for name, level in of.items()}
    for name, table in result.items():
        print(f"\n{name}\n{pd.DataFrame(table).T.round(3).to_string()}")
    times = samples(days)

    def total(mask: np.ndarray) -> np.ndarray:
        return times @ (mask & rated).sum(1)

    outcome, base = {}, "present"
    if "a" in of:
        distance = [abs(total(of[k] >= 3) - total(record >= 3)) for k in ("present", "a")]
        nearer = float(np.mean(distance[1] < distance[0]))
        print(f"\nStep A against the present law (distance smaller in {nearer:.3f} of the samples)")
        outcome["a"] = verdict(judge_a(result["present"], result["a"], nearer))
        base = "a" if outcome["a"] == "PASSED" else "present"
    if "b" in of:
        new = "b_on_a" if base == "a" else "b"
        found = [total((of[k] == 4) & (record == 4)) for k in (base, new)]
        more = float(np.mean(found[1] > found[0]))
        print(f"\nStep B against {base} (more days at level 4 found in {more:.3f} of the samples)")
        outcome["b"] = verdict(judge_b(result[base], result[new], more, not few(np.where(rated, record, 0))))
    return outcome


def test(out: Path, folder: Path, reserve: Path) -> None:
    laws = frozen()
    if ratings_digest(folder, season(2025)) != RATINGS:
        raise SystemExit("the ratings of the winter 2024/25 are not the frozen files")
    period, record = season(2025), ratings(folder, season(2025), laws["regions"])
    print(f"bulletins, winter 2024/25: {(record == 4).sum()} region days at level 4 on {(record == 4).any(1).sum()} days")
    if few(record):
        more = season(2026)
        if not all((reserve / f"{d.date()}.json").exists() for d in more):
            raise SystemExit(f"too few: the winter 2025/26 is added, its ratings are missing in {reserve}")
        print(f"too few: the winter 2025/26 is added, SHA-256 of its ratings {ratings_digest(reserve, more)}")
        period, record = period.append(more), np.concatenate([record, ratings(reserve, more, laws["regions"])])
    days = pd.to_datetime((out / "package/dates.txt").read_text().split())
    x, level = features(out / "features.f32", days)
    at = days.get_indexer(period)
    x, level = x[at], level[at].astype(int)
    of = {k: levels(laws[k], x) for k in ("present", "a", "b", "b_on_a") if laws[k]}
    wrong = (of["present"] != level)[level > 0]
    print(f"present law against the model: {wrong.sum()} of {wrong.size} region days differ")
    if wrong.mean() > 0.0001:
        raise SystemExit("the model does not have the present law")
    print(decide(of, record, level > 0, np.array([STATES[r[3:5]] for r in laws["regions"]]), period))


def main() -> None:
    logs = ROOT / "data/logs/avalanche"
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("step", choices=("weather", "fit", "test"))
    p.add_argument("--to", type=int, choices=tuple(PIECES), default=2024)
    p.add_argument("--labels", type=Path, default=logs / "out/ext_labels.npz")
    p.add_argument("--ratings", type=Path, default=logs / "raw/eaws-ratings")
    p.add_argument("--test-ratings", type=Path, default=logs / "raw/eaws-ratings-2025")
    p.add_argument("--reserve", type=Path, default=logs / "raw/eaws-ratings-2026")
    a = p.parse_args()
    folder = ROOT / "data/processed/austria"
    if a.step == "weather":
        weather(a.to, folder / f"avalanche-{a.to}")
    elif a.step == "fit":
        fit(folder / "avalanche-2024", a.labels, a.ratings)
    else:
        test(folder / "avalanche-2026", a.test_ratings, a.reserve)


if __name__ == "__main__":
    main()
