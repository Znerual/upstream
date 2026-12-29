"""Rules for governments that fall between elections and for coalitions (docs/modules/politics-voters.md, sections 24.3, 24.4, 25.3 and 25.4).

Reads data/politics/release-2024 (ParlGov 2024, CC0, not in the repository) and the list of countries of data/politics/panel/test.csv. Fits the
candidates R0, R1 and G1 to G4 with each country left out and prints the criteria K9 (a) and K10 of the sixth and the seventh round.

Legal terms are recalled, not read.

Usage: uv run --no-project --with numpy python -I pipeline/politics_governments.py
"""

import csv
import datetime
import itertools
import pathlib
import sys

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "pipeline"))

from politics_tables import CAMPS, FAMILIES

RELEASE = ROOT / "data/politics/release-2024"
END = "2023-07-01"
DRAWS = 200
TERMS = {  # country: (from year, years); four years where nothing is given
    "AUS": [(1945, 3)],
    "NZL": [(1945, 3)],
    "BEL": [(1945, 4), (2014, 5)],
    "AUT": [(1945, 4), (2008, 5)],
    "FIN": [(1945, 3), (1954, 4)],
    "LVA": [(1945, 3), (1998, 4)],
    "SWE": [(1945, 4), (1970, 3), (1994, 4)],
    "TUR": [(1945, 4), (1983, 5), (2007, 4), (2018, 5)],
    **{c: [(1945, 5)] for c in ("CAN", "CYP", "FRA", "GBR", "IRL", "ITA", "LUX", "MLT")},
}
EARLY = ["constant", "no_majority", "camps", "passed"]
FORMATION = ["majority", "camps", "surplus", "largest", "span", "nat", "com", "before", "same", "rivals"]
CANDIDATES = {"G1": 4, "G2": 7, "G3": 9, "G4": 10}
MEMORY = 20.0  # years in which G4 remembers that two camps governed together; the others never forget
BY_TERM = {4: (0.328, 0.078), 5: (0.474, 0.172)}  # section 25.3
BANDS = {"together": (0.257, 0.069), "alone": (0.396, 0.106), "camps": (1.93, 0.223)}


def rows(name: str) -> list[dict]:
    with (RELEASE / f"view_{name}.csv").open() as f:
        return list(csv.DictReader(f))


def years(a: str, b: str) -> float:
    return (datetime.date.fromisoformat(b) - datetime.date.fromisoformat(a)).days / 365.25


def term(country: str, date: str) -> int:
    return [t for y, t in TERMS.get(country, [(1945, 4)]) if y <= int(date[:4])][-1]


def read() -> tuple[dict[str, list[dict]], dict[str, float]]:
    """Elections of every country with the seats of the camps and the first regular cabinet after each, and the places of the families."""
    with (ROOT / "data/politics/panel/test.csv").open() as f:
        countries = sorted({r["country"] for r in csv.DictReader(f)})
    family, places = {}, {c: [] for c in CAMPS}
    for r in rows("party"):
        family[r["party_id"]] = FAMILIES.get(r["family_name_short"]) or "other"
        if r["country_name_short"] in countries and r["left_right"]:
            places[family[r["party_id"]]].append(float(r["left_right"]))
    seats: dict = {c: {} for c in countries}
    for r in rows("election"):
        if r["election_type"] == "parliament" and r["election_date"] > "1945" and r["country_name_short"] in seats:
            of = seats[r["country_name_short"]].setdefault(r["election_date"], dict.fromkeys(CAMPS, 0.0))
            of[family[r["party_id"]]] += float(r["seats"] or 0)
    cabinets: dict = {c: {} for c in countries}
    for r in rows("cabinet"):
        if r["country_name_short"] in cabinets and r["start_date"] > "1945":
            key = (r["start_date"], r["cabinet_id"])
            c = cabinets[r["country_name_short"]].setdefault(key, {"caretaker": r["caretaker"], "camps": set(), "head": None})
            if r["cabinet_party"] == "1":
                c["camps"].add(family[r["party_id"]])
            if r["prime_minister"] == "1":
                c["head"] = family[r["party_id"]]
    out: dict = {}
    for country in countries:
        dates = sorted(d for d, s in seats[country].items() if sum(s.values()) > 0)
        for a, b in itertools.zip_longest(dates, dates[1:]):
            mine = [c for (start, _), c in sorted(cabinets[country].items()) if a <= start < (b or END)]
            mine = [c for c in mine if c["caretaker"] == "0" and c["camps"]]
            all_ = sum(seats[country][a].values())
            e = {"date": a, "seats": np.array([seats[country][a][c] / all_ for c in CAMPS]), "term": term(country, a)}
            e["length"] = years(a, b) if b else None
            e["early"] = b is not None and e["length"] < e["term"] - 0.5
            e["camps"] = frozenset(CAMPS.index(c) for c in mine[0]["camps"]) if mine else None
            e["head"] = CAMPS.index(mine[0]["head"]) if mine and mine[0]["head"] else None
            out.setdefault(country, []).append(e)
    return out, {c: float(np.mean(v)) for c, v in places.items()}


# Early elections.


def quarters(e: dict) -> np.ndarray:
    """Rows of the causes for the quarters of a full term in which an election is early."""
    n = 4 * e["term"] - 3
    have = e["seats"][list(e["camps"])].sum()
    return np.array([[1.0, float(have <= 0.5), len(e["camps"]) - 1.0, q / (4 * e["term"])] for q in range(1, n + 1)])


def early_rows(elections: list[dict]) -> tuple[np.ndarray, np.ndarray]:
    x, y = [], []
    for e in elections:
        if e["length"] is None or not e["camps"]:
            continue
        q = quarters(e)
        n = min(max(round(4 * e["length"]), 1), len(q))
        x.append(q[:n])
        y.append(np.r_[np.zeros(n - 1), float(e["early"])])
    return np.concatenate(x), np.concatenate(y)


def logistic(x: np.ndarray, y: np.ndarray, use: int) -> np.ndarray:
    """Newton's method, prior 0 with deviation 1 on the slopes."""
    a = np.zeros(x.shape[1])
    ridge = np.diag([1e-9] + [1.0] * (use - 1))
    for _ in range(50):
        p = 1 / (1 + np.exp(-x[:, :use] @ a[:use]))
        grad = x[:, :use].T @ (y - p) - ridge @ a[:use]
        a[:use] += np.linalg.solve((x[:, :use] * (p * (1 - p))[:, None]).T @ x[:, :use] + ridge, grad)
    return a


def early(data: dict) -> None:
    table = {k: early_rows(v) for k, v in data.items()}
    total, shares = {}, {}
    for name, use in (("R0", 1), ("R1", 4)):
        loss, by, terms = 0.0, [], {}
        for k, (x, y) in table.items():
            others = [t for j, t in table.items() if j != k]
            a = logistic(np.concatenate([t[0] for t in others]), np.concatenate([t[1] for t in others]), use)
            p = 1 / (1 + np.exp(-x @ a))
            loss -= float(np.log(np.where(y > 0, p, 1 - p)).sum())
            ended = [e for e in data[k] if e["length"] is not None and e["camps"]]
            for e in ended:
                of = 1 - np.prod(1 - 1 / (1 + np.exp(-quarters(e) @ a)))
                terms.setdefault(e["term"], {}).setdefault(k, []).append(of)
            by.append(np.mean([1 - np.prod(1 - 1 / (1 + np.exp(-quarters(e) @ a))) for e in ended]))
        total[name], shares[name] = loss, float(np.mean(by))
        a = logistic(*(np.concatenate(t) for t in zip(*table.values(), strict=True)), use)
        print(f"{name}: minus log likelihood {loss:.2f}, share of early elections {shares[name]:.3f}, " + ", ".join(f"{n} {v:.4f}" for n, v in zip(EARLY, a, strict=True)))
        means = {t: float(np.mean([np.mean(x) for x in v.values()])) for t, v in sorted(terms.items())}
        fine = all(abs(means[t] - m) <= w for t, (m, w) in BY_TERM.items())
        print(f"  by the legal term {({t: round(m, 3) for t, m in means.items()})}: K9 (a) of section 25.3 {'PASSED' if fine else 'FAILED'}")
    best = min(total, key=total.get)
    print(f"choice {best}; K9 (a) {'PASSED' if abs(shares[best] - 0.353) <= 0.063 else 'FAILED'}: {shares[best]:.3f}, band 0.353 +/- 0.063")


# Coalitions.


def sets(seats: np.ndarray, head: int) -> list[frozenset]:
    others = [i for i in range(len(CAMPS)) if seats[i] > 0 and i != head]
    return [frozenset({head, *c}) for n in range(len(others) + 1) for c in itertools.combinations(others, n)]


def causes(seats: np.ndarray, all_: list[frozenset], place: list[float], pairs: dict, last: frozenset | None, now: float) -> np.ndarray:
    """Causes of G4; `pairs` has the year of the last common government, `now` the oldest year that counts."""
    nat, com, big = CAMPS.index("nat"), CAMPS.index("com"), int(np.argmax(seats))
    first = set(np.argsort(-seats, kind="stable")[:2].tolist())
    out = []
    for s in all_:
        have = sum(seats[i] for i in s)
        two = list(itertools.combinations(sorted(s), 2))
        out.append(
            [
                have > 0.5,
                len(s) - 1,
                sum(have - seats[i] > 0.5 for i in s) if have > 0.5 else 0,
                big in s,
                max(place[i] for i in s) - min(place[i] for i in s),
                nat in s,
                com in s,
                sum(pairs.get(p, -1.0) >= now for p in two) / len(two) if two else 0,
                s == last,
                first <= s,
            ]
        )
    return np.array(out, dtype=float)


def remember(pairs: dict, s: frozenset, date: str) -> None:
    pairs.update(dict.fromkeys(itertools.combinations(sorted(s), 2), year(date)))


def year(date: str) -> float:
    return int(date[:4]) + (int(date[5:7]) - 1) / 12


def oldest(date: str, name: str) -> float:
    return year(date) - MEMORY if name == "G4" else 0.0


def formation_rows(elections: list[dict], place: list[float], name: str) -> list[tuple[np.ndarray, int]]:
    out, pairs, last = [], {}, None
    for e in elections:
        if not e["camps"]:
            continue
        s = e["camps"]
        if e["head"] is not None and all(e["seats"][i] > 0 for i in s):
            all_ = sets(e["seats"], e["head"])
            out.append((causes(e["seats"], all_, place, pairs, last, oldest(e["date"], name)), all_.index(s)))
        remember(pairs, s, e["date"])
        last = s
    return out


def conditional(cases: list[tuple[np.ndarray, int]], use: int) -> np.ndarray:
    """Conditional logit by Newton's method, prior 0 with deviation 3."""
    a = np.zeros(len(FORMATION))
    for _ in range(60):
        grad, bend = -a[:use] / 9, np.eye(use) / 9
        for x, k in cases:
            z = x[:, :use]
            w = np.exp(z @ a[:use] - (z @ a[:use]).max())
            w /= w.sum()
            m = w @ z
            grad += z[k] - m
            bend += (z * w[:, None]).T @ z - np.outer(m, m)
        step = np.linalg.solve(bend, grad)
        a[:use] += step * min(1.0, 2.0 / max(np.abs(step).max(), 1e-9))
    return a


def loss(a: np.ndarray, cases: list[tuple[np.ndarray, int]]) -> float:
    return sum(float(np.log(np.exp(x @ a - (x @ a)[k]).sum())) for x, k in cases)


def heads(elections: list[dict]) -> list[bool]:
    return [e["head"] == int(np.argmax(e["seats"])) for e in elections if e["head"] is not None]


def closed(name: str, elections: list[dict], a: np.ndarray, lead: float, place: list[float], rng: np.random.Generator) -> tuple:
    """A run through the elections in which the governments follow from those of the rule; the first is that of the record."""
    pairs, last, seen = {}, None, []
    grand = {CAMPS.index("soc"), CAMPS.index("chr")}
    for e in elections:
        if not e["camps"]:
            continue
        order = np.argsort(-e["seats"], kind="stable")
        if last is None:
            s = e["camps"]
        else:
            all_ = sets(e["seats"], int(order[0] if rng.random() < lead or e["seats"][order[1]] <= 0 else order[1]))
            z = causes(e["seats"], all_, place, pairs, last, oldest(e["date"], name)) @ a
            w = np.exp(z - z.max())
            s = all_[rng.choice(len(all_), p=w / w.sum())]
        remember(pairs, s, e["date"])
        last = s
        seen.append((set(order[:2].tolist()) <= s, len(s) == 1, len(s), grand <= s))
    return tuple(np.mean(seen, 0))


def known_shares(elections: list[dict]) -> np.ndarray:
    seen = [(set(np.argsort(-e["seats"], kind="stable")[:2].tolist()) <= e["camps"], len(e["camps"]) == 1, len(e["camps"])) for e in elections if e["camps"]]
    return np.mean(seen, 0)


def coalitions(data: dict, places: dict[str, float]) -> None:
    place = [places[c] for c in CAMPS]
    print("places from left to right:", {c: round(p, 2) for c, p in places.items()})
    total, fitted = dict.fromkeys(CANDIDATES, 0.0), {}
    for name, use in CANDIDATES.items():
        table = {k: formation_rows(v, place, name) for k, v in data.items()}
        for k, mine in table.items():
            a = conditional([c for j, t in table.items() if j != k for c in t], use)
            fitted[name, k] = a
            total[name] += loss(a, mine)
        a = conditional([c for t in table.values() for c in t], use)
        fitted[name, ""] = a
        print(f"{name}: minus log likelihood {total[name]:.2f}, " + ", ".join(f"{n} {v:.3f}" for n, v in zip(FORMATION, a, strict=True)))
    best = min(total, key=total.get)
    known = [known_shares(v) for v in data.values()]
    print("record:", dict(zip(BANDS, np.mean(known, 0).round(3).tolist(), strict=False)))
    for name in CANDIDATES:
        rng = np.random.default_rng(24)
        mean, austria = [], None
        for k, mine in data.items():
            lead = float(np.mean([x for j in data if j != k for x in heads(data[j])]))
            runs = np.array([closed(name, mine, fitted[name, k], lead, place, rng) for _ in range(DRAWS)])
            mean.append(runs.mean(0))
            if k == "AUT":
                austria = runs[:, 3]
        m = dict(zip(BANDS, np.mean(mean, 0), strict=False))
        fine = all(abs(m[s] - centre) <= width for s, (centre, width) in BANDS.items())
        low, high = np.quantile(austria, [0.05, 0.95])
        known = np.mean([{0, 1} <= e["camps"] for e in data["AUT"] if e["camps"]])
        ok = low <= known <= high
        print(f"{name}{' (choice)' if name == best else ''}: K10 (a) {'PASSED' if fine else 'FAILED'} " + ", ".join(f"{s} {v:.3f}" for s, v in m.items()) + f"; (b) {'PASSED' if ok else 'FAILED'} soc and chr {austria.mean():.3f}, {low:.2f} to {high:.2f}, record {known:.3f}")
    print("chance that the largest camp leads", round(float(np.mean([x for v in data.values() for x in heads(v)])), 3))


def main() -> None:
    data, places = read()
    early(data)
    coalitions(data, places)


if __name__ == "__main__":
    main()
