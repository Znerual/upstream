"""Power stations at warm rivers: output that the limits of the discharge permits cost (docs/research/cooling-limits.md).

  fetch                  downloads weather, river flow and river temperature; the season of the test goes to WORK/sealed
  fit                    river temperature from weather and flow, margin from EDF's yearly losses, both without 2026; prints the check
  power                  limits of L2 and L3, and the chance that a true and a wrong law pass, from the weather of the years before
  test --open-the-seal   runs the test once with the constants of regions/austria/cooling_limits.json

WORK/sealed/edf_unavail.csv holds EDF's messages of unavailability of 2026 (opendata.edf.fr, Licence Ouverte 2.0). Weather: Meteo-France, daily
climatological data (data.gouv.fr, Licence Ouverte 2.0). Flow and river temperature: Hub'Eau (Licence Ouverte 2.0). Nothing of it is shipped.
Usage: uv run --project pipeline python -I pipeline/cooling_limits_test.py WORK fetch|fit|power|test
"""

import argparse
import collections
import csv
import datetime as dt
import gzip
import io
import json
import math
import pathlib
import time
import urllib.request

import numpy as np

CONSTANTS = pathlib.Path(__file__).resolve().parent.parent / "regions/austria/cooling_limits.json"
HUB = "https://hubeau.eaufrance.fr/api"
METEO = "https://meteofrance.s3.sbg.io.cloud.ovh.net/data/synchro_ftp/BASE/QUOT"
FIRST, TEST_YEAR = 2000, 2026
SEASON = ((6, 1), (9, 30))
# Limits: ASNR, technical note of July 2025, first level: (largest temperature below the station, largest warming), summer.
# `once` and `towers`: MW of the reactors with and without once-through cooling. `river`: gauge of the temperature, `own` whether the
# water there has passed the station. `flow`: gauges, the newer ones close the gaps of the old ones.
SITES = {
    "BUGEY": {"dep": "01", "weather": "01089001", "flow": ["V163002002", "V163002001"], "river": "06080000", "own": False, "once": 1820.0, "towers": 1760.0, "most": 26.0, "warming": 5.0},
    "ST ALBAN": {"dep": "69", "weather": "69029001", "flow": ["V300002003", "V300002002"], "river": "06104000", "own": True, "once": 2670.0, "towers": 0.0, "most": 28.0, "warming": 3.0},
    "TRICASTIN": {"dep": "26", "weather": "26198001", "flow": ["V453001002", "V453001001"], "river": "06113500", "own": False, "once": 3660.0, "towers": 0.0, "most": 28.0, "warming": 6.0},
    "GOLFECH": {"dep": "47", "weather": "47091001", "flow": ["O614001001"], "river": "05117000", "own": True, "once": 0.0, "towers": 2620.0, "most": 28.0, "warming": 1.25},
}
# Heat to the river for each MW of electricity: twice the output at 33 % efficiency; a station with towers sends 5 % of it.
HEAT, TOWER_SHARE = 2.0, 0.05
AVAILABLE = 0.8
# Losses for all environmental limits at all river stations, TWh a year, read by eye from the chart of EDF's note on the summer of 2022.
RECORD = {2000: 1.1, 2001: 0.25, 2002: 0.05, 2003: 5.4, 2004: 0.95, 2005: 2.7, 2006: 2.15, 2007: 0.0, 2008: 0.1, 2009: 0.1, 2010: 0.1, 2011: 0.47, 2012: 0.1, 2013: 0.1,
          2014: 0.2, 2015: 0.68, 2016: 0.0, 2017: 0.0, 2018: 1.35, 2019: 0.65, 2020: 0.2, 2021: 0.0, 2022: 0.5}
ENVIRONMENT = "Causes externes li\u00e9es \u00e0 l'environnement"


def get(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (compatible; research-download)"})
    with urllib.request.urlopen(request, timeout=300) as r:
        data = r.read()
    time.sleep(1)
    return data


def pages(url: str) -> list[dict]:
    rows = []
    while url:
        page = json.loads(get(url))
        rows += page["data"]
        url = page.get("next")
    return rows


def write(path: pathlib.Path, days: dict[str, float]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f"{d},{v}\n" for d, v in sorted(days.items())), encoding="utf-8")


def read(path: pathlib.Path) -> dict[str, float]:
    return {d: float(v) for d, v in (line.split(",") for line in path.read_text(encoding="utf-8").splitlines())}


def split(work: pathlib.Path, name: str, days: dict[str, float]) -> None:
    """Days before the year of the test for the development, the others under the seal; prints the numbers of days only."""
    old = {d: v for d, v in days.items() if d < f"{TEST_YEAR}-01-01"}
    new = {d: v for d, v in days.items() if d >= f"{TEST_YEAR - 1}-12-01"}
    write(work / "dev" / name, old)
    write(work / "sealed" / name, new)
    print(f"{name}: {len(old)} days before {TEST_YEAR}, {len(new)} sealed")


def fetch(work: pathlib.Path) -> None:
    for site, s in SITES.items():
        air = read(work / "dev" / f"air-{site}.csv") | read(work / "sealed" / f"air-{site}.csv") if (work / "sealed" / f"air-{site}.csv").exists() else {}
        for part in ("previous-1950-2024", "latest-2025-2026") if not air else ():
            text = gzip.decompress(get(f"{METEO}/Q_{s['dep']}_{part}_RR-T-Vent.csv.gz")).decode("utf-8", "replace")
            for r in csv.DictReader(io.StringIO(text), delimiter=";"):
                if r["NUM_POSTE"].strip() == s["weather"] and r["AAAAMMJJ"] >= f"{FIRST - 1}" and r["TN"] and r["TX"]:
                    d = r["AAAAMMJJ"]
                    air[f"{d[:4]}-{d[4:6]}-{d[6:]}"] = (float(r["TN"]) + float(r["TX"])) / 2
        split(work, f"air-{site}.csv", air)
        flow = {}
        for gauge in s["flow"]:  # the later one in the list goes first where both have the day
            rows = pages(f"{HUB}/v2/hydrometrie/obs_elab?code_entite={gauge}&grandeur_hydro_elab=QmnJ&date_debut_obs_elab={FIRST - 1}-12-01&size=20000")
            flow |= {r["date_obs_elab"][:10]: r["resultat_obs_elab"] / 1000 for r in rows if r["resultat_obs_elab"] is not None}
        split(work, f"flow-{site}.csv", flow)
        days = collections.defaultdict(list)
        for year in range(2008, 2018):
            for r in pages(f"{HUB}/v1/temperature/chronique?code_station={s['river']}&date_debut_mesure={year}-01-01&date_fin_mesure={year}-12-31&size=20000"):
                days[r["date_mesure_temp"]].append(float(r["resultat"]))
        river = {d: sum(v) / len(v) for d, v in days.items() if len(v) >= 20}
        write(work / "dev" / f"river-{site}.csv", river)
        print(f"river-{site}.csv: {len(river)} days")


# --- the law ---


def warming(site: dict, share: float, flow: float) -> float:
    """Warming of the mixed river, K, when the station runs at `share` of its output."""
    return HEAT * share * (site["once"] + TOWER_SHARE * site["towers"]) / (4.186 * flow)


def lost_share(site: dict, river: float, flow: float, margin: float) -> float:
    """Share of the output that the limits cost at the temperature `river` of the water above the station."""
    room = min(site["most"] - margin - river, site["warming"])
    full = warming(site, 1.0, flow)
    if site["once"] == 0 or site["towers"] == 0:
        return 1 - min(max(room / full, 0.0), 1.0)
    # Reactors with once-through cooling go down first, those with towers when nothing is left.
    towers = HEAT * TOWER_SHARE * site["towers"] / (4.186 * flow)
    if room <= 0:
        return 1.0
    kept = min(max((room - towers) / (full - towers), 0.0), 1.0)
    total = site["once"] + site["towers"]
    return (1 - kept) * site["once"] / total


def smooth(air: dict[str, float], days: float) -> dict[str, float]:
    out, state = {}, None
    keep = math.exp(-1 / days)
    for d in sorted(air):
        state = air[d] if state is None else keep * state + (1 - keep) * air[d]
        out[d] = state
    return out


def terms(day: str, mean: float, slow: float, flow: float) -> list[float]:
    angle = 2 * math.pi * dt.date.fromisoformat(day).timetuple().tm_yday / 365.25
    return [1.0, mean, slow, math.cos(angle), math.sin(angle), math.log(flow)]


def table(part: pathlib.Path, site: str, before: pathlib.Path | None = None) -> dict[str, tuple[list[float], float]]:
    """Terms of the river temperature and the flow for each day with weather and flow."""
    air, flow = read(part / f"air-{site}.csv"), read(part / f"flow-{site}.csv")
    if before:
        air = read(before / f"air-{site}.csv") | air
    fast, slow = smooth(air, 5.0), smooth(air, 30.0)
    return {d: (terms(d, fast[d], slow[d], q), q) for d, q in flow.items() if d in fast and q > 0}


def in_season(day: str) -> bool:
    return SEASON[0] <= (int(day[5:7]), int(day[8:])) <= SEASON[1]


def river_law(work: pathlib.Path, site: str) -> tuple[np.ndarray, float, float]:
    """Constants of the river temperature, their error on years left out, and the correlation of the error from day to day."""
    s, rows, river = SITES[site], table(work / "dev", site), read(work / "dev" / f"river-{site}.csv")
    days = [d for d in sorted(river) if d in rows and 5 <= int(d[5:7]) <= 10]
    x = np.array([rows[d][0] for d in days])
    y = np.array([river[d] - (warming(s, AVAILABLE, rows[d][1]) if s["own"] else 0.0) for d in days])
    years = np.array([int(d[:4]) for d in days])
    left = np.zeros(len(y))
    for year in set(years):
        k = years != year
        left[~k] = y[~k] - x[~k] @ np.linalg.lstsq(x[k], y[k], rcond=None)[0]
    print(f"  {site}: {len(days)} days in {len(set(years))} years, error on years left out {left.std():.2f} K (mean {left.mean():+.2f})")
    return np.linalg.lstsq(x, y, rcond=None)[0], float(np.sqrt((left**2).mean())), float(np.corrcoef(left[1:], left[:-1])[0, 1])


def losses(rows: dict, site: str, law: np.ndarray, margin: float, error: dict | None = None) -> dict[str, float]:
    """GWh lost on each day of the season with full availability."""
    s = SITES[site]
    size = (s["once"] + s["towers"]) * 0.024
    return {d: size * lost_share(s, float(np.dot(law, t)) + (error or {}).get(d, 0.0), q, margin) for d, (t, q) in rows.items() if in_season(d)}


def by_year(laws: dict, rows: dict, margin: float) -> dict[int, float]:
    out = collections.defaultdict(float)
    for site in SITES:
        for d, v in losses(rows[site], site, laws[site], margin).items():
            out[int(d[:4])] += AVAILABLE * v / 1000
    return out


def fit(work: pathlib.Path) -> None:
    laws, errors, chain = {}, {}, {}
    for site in SITES:
        laws[site], errors[site], chain[site] = river_law(work, site)
    rows = {site: table(work / "dev", site) for site in SITES}
    want = sum(RECORD.values())
    # The margin (K) with which the sum of the years 2000 to 2022 is met: one number for forecast errors and the hours of the day.
    margins = np.arange(-2.0, 4.01, 0.1)
    totals = [sum(v for y, v in by_year(laws, rows, m).items() if y in RECORD) for m in margins]
    margin = float(margins[int(np.argmin([abs(t - want) for t in totals]))])
    made = by_year(laws, rows, margin)
    print(f"margin {margin:.1f} K: {sum(made[y] for y in RECORD):.1f} TWh for {want:.1f}")
    for y in sorted(RECORD):
        print(f"  {y}: law {made[y]:.2f}, record {RECORD[y]:.2f} TWh")
    a, b = np.array([made[y] for y in RECORD]), np.array(list(RECORD.values()))
    k = np.array(list(RECORD)) != 2003
    print(f"  correlation of the years {np.corrcoef(a, b)[0, 1]:.2f}, without 2003 {np.corrcoef(a[k], b[k])[0, 1]:.2f}")
    CONSTANTS.write_text(json.dumps({"margin_k": round(margin, 1), "sites": {s: {"river": [round(float(v), 4) for v in laws[s]], "error_k": round(errors[s], 2), "day_to_day": round(chain[s], 2)} for s in SITES}}, indent=2) + "\n", encoding="utf-8")


def area(score: np.ndarray, hit: np.ndarray) -> float:
    """Chance that a day with a loss has the higher score than one without (ties count half)."""
    a, b = score[hit], score[~hit]
    if not len(a) or not len(b):
        return math.nan
    return float((np.sum(a[:, None] > b[None, :]) + 0.5 * np.sum(a[:, None] == b[None, :])) / (len(a) * len(b)))


def verdicts(law: np.ndarray, usual: np.ndarray, real: np.ndarray, limits: list[float]) -> tuple[list[float], list[bool]]:
    """Total of the law over the record, the area over all station days, that area less the one of the calendar; and whether L1 to L3 hold.

    `limits`: of L2 and L3."""
    ratio = law.sum() / real.sum() if real.sum() > 0 else math.inf
    a, b = area(law, real > 0), area(usual, real > 0)
    return [ratio, a, a - b], [0.4 <= ratio <= 2.5, a >= limits[0], a - b >= limits[1]]


def calendar(rows: dict, site: str, law: np.ndarray, c: dict, without: str = "") -> dict[str, float]:
    """Mean loss of the law around each day of the calendar (7 days on both sides) in the years before the test, without the year `without`."""
    days = collections.defaultdict(list)
    for d, v in expected(rows, site, law, c).items():
        if d[:4] != without:
            for k in range(-7, 8):
                days[(dt.date.fromisoformat(d) + dt.timedelta(days=k)).isoformat()[5:]].append(v)
    return {d: sum(v) / len(v) for d, v in days.items()}


def expected(rows: dict, site: str, law: np.ndarray, c: dict) -> dict[str, float]:
    """Mean loss over the error of the river temperature, five equally likely values of a normal distribution."""
    out = collections.defaultdict(float)
    for z in (-1.2816, -0.5244, 0.0, 0.5244, 1.2816):
        shift = dict.fromkeys(rows, z * c["sites"][site]["error_k"])
        for d, v in losses(rows, site, law, c["margin_k"], shift).items():
            out[d] += v / 5
    return out


def power(work: pathlib.Path) -> None:
    c = json.loads(CONSTANTS.read_text(encoding="utf-8"))
    rng = np.random.default_rng(1)
    rows = {site: table(work / "dev", site) for site in SITES}
    law = {site: np.array(c["sites"][site]["river"]) for site in SITES}
    wrong = {"true law": (0.0, 1.0), "river 2 K colder": (-2.0, 1.0), "river 2 K warmer": (2.0, 1.0), "a quarter of the loss": (0.0, 0.25), "four times the loss": (0.0, 4.0)}
    years = range(2015, 2026)
    seasons = {}
    for year in years:
        for site in SITES:
            r = {d: v for d, v in rows[site].items() if d[:4] == str(year)}
            seasons[year, site] = r, expected(r, site, law[site], c), calendar(rows[site], site, law[site], c, str(year))
    drawn = {}
    for name, (shift, factor) in wrong.items():
        drawn[name], runs = [], 0
        for year in years:
            for _ in range(40):
                made, usual, real = [], [], []
                for site, s in SITES.items():
                    r, x, u = seasons[year, site]
                    e, error = {}, 0.0
                    k, sd = c["sites"][site]["day_to_day"], c["sites"][site]["error_k"]
                    for d in sorted(r):
                        error = k * error + math.sqrt(1 - k * k) * rng.normal(0, sd)
                        e[d] = error + shift
                    y = losses(r, site, law[site], c["margin_k"], e)
                    made += [x[d] for d in sorted(y)]
                    usual += [u[d[5:]] for d in sorted(y)]
                    real += [min(factor * y[d], (s["once"] + s["towers"]) * 0.024) for d in sorted(y)]
                real = np.array(real)
                runs += 1
                if (real > 0).sum() >= 10:
                    drawn[name].append((np.array(made), np.array(usual), real))
        print(f"{name}: readable {len(drawn[name]) / runs:.2f} of {runs} seasons")

    def passed(name: str, limits: list[float]) -> np.ndarray:
        """Shares of the readable seasons that meet L1, L2, L3 and all of them."""
        ok = [verdicts(*x, limits)[1] for x in drawn[name]]
        return np.array([[*k, all(k)] for k in ok]).mean(axis=0) if ok else np.zeros(4)

    # The strictest pair of limits that the true law passes in 80 % of the seasons.
    for limits in ([a, b] for b in (0.10, 0.05, 0.02) for a in (0.90, 0.85, 0.80, 0.75)):
        if passed("true law", limits)[3] >= 0.8:
            break
    else:
        limits = None
    shown = limits or [0.75, 0.02]
    for name in wrong:
        print(f"limits {shown}, {name}: " + ", ".join(f"{n} {v:.2f}" for n, v in zip(("L1", "L2", "L3", "all"), passed(name, shown), strict=True)))
    sharp = limits is not None and all(passed(n, limits)[3] <= 0.35 for n in ("a quarter of the loss", "four times the loss"))
    print(f"the test may run: {'yes' if sharp else 'NO'}")
    c["limits"] = limits if sharp else None
    CONSTANTS.write_text(json.dumps(c, indent=2) + "\n", encoding="utf-8")


# --- the test ---


def messages(work: pathlib.Path) -> tuple[dict, dict]:
    """MWh lost for environmental causes, and MWh out of service for all others, by site and day, from the last version of each message."""
    last = {}
    with (work / "sealed/edf_unavail.csv").open(encoding="utf-8") as f:
        for r in csv.DictReader(f):
            k = r["identifiant"]
            if k not in last or int(r["numero_de_version"]) > int(last[k]["numero_de_version"]):
                last[k] = r
    hours = collections.defaultdict(lambda: [0.0, 0.0])
    for r in last.values():
        unit = r["nom"].strip()
        if r["type"].startswith("Chronique"):  # schedules of the least power and of the reserve, not an unavailability
            continue
        if not r["filiere"].startswith("Nucl") or r["status"].startswith("Annul") or not r["date_de_fin"] or not r["date_de_debut"]:
            continue
        kind = 0 if ENVIRONMENT in r["information_complementaire"] else 1
        missing = float(r["puissance_maximale_mw"]) - float(r["puissance_disponible_mw"])
        a, b = (dt.datetime.fromisoformat(r[k]).astimezone(dt.UTC).replace(tzinfo=None) for k in ("date_de_debut", "date_de_fin"))
        t = max(a, dt.datetime(TEST_YEAR, SEASON[0][0], 1)).replace(minute=0, second=0)
        while t < min(b, dt.datetime(TEST_YEAR, 10, 1)):
            part = (min(b, t + dt.timedelta(hours=1)) - max(a, t)).total_seconds() / 3600
            cell = hours[unit, t]
            cell[kind] = max(cell[kind], missing * part)
            t += dt.timedelta(hours=1)
    lost, out = collections.defaultdict(float), collections.defaultdict(float)
    for (unit, t), (environment, other) in hours.items():
        key = unit.rsplit(" ", 1)[0], t.date().isoformat()
        out[key] += other
        lost[key] += max(environment - other, 0.0)
    return lost, out


def unseen_test(work: pathlib.Path) -> None:
    c = json.loads(CONSTANTS.read_text(encoding="utf-8"))
    if not c.get("limits"):
        raise SystemExit("no limits with enough power: the test does not run")
    lost, out = messages(work)
    made, usual, real = [], [], []
    for site, s in SITES.items():
        rows = table(work / "sealed", site, work / "dev")
        x = expected({d: v for d, v in rows.items() if d[:4] == str(TEST_YEAR)}, site, np.array(c["sites"][site]["river"]), c)
        u = calendar(table(work / "dev", site), site, np.array(c["sites"][site]["river"]), c)
        full = (s["once"] + s["towers"]) * 24
        days = sorted(x)
        a = np.array([x[d] * max(1 - out[site, d] / full, 0.0) for d in days])
        b = np.array([lost[site, d] / 1000 for d in days])
        print(f"  {site}: {len(days)} days, law {a.sum():.0f} GWh, record {b.sum():.0f} GWh on {int((b > 0).sum())} days, area {area(a, b > 0):.2f}")
        made += list(a)
        usual += [u[d[5:]] for d in days]
        real += list(b)
    others = sum(v for (site, _), v in lost.items() if site not in SITES) / 1000
    made, real = np.array(made), np.array(real)
    print(f"  other stations: {others:.0f} GWh (for information)")
    if (real > 0).sum() < 10:
        print(f"L0: {int((real > 0).sum())} station days with a loss, fewer than 10: the season cannot decide")
        return
    (ratio, a, more), (one, two, three) = verdicts(made, np.array(usual), real, c["limits"])
    print(f"L1: law over record {ratio:.2f}, limits 0.4 to 2.5: {'met' if one else 'MISSED'}")
    print(f"L2: area {a:.2f}, limit {c["limits"][0]}: {'met' if two else 'MISSED'}")
    print(f"L3: area above the one of the calendar {more:+.2f}, limit {c["limits"][1]}: {'met' if three else 'MISSED'}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("work", type=pathlib.Path)
    parser.add_argument("command", choices=["fetch", "fit", "power", "test"])
    parser.add_argument("--open-the-seal", action="store_true")
    args = parser.parse_args()
    if args.command == "test" and not args.open_the_seal:
        raise SystemExit("the test runs once: add --open-the-seal")
    {"fetch": fetch, "fit": fit, "power": power, "test": unseen_test}[args.command](args.work)


if __name__ == "__main__":
    main()
