"""The one test of the frozen avalanche release law on the event cadastre of the canton of Bern.

Protocol, criteria and outcomes: docs/research/avalanche.md, section 18. The predictions (docs/research/avalanche-bern/) were
committed before any data of the cadastre were in a working copy; their hashes are checked here. Nothing is fitted.

Command: uv run --project pipeline python -I pipeline/avalanche_bern.py [file]
The file is the light event cadastre (NGKATLGT) as GeoPackage, zipped GeoPackage or GeoParquet, default
data/logs/avalanche/raw/bern/ngkatlgt.gpkg.zip. If the names of its columns are not recognised, the command stops before it
counts anything and lists them; then name them with --layer, --process, --date and --event. The rules stay as they are.
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parent.parent
FROZEN = ROOT / "docs/research/avalanche-bern"
DEFAULT = ROOT / "data/logs/avalanche/raw/bern/ngkatlgt.gpkg.zip"
HASHES = {
    "law.json": "0156ce8e921f7cefbb0bb8ab595179d7abe57bd87b77d8f3c9bb5ff2498c4907",
    "winters.csv": "347c9b08b23bf17bb26b269427245346611b65816fd6465a58d47f31567bcdd7",
    "days.csv": "0e64cdd916236a9177e23ac1384e6a1143158f37f83a9c408367f646e76fed74",
}
# Great winters of section 16, by the published list.
GREAT = (1951, 1954, 1968, 1970, 1975, 1984, 1999, 2018, 2019)
NEAR = 15  # years around a winter from which its ordinary winters are taken
CELL_M = 10_000  # the law counts days with an avalanche in a square of 10 km
LEAST_ORDINARY = 1.0  # recorded cell days in an ordinary winter, below which a winter cannot be judged
LEAST_GREAT = 6  # great winters that must be judged
DRAWS = 2000


def frozen(folder: Path = FROZEN) -> tuple[dict, pd.DataFrame, pd.DataFrame]:
    for name, want in HASHES.items():
        have = hashlib.sha256((folder / name).read_bytes()).hexdigest()
        if have != want:
            raise SystemExit(f"{name} is not the frozen file ({have})")
    law = json.loads((folder / "law.json").read_text())
    winters = pd.read_csv(folder / "winters.csv", index_col="winter")
    days = pd.read_csv(folder / "days.csv", index_col="date", parse_dates=["date"])
    return law, winters, days


def winter_of(dates: pd.DatetimeIndex) -> np.ndarray:
    return np.asarray(dates.year + (dates.month >= 9))


def pick(columns: list[str], given: str | None, words: tuple[str, ...], what: str) -> str:
    """The named column, or the only one whose name holds one of the words."""
    if given:
        if given not in columns:
            raise SystemExit(f"no column {given}; columns: {columns}")
        return given
    found = [c for c in columns if any(w in c.lower() for w in words)]
    if len(found) != 1:
        raise SystemExit(f"the column of the {what} is not clear: {found} of {columns}")
    return found[0]


def read(path: Path, layer: str | None, process: str | None, date: str | None, event: str | None) -> pd.DataFrame:
    """Dated avalanches from November to April: date, cell, event."""
    import geopandas as gpd

    if path.suffix == ".parquet":
        t = gpd.read_parquet(path)
    else:
        layers = list(gpd.list_layers(path).query("geometry_type.notna()")["name"])
        if layer is None and len(layers) != 1:
            raise SystemExit(f"name the layer with --layer: {layers}")
        t = gpd.read_file(path, layer=layer or layers[0])
    columns = [c for c in t.columns if c != t.geometry.name]
    process = pick(columns, process, ("proz", "process"), "process")
    date = pick(columns, date, ("datum", "date"), "date of the event")
    event = pick(columns, event, ("storme", "ereignisnr", "event"), "number of the event")
    kinds = t[process].astype(str)
    print("processes:", kinds.value_counts().to_dict())
    snow = t[kinds.str.contains("lawine|avalanche", case=False)]
    if snow.empty:
        raise SystemExit("no avalanche among the processes; is the process a code? name another column with --process")
    text = snow[date]
    if pd.api.types.is_numeric_dtype(text):
        text = text.astype("Int64").astype(str)
    if pd.api.types.is_datetime64_any_dtype(text):
        when = pd.to_datetime(text)
    else:
        s = text.astype(str)
        when = pd.to_datetime(s, format="%d.%m.%Y", errors="coerce")
        when = when.fillna(pd.to_datetime(s.str[:10], format="%Y-%m-%d", errors="coerce"))
        when = when.fillna(pd.to_datetime(s, format="%Y%m%d", errors="coerce"))
    if when.dt.tz is not None:
        when = when.dt.tz_convert("Europe/Zurich").dt.tz_localize(None)
    centre = snow.geometry.to_crs(2056).representative_point()
    out = pd.DataFrame({"date": when.dt.normalize(), "event": snow[event]})
    out["cell"] = [f"{int(x // CELL_M)}-{int(y // CELL_M)}" for x, y in zip(centre.x, centre.y)]
    print(f"{len(out)} outlines of avalanches, {int(out.date.isna().sum())} without a readable date")
    out = out.dropna(subset=["date"])
    out = out[out.date.dt.month.isin([11, 12, 1, 2, 3, 4])]
    return out[out.event.isna() | ~out.duplicated("event")]


def nearby(winters: np.ndarray) -> np.ndarray:
    """Weights that give the mean of the ordinary winters around every winter."""
    ordinary = ~np.isin(winters, GREAT)
    near = (np.abs(winters[:, None] - winters[None, :]) <= NEAR) & ordinary[None, :]
    return near / near.sum(1, keepdims=True)


def ranks(x: np.ndarray) -> np.ndarray:
    return pd.DataFrame(x).rank(axis=1).to_numpy()


def spearman(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    a, b = ranks(a), ranks(b)
    a, b = a - a.mean(1, keepdims=True), b - b.mean(1, keepdims=True)
    return (a * b).sum(1) / np.sqrt((a**2).sum(1) * (b**2).sum(1)).clip(1e-12)


def auc(score: np.ndarray, hit: np.ndarray) -> float:
    n = hit.sum()
    if n == 0 or n == len(hit):
        return float("nan")
    return float((pd.Series(score).rank().to_numpy()[hit].sum() - n * (n + 1) / 2) / (n * (len(hit) - n)))


def draws(law: dict, days: pd.DataFrame, winters: np.ndarray, rng: np.random.Generator, n: int) -> np.ndarray:
    """Factors with mean 1 on the sum of the law in every winter: clusters by winter, and by five days."""
    v = law["variance"]
    of = np.searchsorted(winters, winter_of(days.index))
    block = np.arange(len(days)) // 5
    first = np.r_[0, np.flatnonzero(np.diff(block * 1000 + of)) + 1]
    part = np.add.reduceat(days["law"].to_numpy(), first)
    total = np.bincount(of, days["law"].to_numpy(), len(winters))
    spread = v["storm"] + v["group"]
    storm = rng.gamma(1 / spread, spread, (n, len(first))) * part
    sums = np.stack([np.bincount(of[first], s, len(winters)) for s in storm])
    return sums / total * rng.gamma(1 / v["winter"], v["winter"], (n, len(winters)))


def judge(record: np.ndarray, table: pd.DataFrame, factors: np.ndarray, rng: np.random.Generator) -> dict:
    """Criteria 1 and 2 and the two grounds for a rejection. `record`: number by winter of `table`."""
    winters = table.index.to_numpy()
    mean = nearby(winters)
    law = table["law"].to_numpy() / (mean @ table["law"].to_numpy())
    usual = mean @ record
    can = usual >= LEAST_ORDINARY
    ratio = np.where(can, record / np.where(can, usual, 1), np.nan)
    great = np.isin(winters, GREAT) & can
    quotient = law[great] / np.maximum(ratio[great], 1e-9)
    drawn = rng.poisson((law * usual)[great] * factors[:, great])
    low, high = np.percentile(drawn, [5, 95], axis=0)
    inside = (record[great] >= low) & (record[great] <= high)
    snow = table["snow_3d_mm"].to_numpy()
    index = rng.choice(np.flatnonzero(can), (400, can.sum())) if can.any() else np.zeros((1, 1), int)
    better = float(np.mean(spearman(law[index], ratio[index]) > spearman(snow[index], ratio[index])))
    n = int(great.sum())
    close = int(((quotient >= 0.5) & (quotient <= 2)).sum())
    return {
        "judged": n,
        "within_2": close,
        "in_spread": int(inside.sum()),
        "better": better,
        "rho_law": float(spearman(law[None, can], ratio[None, can])[0]),
        "rho_snow": float(spearman(snow[None, can], ratio[None, can])[0]),
        "one": n >= LEAST_GREAT and close >= 2 / 3 * n,
        "two": better >= 0.9,
        "rejected": n >= LEAST_GREAT and (inside.sum() < 0.75 * n or better <= 0.1),
        "table": pd.DataFrame(
            {"record": record[great], "ratio": ratio[great], "law": law[great], "law_over_record": quotient, "low": low, "high": high},
            index=winters[great],
        ),
    }


def decide(found: pd.DataFrame, law: dict, table: pd.DataFrame, days: pd.DataFrame) -> str:
    winters = table.index.to_numpy()
    found = found.assign(winter=winter_of(pd.DatetimeIndex(found.date)))
    cells = found.drop_duplicates(["date", "cell"])
    record = cells.groupby("winter").size().reindex(winters, fill_value=0).to_numpy(float)
    vague = found.date.dt.day == 1
    print(f"{len(found)} avalanches, {len(cells)} cell days, {int(vague.sum())} on the first of a month")
    rng = np.random.default_rng(1)
    q = judge(record, table, draws(law, days, winters, rng, DRAWS), rng)
    print(q["table"].round(2).to_string())
    # Days: the snow of the day and of the next morning; the first of a month is often a placeholder and is left out.
    hit = days.index.isin(found.date[~vague])
    use = days.index.day != 1
    two = days[["law", "law_without_t3", "snow_3d_mm"]].rolling(2, min_periods=1).max().shift(-1).fillna(0)
    area = {c: auc(two[c].to_numpy()[use], hit[use]) for c in two}
    three = area["law"] >= area["snow_3d_mm"]
    old = table["law_without_t3"].to_numpy()
    print(f"1. great winters within a factor of 2: {q['within_2']} of {q['judged']} judged: {'met' if q['one'] else 'not met'}")
    print(
        f"2. rank correlation of the winters: law {q['rho_law']:.2f}, three-day sum {q['rho_snow']:.2f}, law higher in "
        f"{q['better']:.0%} of the resampled winters (90 % needed): {'met' if q['two'] else 'not met'}"
    )
    print(f"3. days with an avalanche, area under the curve: {area}: {'met' if three else 'not met'}")
    print(f"   great winters in the 90 % spread: {q['in_spread']} of {q['judged']}")
    print(f"   for information, sum of the law before the refit: rank correlation {spearman(old[None], record[None])[0]:.2f}")
    if q["judged"] < LEAST_GREAT:
        verdict = "UNDECIDED: too few great winters can be judged"
    elif q["one"] and q["two"] and three:
        verdict = "PASSED"
    elif q["rejected"]:
        verdict = "REJECTED"
    else:
        verdict = "NOT PASSED, not rejected either"
    print(verdict)
    return verdict


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("file", nargs="?", type=Path, default=DEFAULT)
    for name in ("layer", "process", "date", "event"):
        p.add_argument(f"--{name}")
    a = p.parse_args()
    law, winters, days = frozen()
    if not a.file.exists():
        raise SystemExit(f"{a.file} is missing: the light event cadastre of the canton of Bern, see section 18")
    decide(read(a.file, a.layer, a.process, a.date, a.event), law, winters, days)


if __name__ == "__main__":
    main()
