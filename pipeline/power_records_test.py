"""Tests parts of the electricity model against ENTSO-E records: protocol in docs/modules/power.md, section 8.

K  loss of thermal power at low, warm rivers (heat rule of regions/common/outage.toml)
V  power of the thermal fleet that is available, by season (the hourly balance counts all of it)
L  redispatch towards TenneT on days with a line near St. Peter out of service
I  net import over all borders against the import capacity of the hourly balance

fit   The constants and the figures of the development years (before SEALED of entsoe_records.py); writes FROZEN.json.
power The chance to pass on resampled development years.
test  The rules on the years from SEALED on, with FROZEN.json; refuses to run without --open-the-seal.

Usage: uv run --project pipeline python -I pipeline/power_records_test.py fit FROZEN.json
"""

import argparse
import collections
import datetime
import importlib.util
import json
import pathlib
import re
import sys

import numpy as np

_spec = importlib.util.spec_from_file_location("entsoe_records", pathlib.Path(__file__).resolve().parent / "entsoe_records.py")
records = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(records)

EHYD = records.ROOT / "data/raw/ehyd/owf/Q-Tagesmittel/Q-Tagesmittel-207241.csv"  # Danube at Korneuburg
FIRST = datetime.datetime(2015, 1, 1)
LINES_FROM = datetime.datetime(2018, 10, 1)  # the German-Austrian border of the bidding zones
END = datetime.datetime(2026, 12, 1)
RIVER_END = datetime.datetime(2024, 1, 1)
# Plants of the outage record: capacity in MW (installed capacity per unit, 14.1.B, year ahead 2017), beginning of the names of
# their units, last year in service where it closed within the development years.
PLANTS = {
    "Simmering": (1272.0, r"Sim", None), "Donaustadt": (395.0, r"DO3", None), "Theiss": (760.0, r"(KW )?Theiß", None),
    "Duernrohr": (380.0, r"(KW|DKW) Dürnrohr", 2019), "Korneuburg": (152.0, r"KW Korneuburg", 2019), "Leopoldau": (140.0, r"Lau", None),
    "Mellach GDK": (838.0, r"GDK", None), "Mellach FHKW": (200.0, r"FHKW Mellach", None), "Timelkam": (400.0, r"Kraftwerk Timelkam", None),
}
RIVER = ["Simmering", "Donaustadt", "Theiss", "Duernrohr"]
NEAR = re.compile(r"St\. ?Peter|Altheim|Simbach|Pirach|Pleinting")
LEAST_MONTHS = 24  # months with at least three days with and three without a line out; fewer decide nothing (rule L)
SEASONS = ["winter", "spring", "summer", "autumn"]
rng = np.random.default_rng(20261230)


def hours(first: datetime.datetime, last: datetime.datetime) -> int:
    return int((last - first).total_seconds() // 3600)


def span(first: datetime.datetime, n: int, a: datetime.datetime, h: float) -> slice:
    """Hours of the span a to a + h, begun hours counted whole, inside the record."""
    s = (a - first).total_seconds() / 3600
    return slice(max(0, int(np.floor(s))), max(0, min(n, int(np.ceil(s + h)))))


def lost_power(first, last) -> dict[str, np.ndarray]:
    """MW out of service by plant: [planned and forced together, forced] by hour."""
    n = hours(first, last)
    unit = collections.defaultdict(lambda: np.zeros((2, n)))
    for r in records.outages(records.RAW / "units/generation", last):
        plant = next((p for p, (_, name, _) in PLANTS.items() if re.match(name, r["unit"])), None)
        if plant is None or not r["type"].startswith("B0"):
            continue
        name = re.sub(r"^KW Theiß M", "Theiß ", r["unit"])
        for a, h, available in r["available"]:
            s = span(first, n, a, h)
            lost = max(0.0, r["nominal"] - available)
            for k in (0, 1) if r["forced"] else (0,):
                unit[plant, name][k, s] = np.maximum(unit[plant, name][k, s], lost)
    out = {p: np.zeros((2, n)) for p in PLANTS}
    for (plant, _), lost in unit.items():
        out[plant] += lost
    return {p: np.minimum(v, PLANTS[p][0]) for p, v in out.items()}


def in_service(plant: str, day_year: np.ndarray) -> np.ndarray:
    end = PLANTS[plant][2]
    return np.ones(len(day_year), bool) if end is None else day_year <= end


def calendar(first, n_days) -> tuple[np.ndarray, np.ndarray]:
    days = [first + datetime.timedelta(days=i) for i in range(n_days)]
    return np.array([d.year for d in days]), np.array([d.month for d in days])


def daily(x: np.ndarray) -> np.ndarray:
    return x[..., : x.shape[-1] // 24 * 24].reshape(*x.shape[:-1], -1, 24).mean(-1)


def river_flow(first, last) -> np.ndarray:
    found = {}
    for line in EHYD.read_text(encoding="latin-1").splitlines():
        m = re.match(r"\s*(\d\d)\.(\d\d)\.(\d{4}) [\d:]+\s*;\s*(\d[\d,.]*)", line)
        if m:
            found[datetime.date(int(m[3]), int(m[2]), int(m[1]))] = float(m[4].replace(",", "."))
    return np.array([found.get((first + datetime.timedelta(days=i)).date(), np.nan) for i in range((last - first).days)])


def river_days(first, last) -> dict[str, np.ndarray]:
    """Summer days with a river record: year, flow of the Danube, forced loss and power not in planned maintenance, MW."""
    lost = lost_power(first, last)
    q = river_flow(first, last)
    year, month = calendar(first, len(q))
    summer = np.isin(month, (6, 7, 8, 9)) & ~np.isnan(q)
    forced = sum(daily(lost[p][1]) * in_service(p, year) for p in RIVER)
    base = sum((PLANTS[p][0] - daily(lost[p][0] - lost[p][1])) * in_service(p, year) for p in RIVER)
    return {"year": year[summer], "q": q[summer], "forced": forced[summer], "base": base[summer], "block": (np.arange(len(q)) // 10)[summer],
            "mean": float(np.nanmean(q))}


def cooling(d: dict, limit: float, draws: int = 2000) -> dict:
    """Forced loss as a share of the power not in planned maintenance, on days with the river below and above the limit. The bound
    comes from blocks of ten days, because an outage lasts for days."""
    low = d["q"] < limit
    share, boot = [], []
    for s in (low, ~low):
        n = d["block"].max() + 1
        f, b = np.bincount(d["block"][s], d["forced"][s], n), np.bincount(d["block"][s], d["base"][s], n)
        pick = rng.choice(np.unique(d["block"][s]), (draws, len(np.unique(d["block"][s]))))
        share.append(f.sum() / b.sum())
        boot.append(f[pick].sum(1) / b[pick].sum(1))
    return {"limit_m3s": limit, "low_days": int(low.sum()), "other_days": int((~low).sum()), "low": float(share[0]), "other": float(share[1]),
            "excess": float(share[0] - share[1]), "upper": float(np.quantile(boot[0] - boot[1], 0.95)),
            "rule_days": int((d["q"] < 0.3 * d["mean"]).sum())}


def availability(first, last) -> dict[str, float]:
    """Share of the fleet that is available, by season; the winter counts to the year of its January. Complete seasons only."""
    lost = lost_power(first, last)
    n = len(lost["Simmering"][0]) // 24
    year, month = calendar(first, n)
    cap = sum(PLANTS[p][0] * in_service(p, year) for p in PLANTS)
    away = sum(daily(lost[p][0]) * in_service(p, year) for p in PLANTS)
    out = {}
    for y in range(first.year, last.year + 1):
        for k, name in enumerate(SEASONS):
            s = ((year + (month == 12)) == y) & (month % 12 // 3 == k)
            if s.sum() >= 89:
                out[f"{y} {name}"] = float(1 - (away[s] / cap[s]).mean())
    return out


def redispatch_hours(first, last) -> np.ndarray:
    on = np.zeros(hours(first, last), bool)
    for r in records.redispatch(records.RAW / "redispatch/at-tennet", last):
        for a, h, _ in r["values"]:
            on[span(first, len(on), a, h)] = True
    return on[: len(on) // 24 * 24].reshape(-1, 24).sum(1).astype(float)


def line_days(first, last) -> np.ndarray:
    out = np.zeros(hours(first, last), bool)
    # The platform keys the border by bidding zone up to October 2020 and by the control area of TenneT as well.
    for name in ("at-de-lu", "de-lu-at", "at-tennet", "tennet-at"):
        for r in records.outages(records.RAW / "lines" / name, last):
            if any(NEAR.search(n) for _, _, n in r["assets"]):
                out[span(first, len(out), r["start"], (r["end"] - r["start"]).total_seconds() / 3600)] = True
    return out[: len(out) // 24 * 24].reshape(-1, 24).sum(1) >= 6


def compare(h: np.ndarray, out: np.ndarray, month: np.ndarray) -> tuple[float, float]:
    """(hours on days with a line out over hours on other days of the same months, share of all hours of these months that comes on top)."""
    k = np.unique(month, return_inverse=True)[1]
    n, a = np.bincount(k), np.bincount(k, out)
    with_, all_ = np.bincount(k, h * out), np.bincount(k, h)
    ok = (a >= 3) & (n - a >= 3)
    x, y = with_[ok] / a[ok], (all_ - with_)[ok] / (n - a)[ok]
    w = a[ok] * (n - a)[ok] / n[ok]
    if not ok.any() or (w * y).sum() == 0:
        return float("nan"), float("nan")
    return float((w * x).sum() / (w * y).sum()), float((a[ok] * (x - y)).sum() / all_[ok].sum())


def lines(h: np.ndarray, out: np.ndarray, first) -> dict:
    year, month = calendar(first, len(h))
    key = year * 12 + month
    ratio, extra = compare(h, out, key)
    # The outages moved against the hours by every shift of two weeks or more: what chance alone gives.
    chance = [compare(h, np.roll(out, s), key)[0] for s in range(14, len(h) - 14)]
    months = sum(min(out[key == m].sum(), (~out[key == m]).sum()) >= 3 for m in np.unique(key))
    return {"days": len(h), "days_out": int(out.sum()), "months": int(months), "hours": float(h.sum()), "ratio": ratio, "extra_share": extra,
            "p": float(np.mean(np.array(chance) >= ratio))}


BORDERS = ["de-lu", "ch", "it-north", "si", "hu", "cz"]


def series(item: str, first, last) -> np.ndarray:
    """MW by hour of a series of flows or capacities; hours without a value are NaN."""
    n = hours(first, last)
    total, weight = np.zeros(n), np.zeros(n)
    for doc in records.documents(records.RAW / item, last):
        for ts in doc:
            for p in ts:
                if records.tag(p) != "Period":
                    continue
                for a, h, v in records.points(p):
                    k = (a - first).total_seconds() / 3600
                    if h <= 1.0:
                        if 0 <= k < n:
                            total[int(k)] += h * v
                            weight[int(k)] += h
                    else:
                        s = span(first, n, a, h)
                        total[s] += v
                        weight[s] += 1.0
    return np.where(weight > 0, total / np.maximum(weight, 1e-9), np.nan)


def net_import(first, last) -> np.ndarray:
    """Net physical import over all borders by hour, MW (12.1.G)."""
    return sum(series(f"flows/{b}-at", first, last) - series(f"flows/at-{b}", first, last) for b in BORDERS)


def offered(way: str, first, last) -> dict[str, np.ndarray]:
    """Capacity offered day ahead by border and hour, MW (11.1.A). `way`: import or export."""
    return {b: series(f"capacities-day/{f'{b}-at' if way == 'import' else f'at-{b}'}", first, last) for b in BORDERS}


def capacity(way: str, first, last) -> dict[str, float]:
    return {b: float(np.nanmean(x)) for b, x in offered(way, first, last).items()}


def show(name: str, values: dict) -> None:
    print(name, {k: round(v, 4) if isinstance(v, float) else v for k, v in values.items()})


def fit() -> dict:
    last = records.SEALED
    river = river_days(FIRST, last)
    k = cooling(river, float(np.quantile(river["q"], 0.2)))
    v = availability(FIRST, last)
    l_ = lines(redispatch_hours(LINES_FROM, last), line_days(LINES_FROM, last), LINES_FROM)
    ways = {way: capacity(way, LINES_FROM, last) for way in ("import", "export")}
    net = net_import(LINES_FROM, last)
    peak = {"import": float(np.nanmax(net)), "export": float(-np.nanmin(net))}
    means = {s: float(np.mean([x for n, x in v.items() if n.endswith(s)])) for s in SEASONS}
    for name, values in (("K", k), ("V", v), ("V means", means), ("L", l_), ("I import", ways["import"]), ("I export", ways["export"]), ("I highest hour", peak)):
        show(name, values)
    return {"K": {"limit_m3s": k["limit_m3s"]}, "V": means, "I": ways, "development": {"K": k, "V": v, "L": l_, "I": peak}}


def verdict(rule: str, met: bool, text: str) -> None:
    print(f"{rule} {'met   ' if met else 'NOT MET'} {text}")


def unseen(frozen: dict) -> None:
    """The rules of section 8.3 on the unseen years."""
    first, last = records.SEALED, END
    k = cooling(river_days(first, RIVER_END), frozen["K"]["limit_m3s"])
    show("K", k)
    verdict("K1", k["upper"] < 0.15, f"bound {k['upper']:.3f}")

    v = availability(first - datetime.timedelta(days=31), last)
    error = {n: abs(x - frozen["V"][n.split()[1]]) for n, x in v.items()}
    e, full = float(np.mean(list(error.values()))), float(np.mean([1 - x for x in v.values()]))
    show("V", v)
    verdict("V1", e <= 0.15, f"mean error {e:.3f} over {len(v)} seasons")
    verdict("V2", e < full / 2, f"{e:.3f} against half of {full:.3f}")

    x = lines(redispatch_hours(first, last), line_days(first, last), first)
    show("L", x)
    if x["months"] < LEAST_MONTHS:
        print(f"L is open whatever L1 and L2 say: only {x['months']} months with three days of each kind")
    verdict("L1", x["ratio"] >= 1.1 and x["p"] <= 0.05, f"ratio {x['ratio']:.2f}, chance {x['p']:.3f}")
    verdict("L2", x["extra_share"] >= 0.10, f"share on top {x['extra_share']:.3f}")

    net = net_import(first, last)
    year = np.array([(first + datetime.timedelta(hours=i)).year for i in range(len(net))])
    for way, sign, old in (("import", 1.0, 2500.0), ("export", -1.0, 2500.0)):
        total = sum(frozen["I"][way].values())
        high = {int(y): round(float(np.nanmax(sign * net[year == y]))) for y in np.unique(year)}
        print(f"I {way}: highest hour by year {high}, hours without a value {int(np.isnan(net).sum())}")
        verdict("I1", max(high.values()) <= total, f"{way}: {max(high.values())} MW against {total:.0f}")
        now = offered(way, first, last)
        published = {b: ~np.isnan(x) for b, x in now.items()}
        print("  published share of the hours", {b: round(float(p.mean()), 3) for b, p in published.items()})
        got = sum(np.nansum(x) for x in now.values())
        want = sum(p.sum() * frozen["I"][way][b] for b, p in published.items())
        verdict("I2", want > 0 and abs(got / want - 1) <= 0.2, f"{way}: offered over frozen {got / want if want else float('nan'):.3f}")
        five = [b for b in BORDERS if b != "de-lu"]
        every = np.all([published[b] for b in five], axis=0)
        mean = float(sum(now[b][every].mean() for b in five)) if every.any() else float("nan")
        new = sum(frozen["I"][way][b] for b in five)
        verdict("I3", bool(every.any()) and abs(mean - new) < abs(mean - old), f"{way}: five borders {mean:.0f} MW in {int(every.sum())} hours; frozen {new:.0f}, estimate {old:.0f}")


def power() -> None:
    """The rules of section 8.3 on resampled development years, with and without the effect they look for."""
    last = records.SEALED
    d = river_days(FIRST, last)
    limit = float(np.quantile(d["q"], 0.2))
    years = [y for y in np.unique(d["year"]) if (d["q"][d["year"] == y] < limit).sum() >= 10]
    for added in (0.0, 0.05, 0.1, 0.2, 0.3):
        bound = []
        for i, a in enumerate(years):
            for b in years[i + 1:]:
                s = np.isin(d["year"], (a, b))
                x = {k: v[s] if isinstance(v, np.ndarray) else v for k, v in d.items()}
                x["forced"] = np.minimum(x["base"], x["forced"] + added * x["base"] * (x["q"] < limit))
                bound.append(cooling(x, limit, 500)["upper"])
        print(f"K: loss of {added:.2f} added on low days: bound below 0.15 in {np.mean(np.array(bound) < 0.15):.2f} of {len(bound)} pairs of summers")
    v = availability(FIRST, last)
    by = {s: {int(n[:4]): x for n, x in v.items() if n.endswith(s)} for s in SEASONS}
    left = np.array([[abs(x - np.mean([z for w, z in by[s].items() if w != y])) for s in SEASONS for y, x in by[s].items() if y == year]
                     for year in range(2016, 2022)])
    full = np.array([[1 - by[s][y] for s in SEASONS] for y in range(2016, 2022)])
    pick = rng.integers(0, 6, (5000, 5))
    e, f = left[pick].mean((1, 2)), full[pick].mean((1, 2))
    print(f"V: error of a year left out {left.mean():.3f}, of the full fleet {full.mean():.3f}; mean at most 0.15 in {np.mean(e <= 0.15):.2f}, "
          f"below half of the full fleet's in {np.mean(e < f / 2):.2f} of the draws of five years")
    for way in ("import", "export"):
        now = offered(way, LINES_FROM, last)
        y = np.array([(LINES_FROM + datetime.timedelta(hours=i)).year for i in range(len(now["ch"]))])
        for name, some in (("five borders", [b for b in BORDERS if b != "de-lu"]), ("Switzerland and Italy", ["ch", "it-north"])):
            by = np.array([sum(np.nanmean(now[b][y == k]) for b in some) for k in (2018, 2019, 2020, 2021)])
            print(f"I {way}, {name}: by year {by.round()}, each over the mean of the others {[round(float(x / np.delete(by, i).mean()), 2) for i, x in enumerate(by)]}")
    # I2 and I3 as they are applied: Switzerland and Italy over five years, the other three borders in the first half of 2022 only
    # (flow-based market coupling of the Core region from 9 June 2022, no offered capacity by border after it). Blocks of six
    # months for the part that is fitted and for the part that is tested, drawn apart.
    for way in ("import", "export"):
        now = offered(way, LINES_FROM, last)
        month = np.array([(d.year - 2018) * 12 + d.month - 10 for d in (LINES_FROM + datetime.timedelta(hours=i) for i in range(len(now["ch"])))])
        by = {b: np.array([np.nanmean(now[b][month == m]) for m in range(39)]) for b in BORDERS if b != "de-lu"}
        west = by["ch"] + by["it-north"]
        five = sum(by.values())
        half = np.array([[x[i : i + 6].mean() for i in range(34)] for x in (west, five - west, five)])
        fitted, tested = rng.integers(0, 34, (5000, 6)), rng.integers(0, 34, (5000, 10))
        for factor in (1.0, 0.8, 0.7, 0.6):
            got = 10 * factor * half[0][tested].mean(1) + factor * half[1][tested[:, 0]]
            ratio = got / (10 * half[0][fitted].mean(1) + half[1][fitted].mean(1))
            frozen = half[2][fitted].mean(1)
            now3 = factor * half[2][tested[:, 0]]
            print(f"I {way}, capacities of the unseen years {factor:.1f} times those of the development years: I2 met in {np.mean(np.abs(ratio - 1) <= 0.2):.2f}, "
                  f"I3 in {np.mean(np.abs(now3 - frozen) < np.abs(now3 - 2500.0)):.2f} of the draws")
    h, out = redispatch_hours(LINES_FROM, last), line_days(LINES_FROM, last)
    year, month = calendar(LINES_FROM, len(h))
    key = year * 12 + month
    for added in (0.0, 3.0, 6.0, 12.0):
        x = np.minimum(24.0, h + added * out)
        got = []
        for _ in range(1000):
            chosen = rng.choice(np.unique(key), 59)
            days = [np.flatnonzero(key == m) for m in chosen]
            got.append(compare(x[np.concatenate(days)], out[np.concatenate(days)], np.repeat(np.arange(59), [len(q) for q in days])))
        got = np.array(got)
        true = compare(x, out, key)
        print(f"L: {added:.0f} h a day added: share on top {true[1]:.3f}; draws of 59 months with ratio of 1.1 or more {np.mean(got[:, 0] >= 1.1):.2f}, "
              f"share of 0.1 or more {np.mean(got[:, 1] >= 0.1):.2f}, of 0.3 or more {np.mean(got[:, 1] >= 0.3):.2f}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["fit", "power", "test"])
    parser.add_argument("frozen", type=pathlib.Path, nargs="?")
    parser.add_argument("--open-the-seal", action="store_true")
    args = parser.parse_args()
    if args.command == "fit":
        args.frozen.write_text(json.dumps(fit(), indent=1) + "\n")
    elif args.command == "power":
        power()
    elif not args.open_the_seal:
        sys.exit("the years from 2022 on are sealed: --open-the-seal after the freeze")
    else:
        unseen(json.loads(args.frozen.read_text()))
