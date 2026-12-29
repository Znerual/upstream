"""Criterion K8 of the voter model (docs/modules/politics-voters.md, section 24.2): how much a camp changes in 25, 50 and 75 years, in the
record of the parliaments and in long runs of a model.

Record: data/politics/panel/test.csv (written by politics_panel.py, not in the repository). A pair is an election and the election nearest to
25, 50 or 75 years later, at most two and a half years off. Every country weighs the same at a horizon. The camps are grouped by their share at
the start: none, below 5, 5 to 15, 15 to 30, above 30 percent.

Statistic of a group: the mean over the horizons of (mean change - that of the record) / its sampling error, and the mean over the horizons of the
logarithm of the ratio of the deviations of the changes. Sampling errors and limits come from samples of whole countries.

Usage: uv run --no-project --with numpy python -I pipeline/politics_change.py [--runs FILE [--all-countries]]
A run counts at a horizon only for the countries that the record has there (section 25.2). With --all-countries every run counts, as in the
sixth round (section 24.2); that verdict is reported only.

Without --runs it prints the record, the limits and their power. FILE has the columns country,draw,horizon,camp,start,end (percent), written by
the example voters_entry (sixth).
"""

import argparse
import csv
import pathlib

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
CAMPS = ["soc", "chr", "nat", "eco", "lib", "com"]
HORIZONS = [25, 50, 75]
GROUPS = ["none", "below 5", "5 to 15", "15 to 30", "above 30"]
CUTS = [5, 15, 30]
APART = 2.5
SAMPLES, SEED = 20000, 7
FALSE_MEAN, FALSE_SPREAD = 0.08, 0.02


def group(share: float) -> int:
    return 0 if share <= 0 else 1 + sum(share >= c for c in CUTS)


def record(path: pathlib.Path) -> dict[str, list[tuple[float, list[float]]]]:
    out: dict = {}
    with path.open() as f:
        for r in csv.DictReader(f):
            y, m, d = map(int, r["date"].split("-"))
            out.setdefault(r["country"], []).append((y + (m - 1) / 12 + (d - 1) / 365, [float(r[c] or 0) for c in CAMPS]))
    return {k: sorted(v, key=lambda e: e[0]) for k, v in sorted(out.items())}


def sums(data: dict) -> np.ndarray:
    """By country, horizon and group: weight, sum and sum of squares of the changes; a country weighs one at a horizon."""
    z = np.zeros((len(data), len(HORIZONS), len(GROUPS), 3))
    for a, elections in enumerate(data.values()):
        for b, h in enumerate(HORIZONS):
            pairs = []
            for t, start in elections:
                u, end = min(elections, key=lambda e: abs(e[0] - t - h))
                if abs(u - t - h) <= APART:
                    pairs += list(zip(start, end, strict=True))
            for s, e in pairs:
                z[a, b, group(s)] += np.array([1, e - s, (e - s) ** 2]) * len(CAMPS) / len(pairs)
    return z


def moments(z: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    s = z.sum(0)
    n = np.maximum(s[..., 0], 1e-9)
    mean = s[..., 1] / n
    return mean, np.sqrt(np.maximum(s[..., 2] / n - mean**2, 1e-6))


class Limits:
    def __init__(self, z: np.ndarray) -> None:
        rng = np.random.default_rng(SEED)
        self.mean, self.spread = moments(z)
        drawn = [moments(z[rng.integers(0, len(z), len(z))]) for _ in range(SAMPLES)]
        self.error = np.array([d[0] for d in drawn]).std(0)
        self.samples = [np.array(x) for x in zip(*(self.raw(*d) for d in drawn), strict=True)]
        self.scale = [x.std(0) for x in self.samples]
        parts = zip(self.samples, self.scale, (FALSE_MEAN, FALSE_SPREAD), strict=True)
        self.limit = [float(np.quantile(np.abs(x / s).max(1), 1 - q)) for x, s, q in parts]

    def raw(self, mean: np.ndarray, spread: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        return ((mean - self.mean) / self.error).mean(0), np.log(spread / self.spread).mean(0)

    def judge(self, mean: np.ndarray, spread: np.ndarray) -> list[np.ndarray]:
        """Mean and spread of every group in units of the scale; the limit is `self.limit`."""
        return [x / s for x, s in zip(self.raw(mean, spread), self.scale, strict=True)]

    def fails(self, part: int, group_: int, shift: float) -> float:
        """Part of the samples that fail when one value is off by `shift`."""
        both = [x.copy() for x in self.samples]
        both[part][:, group_] += shift
        over = [np.abs(x / s).max(1) > c for x, s, c in zip(both, self.scale, self.limit, strict=True)]
        return float((over[0] | over[1]).mean())


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--panel", type=pathlib.Path, default=ROOT / "data/politics/panel/test.csv")
    a.add_argument("--runs", type=pathlib.Path)
    a.add_argument("--all-countries", action="store_true")
    args = a.parse_args()
    data = record(args.panel)
    z = sums(data)
    k = Limits(z)
    if args.runs is None:
        for b, h in enumerate(HORIZONS):
            print(f"{h} years: {int((z[:, b, :, 0].sum(1) > 0).sum())} countries; countries by group {(z[:, b, :, 0] > 0).sum(0)}")
        print("mean change\n", k.mean.round(2), "\nsampling error\n", k.error.round(2), "\ndeviation\n", k.spread.round(2))
        print("scale", *(s.round(3) for s in k.scale), "limits", np.round(k.limit, 3))
        print("false alarm", round(k.fails(0, 0, 0.0), 3))
        for g, name in enumerate(GROUPS):
            double = k.fails(0, g, float((k.mean[:, g] / k.error[:, g]).mean()))
            print(f"{name}: power for a doubled mean {double:.3f}, a doubled deviation {k.fails(1, g, np.log(2)):.3f}, a halved one {k.fails(1, g, -np.log(2)):.3f}")
        return
    runs = np.zeros((len(HORIZONS), len(GROUPS), 3))
    camps = np.zeros((len(HORIZONS), len(CAMPS), 2))
    known = [{c for c, n in zip(data, z[:, b, :, 0].sum(1), strict=True) if n > 0} for b in range(len(HORIZONS))]
    with args.runs.open() as f:
        for r in csv.DictReader(f):
            if not args.all_countries and r["country"] not in known[HORIZONS.index(int(r["horizon"]))]:
                continue
            b, start, change = HORIZONS.index(int(r["horizon"])), float(r["start"]), float(r["end"]) - float(r["start"])
            runs[b, group(start)] += [1, change, change**2]
            camps[b, CAMPS.index(r["camp"])] += [1, change]
    mean, spread = moments(runs[None])
    parts = k.judge(mean, spread)
    for name, model, past in (("mean change", mean, k.mean), ("deviation", spread, k.spread)):
        print(f"{name}, model / record, by group {GROUPS}")
        for b, h in enumerate(HORIZONS):
            print(f"  {h}: " + "  ".join(f"{m:.1f} / {r:.1f}" for m, r in zip(model[b], past[b], strict=True)))
    print("mean change of the camps", {c: (camps[:, i, 1] / camps[:, i, 0]).round(1).tolist() for i, c in enumerate(CAMPS)})
    for name, x, limit in zip(("mean", "deviation"), parts, k.limit, strict=True):
        print(f"{name}: {x.round(2)}, limit {limit:.2f}")
    print("K8 with all countries" if args.all_countries else "K8", "PASSED" if all((np.abs(x) <= c).all() for x, c in zip(parts, k.limit, strict=True)) else "FAILED")


if __name__ == "__main__":
    main()
