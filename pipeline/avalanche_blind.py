"""The one blind test of the avalanche danger level on January to April 2024.

Protocol, criteria and the request for the weather: docs/research/avalanche.md, section 24. The laws and the levels of the model
(docs/research/avalanche-2024/) were committed before the weather of 2024 was in a working copy; the hashes are checked here.
Nothing is fitted.

Usage: uv run --project pipeline python -I pipeline/avalanche_blind.py weather [--nodes DIR] [--gridded DIR] [--year 2024]
       uv run --project pipeline python -I pipeline/avalanche_blind.py test [--ratings DIR]
`weather` builds the weather from September to May with the tools of the country build, compares its December with the package,
runs the model and writes its features and levels to data/processed/austria/avalanche-<year>/. It never opens a rating.
`test` compares the levels with the ratings of the warning services and prints the verdicts. It needs the first command, and
`cargo build --release -p upstream-cli -p upstream-godot --example avalanche_hindcast --bins` before that.
`--year 2023` with the nodes cut to December 2022 to May 2023 rehearses `weather` against the package.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parent.parent
FROZEN = ROOT / "docs/research/avalanche-2024"
PACKAGE = ROOT / "data/export/austria"
UNITS = ROOT / "data/processed/austria/units-50"
HASHES = {"laws.json": "5d8e827acdeae1d55c6adab1751dd2e4983d98cb2a7264450c2603c67e4160dd", "reference.csv": "e1f56db7c46b0ba4ba61cad601056dad07c1049fd4ba20700cf023c00c212f1f"}
RATINGS = "286c9f0c631b71176aeb38f41617a1e43b74750ad9bfe0f4f048be6ccf4566a1"
STATES = {"02": "K", "03": "NOE", "04": "OOE", "05": "S", "06": "St", "07": "T", "08": "V"}
RIM = ("NOE", "OOE")
LEAST_RIM = 15  # region days at level 4 in the bulletins of the rim, below which its share found is not judged
LEAST_ALL = 100  # the same for all regions
LEAST_LEAVES = 50  # regions that leave level 4 in the bulletins, below which the days after a storm are not judged
LEAST_EXCESS = 0.005  # excess of level 4 at the rim, below which there is nothing to correct
DRAWS = 2000
BLOCK = 5  # days


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def frozen(folder: Path = FROZEN) -> dict:
    for name, want in HASHES.items():
        if digest(folder / name) != want:
            raise SystemExit(f"{name} is not the frozen file ({digest(folder / name)})")
    return json.loads((folder / "laws.json").read_text())


def levels(law: dict, x: np.ndarray, names: list[str]) -> np.ndarray:
    """Levels of a law from features (days x regions x features) named `names`."""
    z = (x[..., [names.index(n) for n in law["features"]]] - np.array(law["mean"])) / np.array(law["sd"])
    level = 1 + np.searchsorted(law["cuts"], z @ np.array(law["weight"]), side="right")
    if "extreme" in law:
        level = np.where(z @ np.array(law["extreme"]["weight"]) >= law["extreme"]["limit"], len(law["cuts"]) + 2, level)
    return level


def corrected(x: np.ndarray, names: list[str], law: dict, snow_max_mm: list[float]) -> tuple[np.ndarray, list[str]]:
    """Features of the candidate: drift that saturates, and the snowfall of three days against its usual yearly maximum."""
    x = x.copy()
    for n in law["saturated"]:
        x[..., names.index(n)] /= 1 + x[..., names.index(n)]
    ratio = x[..., names.index("new_snow_3d")] * 40 / np.array(snow_max_mm)
    return np.concatenate([x, ratio[..., None], np.sqrt(ratio)[..., None]], 2), [*names, "snow_ratio", "snow_ratio_root"]


def run(*command: object) -> None:
    print("$", *command, flush=True)
    subprocess.run([str(c) for c in command], check=True, cwd=ROOT)


def link(target: Path, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.unlink(missing_ok=True)
    path.symlink_to(target.resolve())


def weather(year: int, nodes: Path, gridded: Path, out: Path) -> None:
    """Package with the weather from January of the year before to May of `year`, and the levels of the model on it."""
    laws = frozen()
    if not nodes.is_dir():
        raise SystemExit(f"{nodes} is missing: section 24 of the research page")
    shutil.rmtree(out, ignore_errors=True)
    for name in ("RR", "TN", "TX"):
        for y in (year - 1, year):
            file = f"SPARTACUS2-DAILY_{name}_{y}.nc"
            # The new year lies in a folder of its own: the country build takes every year that it finds in the other one.
            found = [d / name / file for d in (gridded, ROOT / "data/raw/spartacus/austria-full") if (d / name / file).exists()]
            if not found:
                raise SystemExit(f"{gridded / name / file} is missing: section 24 of the research page")
            link(found[0], out / "national" / name / file)
    python = [sys.executable, "-I"]
    run(*python, "pipeline/export_spartacus.py", out / "national", ROOT / "data/processed/austria/grid/dem", out / "gridded", "--national")
    run(*python, "pipeline/export_era5land.py", nodes, UNITS / "labels", out / "reanalysis", "--lattice", "0.2,0.3", "--nearest-available")
    # The units abroad (0.9 % of the release terrain) take the reanalysis, scaled to the nearest unit with SPARTACUS over these months.
    run(ROOT / "target/release/upstream-cli", "forcing", UNITS, "--gridded", out / "gridded", "--reanalysis", out / "reanalysis",
        "--out", out / "forcing", "--overlap", f"{year - 1}-{year}", "--check", f"{year - 1}-{year}", "--min-coverage", 0,
        "--reanalysis-below", 0.5, "--rain-day-start", 7)  # fmt: skip
    units = json.loads((PACKAGE / "basin.json").read_text())["units"]
    old_days = pd.to_datetime((PACKAGE / "dates.txt").read_text().split())
    old = np.memmap(PACKAGE / "forcing.f32", "<f4", "r").reshape(len(old_days), units, 6)
    new_days = pd.to_datetime((out / "forcing/dates.txt").read_text().split())
    new = np.fromfile(out / "forcing/forcing.bin", "<f4").reshape(len(new_days), units, 6)
    abroad = json.loads((out / "forcing/forcing.json").read_text())["reanalysis_units"]
    cells = pd.read_csv(PACKAGE / "avalanche/region_cells.csv")
    used = np.setdiff1d(cells.unit.unique(), abroad)
    compare(old_days, old, new_days, new, used)
    start = pd.Timestamp(year, 1, 1)
    keep, add = (old_days >= pd.Timestamp(year - 1, 1, 1)) & (old_days < start), new_days >= start
    days = old_days[keep].append(new_days[add])
    if (days[1:] - days[:-1] != pd.Timedelta(days=1)).any() or days[-1] < pd.Timestamp(year, 4, 30):
        raise SystemExit(f"the weather has gaps or ends on {days[-1].date()}")
    package = out / "package"
    for path in PACKAGE.iterdir():
        if path.name not in ("forcing.f32", "dates.txt", "basin.json", "discharge_m3s.f32", "manifest.json", "cache"):
            link(path, package / path.name)
    np.concatenate([old[keep], new[add]]).astype("<f4").tofile(package / "forcing.f32")
    (package / "dates.txt").write_text("".join(f"{d.date()}\n" for d in days))
    np.full(len(days), np.nan, "<f4").tofile(package / "discharge_m3s.f32")
    basin = json.loads((PACKAGE / "basin.json").read_text())
    basin |= {"days": len(days), "first_date": str(days[0].date()), "last_date": str(days[-1].date())}
    (package / "basin.json").write_text(json.dumps(basin))
    run(ROOT / "target/release/examples/avalanche_hindcast", package, PACKAGE / "avalanche", "--from", year - 1, "--dump", out / "features.f32")
    names = laws["merged"]["features"]
    x, level = features(out, days, names)
    if year == 2024:
        reference(days, level)
    winter = level > 0
    wrong = (levels(laws["merged"], x, names) != level)[winter]
    print(f"frozen law against the model: {wrong.sum()} of {winter.sum()} region days differ")
    if wrong.mean() > 0.0001:
        raise SystemExit("the model does not have the frozen law")
    print(f"levels to {days[-1].date()} in {out}")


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


def features(out: Path, days: pd.DatetimeIndex, names: list[str]) -> tuple[np.ndarray, np.ndarray]:
    level = np.fromfile(out / "features.f32.levels", "u1").reshape(len(days), -1)
    x = np.fromfile(out / "features.f32", "<f4").reshape(-1, level.shape[1], len(names)).astype(float)
    return np.concatenate([np.zeros((len(days) - len(x), *x.shape[1:])), x]), level


def reference(days: pd.DatetimeIndex, level: np.ndarray) -> None:
    """November and December 2023 as the model gave them when the protocol was committed."""
    want = pd.read_csv(FROZEN / "reference.csv", dtype=str, index_col="date").levels
    have = ["".join(map(str, level[days.get_loc(d)])) for d in want.index]
    off = sum(a != b for x, y in zip(have, want) for a, b in zip(x, y))
    print(f"levels of November and December 2023 against the frozen ones: {off} of {want.str.len().sum()} differ")
    if off:
        raise SystemExit("the model has changed since the protocol; run the test from the commit of the protocol")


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


def ratings_digest(folder: Path) -> str:
    days = pd.date_range("2024-01-01", "2024-04-30")
    lines = [f"{d.date()} {digest(folder / f'{d.date()}.json')}\n" for d in days if (folder / f"{d.date()}.json").exists()]
    return hashlib.sha256("".join(lines).encode()).hexdigest()


def figures(level: np.ndarray, record: np.ndarray, use: np.ndarray, leaves: np.ndarray) -> dict[str, float]:
    """Agreement on the region days `use`; `leaves`: first days on which the bulletin leaves level 4."""
    p, y = level[use], record[use]
    four, given = p == 4, y == 4
    left = leaves & use
    share = lambda part, whole: float(part.sum() / whole.sum()) if whole.any() else float("nan")
    return {
        "days": int(use.sum()),
        "same": float(np.mean(p == y)),
        "within_one": float(np.mean(abs(p - y) <= 1)),
        "share_4": float(four.mean()),
        "bulletin_4": float(given.mean()),
        "n_4": int(given.sum()),
        "found": share(four & given, given),
        "false": share(four & ~given, four),
        "stays": share((level == 4) & left, left),
        "n_leaves": int(left.sum()),
    }


def verdict(checks: dict[str, bool | None]) -> str:
    """One criterion that fails decides; `None` could not be judged."""
    for name, ok in checks.items():
        print(f"  {name}: {'not judged' if ok is None else 'met' if ok else 'NOT met'}")
    if False in checks.values():
        return "NOT CONFIRMED"
    return "UNDECIDED" if None in checks.values() else "CONFIRMED"


def judge_law(before: dict, merged: dict) -> dict[str, bool | None]:
    enough = merged["n_4"] >= LEAST_ALL
    return {
        "same level at most 0.5 points below the law before": merged["same"] >= before["same"] - 0.005,
        "false alarms at level 4 not above the law before": merged["false"] <= before["false"] if enough else None,
        "days at level 4 found at most 3 points below the law before": merged["found"] >= before["found"] - 0.03 if enough else None,
        "regions kept at 4 when the bulletin leaves it at least 3 points fewer": merged["stays"] <= before["stays"] - 0.03
        if merged["n_leaves"] >= LEAST_LEAVES
        else None,
    }


def judge_rim(merged: dict[str, dict], candidate: dict[str, dict], sure: float) -> dict[str, bool | None]:
    old, new = merged["rim"], candidate["rim"]
    excess = old["share_4"] - old["bulletin_4"]
    smaller = abs(new["share_4"] - new["bulletin_4"]) <= excess * 2 / 3
    return {
        "rim: excess of level 4 smaller by at least a third": smaller if excess > LEAST_EXCESS else None,
        "rim: excess smaller in at least 90 % of the samples": sure >= 0.9 if excess > LEAST_EXCESS else None,
        "rim: at least 80 % of the days at level 4 found": new["found"] >= 0.8 if new["n_4"] >= LEAST_RIM else None,
        "all regions: same level at most 0.5 points lower": candidate["all"]["same"] >= merged["all"]["same"] - 0.005,
        "Styria: same level at most 1 point lower": candidate["St"]["same"] >= merged["St"]["same"] - 0.01,
        "all regions: days at level 4 found at most 3 points fewer": candidate["all"]["found"] >= merged["all"]["found"] - 0.03
        if merged["all"]["n_4"] >= LEAST_ALL
        else None,
    }


def smaller_excess(old: np.ndarray, new: np.ndarray, record: np.ndarray, use: np.ndarray, rng: np.random.Generator) -> float:
    """Share of the samples of five-day blocks in which the new law is nearer to the bulletin's share of level 4."""
    block = np.arange(len(use)) // BLOCK
    n = block[-1] + 1
    by = lambda a: np.bincount(block, ((a == 4) & use).sum(1), n)
    p, q, y = by(old), by(new), by(record)
    index = rng.integers(0, n, (DRAWS, n))
    return float(np.mean(abs((q - y)[index].sum(1)) < abs((p - y)[index].sum(1))))


def test(out: Path, folder: Path) -> None:
    laws = frozen()
    if ratings_digest(folder) != RATINGS:
        raise SystemExit(f"the ratings of January to April 2024 are not the frozen files ({ratings_digest(folder)})")
    days = pd.to_datetime((out / "package/dates.txt").read_text().split())
    names = laws["merged"]["features"]
    x, merged = features(out, days, names)
    period = days.year == 2024
    days, x, merged = days[period], x[period], merged[period].astype(int)
    record = ratings(folder, days, laws["regions"])
    y, own = corrected(x, names, laws["candidate"], laws["snow_max_mm"])
    of = {"before": levels(laws["before"], x, names), "merged": merged, "candidate": levels(laws["candidate"], y, own)}
    decide(of, record, merged > 0, np.array([STATES[r[3:5]] for r in laws["regions"]]))


def decide(of: dict[str, np.ndarray], record: np.ndarray, winter: np.ndarray, state: np.ndarray) -> tuple[str, str]:
    rated = (record > 0) & winter
    leaves = np.zeros_like(rated)
    leaves[1:] = (record[:-1] == 4) & (record[1:] > 0) & (record[1:] < 4)
    groups = {"all": np.ones(len(state), bool), "rim": np.isin(state, RIM), **{s: state == s for s in np.unique(state)}}
    result = {name: {g: figures(level, record, rated & where, leaves) for g, where in groups.items()} for name, level in of.items()}
    for name, table in result.items():
        print(f"\n{name}\n{pd.DataFrame(table).T.round(3).to_string()}")
    sure = smaller_excess(of["merged"], of["candidate"], record, rated & groups["rim"], np.random.default_rng(1))
    print(f"\nLaw of section 22 against the law before (rim nearer in {sure:.0%} of the samples with the candidate)")
    first = verdict(judge_law(result["before"]["all"], result["merged"]["all"]))
    print(first, "\n\nCandidate for the northern rim against the law of section 22")
    second = verdict(judge_rim(result["merged"], result["candidate"], sure))
    print(second)
    return first, second


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("step", choices=("weather", "test"))
    p.add_argument("--year", type=int, default=2024)
    p.add_argument("--nodes", type=Path, default=ROOT / "data/raw/era5land/nodes-2024")
    p.add_argument("--gridded", type=Path, default=ROOT / "data/raw/spartacus/austria-2024")
    p.add_argument("--ratings", type=Path, default=ROOT / "data/logs/avalanche/raw/eaws-ratings")
    a = p.parse_args()
    out = ROOT / f"data/processed/austria/avalanche-{a.year}"
    if a.step == "weather":
        weather(a.year, a.nodes, a.gridded, out)
    else:
        test(out, a.ratings)


if __name__ == "__main__":
    main()
