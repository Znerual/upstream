"""Second round of the links of industrial water, cooling water and air conditioning: fits and tests of docs/research/water-demand-round-2.md.

Usage: uv run --project pipeline python -I pipeline/water_demand_test.py WORK COMMAND
  fetch                  downloads the tables and splits them into WORK/dev and WORK/sealed; prints counts only
  fit                    writes the constants (regions/austria/water_demand_links.json) from WORK/dev
  test --open-the-seal   runs the unseen test once with the constants of that file
Sources: Eurostat env_wat_abs, sts_inpr_a, nrg_bal_peh, nrg_cb_em, nrg_chdd_m (CC BY 4.0); energy-charts.info, Fraunhofer ISE (CC BY 4.0),
load of Austria; GeoSphere Austria, klima-v2-1d (CC BY 4.0), daily mean temperature of seven stations.
"""

import argparse
import calendar
import collections
import csv
import datetime as dt
import json
import math
import pathlib
import time
import urllib.request
import zoneinfo

import numpy as np

CONSTANTS = pathlib.Path(__file__).resolve().parent.parent / "regions/austria/water_demand_links.json"
EUROSTAT = "https://ec.europa.eu/eurostat/api/dissemination/sdmx/2.1/data"
GEOSPHERE = "https://dataset.api.hub.geosphere.at/v1/station/historical/klima-v2-1d"
CHARTS = "https://api.energy-charts.info/public_power"
# Countries whose branch water was used in entry 2026-12-23-14, and Austria: development.
PANEL = {"AT", "BE", "BG", "CZ", "DE", "DK", "ES", "FI", "HR", "NL", "PL", "RS", "SE", "SI"}
# Millions of people that a station stands for.
STATIONS = {"5904": 2.9, "16412": 1.25, "5000": 1.5, "6305": 0.56, "11803": 0.76, "20212": 0.56, "11104": 0.4}
SPLIT_YEAR = 2020
# Fuels that heat water: weight of a MWh against a coal unit (industrial-water.md, section 2.4; a reactor turns less heat into power).
STEAM = {"C0000X0350-0370": 1.0, "C0350-0370": 1.0, "P1000": 1.0, "S2000": 1.0, "O4000XBIO": 1.0, "G3000": 0.44, "N900H": 1.3}
SUMMER = (5, 6, 7, 8, 9)
CLIMATE_CAP = 320.0
SPREAD = 0.006
TRENDS = {"manufacturing": -0.025, "cooling": 0.0}
RULES = {"manufacturing": (0.4, 20.0), "cooling": (0.7, 100.0)}


def rows_of(path: pathlib.Path) -> list[dict[str, str]]:
    with open(path, encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def write_rows(path: pathlib.Path, rows: list[dict], fields: list[str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fields, extrasaction="ignore", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def get(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (compatible; research-download)"})
    with urllib.request.urlopen(request, timeout=300) as answer:
        return answer.read()


# --- download and split ---


def fetch(work: pathlib.Path) -> None:
    raw = work / "raw"
    raw.mkdir(parents=True, exist_ok=True)
    queries = {
        "env_wat_abs": "",
        "sts_inpr_a": "A.PRD.C.CA.I21.",
        "nrg_bal_peh": "A.GEP..GWH.",
        "nrg_cb_em": "",
        "nrg_chdd_m": "",
    }
    for name, key in queries.items():
        path = raw / f"{name}.csv"
        if not path.exists():
            path.write_bytes(get(f"{EUROSTAT}/{name}/{key}?format=SDMX-CSV"))
    today = dt.date.today()
    for station in STATIONS:
        path = raw / f"t-{station}.csv"
        if not path.exists():
            query = f"parameters=tl_mittel&station_ids={station}&start=2015-01-01T00:00&end={today}T00:00&output_format=csv"
            path.write_bytes(get(f"{GEOSPHERE}?{query}"))
            time.sleep(1)
    zone = zoneinfo.ZoneInfo("Europe/Vienna")
    load = collections.defaultdict(list)
    for year in range(2015, today.year + 1):
        path = raw / f"at-{year}.json"
        if not path.exists():
            path.write_bytes(get(f"{CHARTS}?country=at&start={year}-01-01&end={year}-12-31"))
            time.sleep(30)
        table = json.loads(path.read_bytes())
        for kind in table["production_types"]:
            if kind["name"] == "Load":
                for at, value in zip(table["unix_seconds"], kind["data"], strict=True):
                    if value is not None:
                        load[dt.datetime.fromtimestamp(at, zone).date()].append(value)
        path.unlink()
    days = [{"date": d, "mw": sum(v) / len(v)} for d, v in sorted(load.items()) if len(v) >= 88]
    water = [r for r in rows_of(raw / "env_wat_abs.csv") if r["wat_src"] == "FRW" and r["unit"] == "MIO_M3" and r["OBS_VALUE"]]
    power = [r for r in rows_of(raw / "nrg_cb_em.csv") if r["nrg_bal"] == "AIM" and r["OBS_VALUE"] and r["TIME_PERIOD"] >= "2008"]
    for name, seen in (("dev", True), ("sealed", False)):
        parts = {
            "water": ([r for r in water if (r["geo"] in PANEL) == seen], ["wat_proc", "geo", "TIME_PERIOD", "OBS_VALUE"]),
            "electricity": ([r for r in power if (int(r["TIME_PERIOD"][:4]) <= SPLIT_YEAR) == seen], ["geo", "TIME_PERIOD", "OBS_VALUE"]),
            "load": ([r for r in days if (r["date"].year <= SPLIT_YEAR) == seen], ["date", "mw"]),
        }
        for part, (rows, fields) in parts.items():
            write_rows(work / name / f"{part}.csv", rows, fields)
            print(name, part, len(rows))
    (raw / "env_wat_abs.csv").unlink()
    (raw / "nrg_cb_em.csv").unlink()


# --- water against output and generation ---


def water_of(path: pathlib.Path, process: str) -> dict[str, dict[int, float]]:
    out = collections.defaultdict(dict)
    for r in rows_of(path):
        if r["wat_proc"] == process and r["geo"] != "AT":
            out[r["geo"]][int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    return out


def output_of(work: pathlib.Path) -> dict[str, dict[int, float]]:
    out = collections.defaultdict(dict)
    for r in rows_of(work / "raw/sts_inpr_a.csv"):
        if r["OBS_VALUE"] and (r["nace_r2"], r["s_adj"], r["unit"]) == ("C", "CA", "I21"):
            out[r["geo"]][int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    return out


def heat_of(work: pathlib.Path) -> dict[str, dict[int, float]]:
    out = collections.defaultdict(lambda: collections.defaultdict(float))
    for r in rows_of(work / "raw/nrg_bal_peh.csv"):
        if r["siec"] in STEAM and r["OBS_VALUE"]:
            out[r["geo"]][int(r["TIME_PERIOD"])] += STEAM[r["siec"]] * float(r["OBS_VALUE"])
    return out


def interpolated(series: dict[int, float]) -> bool:
    """A straight line through more than 30 % of the years: a survey every few years, not a yearly record."""
    inner = [y for y in series if y - 1 in series and y + 1 in series]
    return bool(inner) and sum(abs(series[y + 1] - 2 * series[y] + series[y - 1]) <= 1e-3 * series[y] for y in inner) / len(inner) > 0.3


def usable(water: dict, floor: float) -> dict:
    return {g: d for g, d in water.items() if d and not interpolated(d) and max(d.values()) >= floor}


def changes(water: dict, driver: dict, cap: float, floor: float) -> dict[str, tuple[np.ndarray, np.ndarray]]:
    """Yearly changes of the logarithm of the driver and of the water by country, each without the country's mean."""
    out = {}
    for g, d in usable(water, floor).items():
        x = driver.get(g, {})
        pairs = []
        for y in sorted(d):
            if y - 1 in d and min(d[y], d[y - 1], x.get(y, 0), x.get(y - 1, 0)) > 0:
                a, b = math.log(x[y] / x[y - 1]), math.log(d[y] / d[y - 1])
                if 0 < abs(b) < cap and abs(a) < cap:
                    pairs.append((a, b))
        if len(pairs) >= 8:
            table = np.array(pairs)
            table -= table.mean(axis=0)
            out[g] = (table[:, 0], table[:, 1])
    return out


def slope(cases: dict) -> tuple[float, float]:
    """Slope over all countries, weighted by the inverse variance of a country's changes, and the larger of its two standard errors
    (independent years; clusters by country)."""
    weight = {g: max(np.median(np.abs(w)) * 1.4826, 0.02) ** -2 for g, (_, w) in cases.items()}
    den = sum(weight[g] * (x @ x) for g, (x, _) in cases.items())
    e = sum(weight[g] * (x @ w) for g, (x, w) in cases.items()) / den
    cluster = math.sqrt(sum((weight[g] * (x @ (w - e * x))) ** 2 for g, (x, w) in cases.items())) / den
    return e, max(1 / math.sqrt(den), cluster)


def ahead(water: dict, driver: dict, floor: float, e: float, trend: float, years: int = 5) -> float:
    """Mean error of the logarithm of the water `years` ahead, countries with equal weight."""
    errors = []
    for g, d in usable(water, floor).items():
        x = driver.get(g, {})
        case = [
            abs(math.log(d[y + years] / d[y]) - e * math.log(x[y + years] / x[y]) - trend * years)
            for y in d
            if min(d.get(y + years, 0), d[y], x.get(y, 0), x.get(y + years, 0)) > 0
        ]
        if len(case) >= 5:
            errors.append(sum(case) / len(case))
    return sum(errors) / len(errors)


# --- electricity against heat ---


def degree_days(work: pathlib.Path) -> dict[str, dict[str, float]]:
    out = collections.defaultdict(dict)
    for r in rows_of(work / "raw/nrg_chdd_m.csv"):
        if r["indic_nrg"] == "CDD" and r["OBS_VALUE"]:
            out[r["geo"]][r["TIME_PERIOD"]] = float(r["OBS_VALUE"])
    return out


def climate(days: dict[str, float], first: int, last: int) -> float:
    total = sum(v for k, v in days.items() if first <= int(k[:4]) <= last)
    return min(total / (last - first + 1), CLIMATE_CAP)


def monthly_response(use: dict[str, float], days: dict[str, float], years: range) -> tuple[float, float] | None:
    """Change of the logarithm of the consumption per cooling degree day a day, May to September, and its standard error."""
    keys = [[f"{y}-{m:02d}" for m in SUMMER] for y in years]
    keys = [k for k in keys if all(q in use and q in days for q in k)]
    if len(keys) < 4:
        return None
    x, y = [], []
    for i, months in enumerate(keys):
        for m, key in enumerate(months):
            year, month = int(key[:4]), int(key[5:])
            n = calendar.monthrange(year, month)[1]
            free = sum(calendar.weekday(year, month, d) >= 5 for d in range(1, n + 1)) / n
            x.append([float(i == k) for k in range(len(keys))] + [float(m == k) for k in range(1, 5)] + [free, days[key] / n])
            y.append(math.log(use[key] / n))
    a, b = np.array(x), np.array(y)
    c = np.linalg.lstsq(a, b, rcond=None)[0]
    left = b - a @ c
    variance = left @ left / (len(b) - a.shape[1])
    return float(c[-1]), math.sqrt(variance * np.linalg.pinv(a.T @ a)[-1, -1])


SMALL_OR_COLD = {"EU27_2020", "EA20", "EA21", "CY", "MT", "NO", "SE", "IE", "UK", "FI", "DK", "EE"}


def responses(work: pathlib.Path, part: str, years: range, past: tuple[int, int]) -> list[tuple[str, float, float, float]]:
    days = degree_days(work)
    use = collections.defaultdict(dict)
    for r in rows_of(work / part / "electricity.csv"):
        use[r["geo"]][r["TIME_PERIOD"]] = float(r["OBS_VALUE"])
    out = []
    for g in sorted(use):
        if g in SMALL_OR_COLD or g not in days or climate(days[g], 2008, 2019) < 8.0:
            continue
        found = monthly_response(use[g], days[g], years)
        if found:
            out.append((g, climate(days[g], *past), *found))
    return out


def easter(y: int) -> dt.date:
    a, b, c = y % 19, y // 100, y % 100
    h = (19 * a + b - b // 4 - (b - (b + 8) // 25 + 1) // 3 + 15) % 30
    k = (32 + 2 * (b % 4) + 2 * (c // 4) - h - c % 4) % 7
    m = (a + 11 * h + 22 * k) // 451
    return dt.date(y, (h + k - 7 * m + 114) // 31, (h + k - 7 * m + 114) % 31 + 1)


def holiday(d: dt.date) -> bool:
    return (d.month, d.day) == (8, 15) or (d - easter(d.year)).days in (39, 50, 60)


def austria(work: pathlib.Path, part: str, years: range) -> tuple[float, float]:
    """Change of the logarithm of the daily load per cooling degree day of the cities, 15 May to 15 September; error by clusters of ten days."""
    temperature = collections.defaultdict(dict)
    for station in STATIONS:
        for r in rows_of(work / f"raw/t-{station}.csv"):
            if r["tl_mittel"]:
                temperature[r["time"][:10]][station] = float(r["tl_mittel"])
    x, y, cluster = [], [], []
    for r in rows_of(work / part / "load.csv"):
        d, t = dt.date.fromisoformat(r["date"]), temperature.get(r["date"], {})
        if d.year not in years or not dt.date(d.year, 5, 15) <= d <= dt.date(d.year, 9, 15) or len(t) < 6:
            continue
        people = sum(STATIONS[s] for s in t)
        mean = sum(STATIONS[s] * v for s, v in t.items()) / people
        heat = sum(STATIONS[s] * (v - 21.0) for s, v in t.items() if v >= 24.0) / people
        free, before = holiday(d), d - dt.timedelta(1)
        j = (d - dt.date(d.year, 5, 15)).days / 60 - 1
        x.append(
            [float(d.year == k) for k in years]
            + [float(d.weekday() == k and not free) for k in range(5)]
            + [float(d.weekday() == 5), float(free), float(before.weekday() == 3 and holiday(before))]
            + [j, j**2, j**3, j**4, max(15.0 - mean, 0.0), heat]
        )
        y.append(math.log(float(r["mw"])))
        cluster.append(d.toordinal() // 10)
    a, b, groups = np.array(x), np.array(y), np.array(cluster)
    c = np.linalg.lstsq(a, b, rcond=None)[0]
    left, inverse = b - a @ c, np.linalg.pinv(a.T @ a)
    scores = [a[groups == k].T @ left[groups == k] for k in set(cluster)]
    return float(c[-1]), math.sqrt((inverse @ sum(np.outer(s, s) for s in scores) @ inverse)[-1, -1])


# --- fit and test ---


def parts(work: pathlib.Path, part: str) -> list[tuple[str, dict, dict]]:
    path = work / part / "water.csv"
    return [("manufacturing", water_of(path, "ABS_IND"), output_of(work)), ("cooling", water_of(path, "ABS_ELC_CL"), heat_of(work))]


def fit(work: pathlib.Path) -> None:
    constants = {}
    for name, water, driver in parts(work, "dev"):
        e, se = slope(changes(water, driver, *RULES[name]))
        constants[name] = {"elasticity": round(e, 2), "standard_error": round(se, 3), "trend": TRENDS[name]}
    found = responses(work, "dev", range(2008, SPLIT_YEAR + 1), (2008, 2019))
    c, r, s = (np.array([row[i] for row in found]) for i in (1, 2, 3))
    w = 1 / (s**2 + SPREAD**2)
    root = np.sqrt(w)
    law = np.linalg.lstsq(np.column_stack([np.ones_like(c), c]) * root[:, None], r * root, rcond=None)[0]
    e, se = austria(work, "dev", range(2015, 2020))
    constants["cooling_electricity"] = {
        "base": round(float(law[0]), 4),
        "per_degree_day": round(float(law[1]), 6),
        "constant": round(float((w * r).sum() / w.sum()), 4),
        "austria_cities": round(e, 5),
        "austria_cities_error": round(se, 5),
    }
    CONSTANTS.write_text(json.dumps(constants, indent=2) + "\n", encoding="utf-8")
    print(CONSTANTS.read_text(encoding="utf-8"))


def verdict(name: str, text: str, met: bool) -> bool:
    print(f"{name}: {text}: {'met' if met else 'MISSED'}")
    return met


def unseen_test(work: pathlib.Path) -> None:
    constants = json.loads(CONSTANTS.read_text(encoding="utf-8"))
    for (name, water, driver), rule in zip(parts(work, "sealed"), ("A", "B"), strict=True):
        law, cases = constants[name], changes(water, driver, *RULES[name])
        e0 = law["elasticity"]
        for g, (x, y) in cases.items():
            print(f"  {name} {g}: {len(x)} changes, slope {x @ y / (x @ x):.2f}")
        e, se = slope(cases)
        verdict(f"{rule}1", f"{name}, slope {e:.2f} (error {se:.2f}), law {e0:.2f}", e / se > 1.64 and 0.4 * e0 < e < 2 * e0)
        floor = RULES[name][1]
        error, still = ahead(water, driver, floor, e0, law["trend"]), ahead(water, driver, floor, 0.0, 0.0)
        verdict(f"{rule}2", f"{name}, five years ahead {error:.3f}, constant {still:.3f}", error < still)
        print(f"  for information, trend alone {ahead(water, driver, floor, 0.0, law['trend']):.3f}")
    law = constants["cooling_electricity"]
    e, se = austria(work, "sealed", range(SPLIT_YEAR + 1, 2027))
    e0 = law["austria_cities"]
    verdict("C1", f"Austria, response {e:.5f} (error {se:.5f}), law {e0:.5f}", e / se > 1.64 and 0.5 * e0 < e < 1.75 * e0)
    found = responses(work, "sealed", range(SPLIT_YEAR + 1, 2026), (2011, 2020))
    c, r, s = (np.array([row[i] for row in found]) for i in (1, 2, 3))
    w, p = 1 / (s**2 + SPREAD**2), law["base"] + law["per_degree_day"] * c
    for row, value in zip(found, p, strict=True):
        print(f"  {row[0]}: climate {row[1]:.0f}, response {row[2]:.4f} (error {row[3]:.4f}), law {value:.4f}")
    a, b = float((w * (r - p) ** 2).sum()), float((w * (r - law["constant"]) ** 2).sum())
    verdict("C2", f"{len(found)} countries, weighted error {a:.1f}, one response for all {b:.1f}", a < b)
    ratio = float((w * r).sum() / (w * p).sum())
    verdict("C3", f"size against the law {ratio:.2f}", 0.65 < ratio < 1.5)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("work", type=pathlib.Path)
    parser.add_argument("command", choices=["fetch", "fit", "test"])
    parser.add_argument("--open-the-seal", action="store_true")
    args = parser.parse_args()
    if args.command == "test" and not args.open_the_seal:
        raise SystemExit("the test runs once: add --open-the-seal")
    {"fetch": fetch, "fit": fit, "test": unseen_test}[args.command](args.work)


if __name__ == "__main__":
    main()
