"""Parliamentary elections of 36 democracies and of Austria for the second round of the voter model
(docs/modules/politics-voters.md, section 12), from the raw folder `data/politics`.

Writes into `data/politics/panel` (nothing of it is shipped):
issues.csv   share of people who name immigration or the environment as one of the two most important issues of their country, by wave
             of the Standard Eurobarometer
choice.csv   one row for each election of the countries on which the model is chosen: shares of the camps, parts of the camps in
             government, economy, issues, families abroad
holdout.csv  the same for the countries of the test. No result of them is printed.
austria.csv  all National Council elections of Austria, spent
test.csv     only with --release: all elections of the 37 countries from the CC0 release of ParlGov, for the test of the third round
             (section 15). The program prints how many are later than 2023-11-04, and no result.

The file of ParlGov is a development copy of 2023-11-04 (provisional until the CC0 release can be downloaded). The folder of a release
holds its views of elections, cabinets and parties as view_election.csv and so on, as .tab of Dataverse, as sheets of one .xlsx, or as
tables of one .db. --more names a folder with further rows in the same columns (election.csv, cabinet.csv, party.csv): the elections after
the release that were collected from the national authorities (pipeline/politics_test, section 15.5).

Usage: uv run --no-project --with openpyxl --with xlrd python -I pipeline/politics_panel.py [--raw DIR] [--release DIR [--more DIR]]
"""

import argparse
import csv
import io
import json
import pathlib
import re
import sqlite3
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "pipeline"))

from politics_tables import CAMPS, FAMILIES, ameco

WEST = ["DNK", "FIN", "NOR", "ISL", "DEU", "CHE", "FRA", "ITA", "IRL", "GBR", "LUX", "ESP", "PRT", "GRC"]
CHOICE = [*WEST, "AUS", "JPN", "MLT", "BGR", "CZE", "EST", "SVN"]
HOLDOUT = {
    "A": ["CAN", "NZL", "ISR", "TUR", "CYP", "HRV", "HUN", "LVA", "LTU", "POL", "ROU", "SVK"],
    "B": ["BEL", "NLD", "SWE"],
}
LAST_AUSTRIAN = "2012-12-31"
COPY = "2023-11-04"  # the end of the copy on which the models were chosen
SIX = CAMPS[:6]
EUROBAROMETER = {  # column of the volumes
    "BEL": "BE", "BGR": "BG", "CZE": "CZ", "DNK": "DK", "DEU": "DE", "EST": "EE", "IRL": "IE", "GRC": "EL", "ESP": "ES", "FRA": "FR",
    "ITA": "IT", "CYP": "CY", "LVA": "LV", "LTU": "LT", "LUX": "LU", "HUN": "HU", "MLT": "MT", "NLD": "NL", "AUT": "AT", "POL": "PL",
    "PRT": "PT", "ROU": "RO", "SVN": "SI", "SVK": "SK", "FIN": "FI", "SWE": "SE", "GBR": "UK", "HRV": "HR", "TUR": "TR",
}  # fmt: skip
WAVES = {  # year and month of the end of the field work
    63: "2005-06", 64: "2005-11", 65: "2006-05", 66: "2006-10", 67: "2007-05", 68: "2007-10", 69: "2008-05", 70: "2008-11", 71: "2009-07",
    72: "2009-11", 73: "2010-05", 74: "2010-11", 75: "2011-05", 76: "2011-11", 77: "2012-05", 78: "2012-11", 79: "2013-05", 80: "2013-11",
    81: "2014-06", 82: "2014-11", 83: "2015-05", 84: "2015-11", 85: "2016-05", 86: "2016-11", 87: "2017-05", 88: "2017-11", 89: "2018-03",
    90: "2018-11", 91: "2019-07", 92: "2019-11", 93: "2020-08", 94: "2021-03", 95: "2021-07", 96: "2022-02", 97: "2022-07", 98: "2023-02",
    99: "2023-06", 100: "2023-11", 101: "2024-05", 102: "2024-11", 103: "2025-04", 104: "2025-11", 105: "2026-04", 106: "2026-11",
}  # fmt: skip


def sheets(path: pathlib.Path):
    """Name and rows of every sheet of a volume, packed or not."""
    import openpyxl
    import xlrd

    if path.suffix == ".zip":
        z = zipfile.ZipFile(path)
        books = [z.read(n) for n in sorted(z.namelist()) if n.lower().endswith((".xls", ".xlsx"))]
    else:
        books = [path.read_bytes()]
    for b in books:
        if b[:2] == b"PK":
            for s in openpyxl.load_workbook(io.BytesIO(b), read_only=True).worksheets:
                yield s.title, [list(r) for r in s.iter_rows(values_only=True)]
        else:
            w = xlrd.open_workbook(file_contents=b)
            for s in w.sheets():
                yield s.name, [s.row_values(i) for i in range(s.nrows)]


def issue(rows: list[list], pattern: str, columns: dict[int, str]) -> dict[str, float]:
    """Shares of the answer whose English label fits."""
    for i, r in enumerate(rows):
        label = next((c for c in r[:3] if isinstance(c, str) and re.search(pattern, c.strip().split("\n")[-1])), None)
        if label is None:
            continue
        for row in rows[i : i + 2]:
            found = {k: row[j] for j, k in columns.items() if j < len(row) and isinstance(row[j], float) and 0 <= row[j] <= 1}
            if len(found) > 20:
                return found
    return {}


def issues(folder: pathlib.Path) -> list[dict]:
    """The first table of each wave on the two most important issues of the country, with the columns of the countries."""
    out = []
    for wave, date in WAVES.items():
        rows = None
        for path in sorted((folder / f"eb{wave}").glob("*")):
            for _, r in sheets(path):
                head = " ".join(str(c) for x in r[:9] for c in x if c).replace("\n", " ")
                if not re.search(r"(?i)two most important issues facing \(?OUR", head):
                    continue
                line = next((x for x in r[:14] if "BE" in [str(c).strip() for c in x]), None)
                if line is None:
                    continue
                names = {str(c).strip(): j for j, c in enumerate(line) if c}
                columns = {names[v]: k for k, v in EUROBAROMETER.items() if v in names}
                a, b = issue(r, r"(?i)^immigration", columns), issue(r, r"(?i)environment", columns)
                if a:
                    rows = [
                        {"date": date, "country": k, "immigration": 100 * v, "environment": 100 * b[k] if k in b else None}
                        for k, v in a.items()
                    ]
                    break
            if rows:
                break
        print(f"Eurobarometer {wave}: {len(rows or [])} countries")
        out += rows or []
    return out


def write(path: pathlib.Path, rows: list[dict]) -> None:
    path.parent.mkdir(exist_ok=True)
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: "" if v is None else f"{v:.4f}" if isinstance(v, float) else v for k, v in r.items()})


def text(value) -> str:
    """A cell of a release as the csv of the copy writes it."""
    if value is None or value == "NA":
        return ""
    if isinstance(value, bool):
        return str(int(value))
    t = str(value)
    if re.fullmatch(r"\d{4}-\d\d-\d\d 00:00:00", t):
        return t[:10]
    return t[:-2] if re.fullmatch(r"-?\d+\.0", t) else t


def view(folder: pathlib.Path, name: str) -> list[dict]:
    """The view `name` (election, cabinet, party) of a folder of ParlGov in any of its formats."""
    for path in sorted(folder.rglob("*")):
        if path.stem in (f"view_{name}", name) and path.suffix in (".csv", ".tab", ".tsv"):
            with path.open(encoding="utf-8-sig") as f:
                rows = csv.DictReader(f, delimiter="," if path.suffix == ".csv" else "\t")
                return [{k: text(v) for k, v in r.items()} for r in rows]
    for path in sorted(folder.rglob("*")):
        if path.suffix in (".db", ".sqlite"):
            with sqlite3.connect(f"file:{path}?mode=ro", uri=True) as db:
                cursor = db.execute(f"SELECT * FROM view_{name}")
                head = [c[0] for c in cursor.description]
                return [dict(zip(head, map(text, r), strict=True)) for r in cursor]
        if path.suffix == ".xlsx":
            for title, rows in sheets(path):
                if title in (f"view_{name}", name):
                    head = [str(c) for c in rows[0]]
                    return [dict(zip(head, map(text, r), strict=True)) for r in rows[1:]]
    raise SystemExit(f"{folder}: no view of ParlGov named {name}")


class World:
    """Everything that the rows of the elections need."""

    def __init__(self, raw: pathlib.Path, parlgov: pathlib.Path | None = None, more: pathlib.Path | None = None) -> None:
        self.raw = raw
        folders = [parlgov or raw / "parlgov", *([more] if more else [])]
        views = {name: [r for f in folders for r in view(f, name)] for name in ("party", "election", "cabinet")}
        self.family = {r["party_id"]: FAMILIES.get(r["family_name_short"]) for r in views["party"]}
        self.lists: dict = {}
        self.seats: dict = {}
        for r in views["election"]:
            if r["election_type"] == "parliament" and r["vote_share"] and r["election_date"] > "1945":
                e = self.lists.setdefault(r["country_name_short"], {}).setdefault(r["election_date"], {})
                e.setdefault(r["party_id"], float(r["vote_share"]))
                s = self.seats.setdefault((r["country_name_short"], r["election_date"]), {})
                s.setdefault(r["party_id"], float(r["seats"] or 0))
        self.cabinets: dict = {}
        for r in views["cabinet"]:
            c = self.cabinets.setdefault(r["country_name_short"], {}).setdefault((r["start_date"], r["cabinet_id"]), [r["caretaker"], []])
            if r["cabinet_party"] == "1":
                c[1].append((r["party_id"], r["prime_minister"] == "1", float(r["seats"] or 0)))
        self.issues: dict = {}
        for r in self.read("panel/issues.csv"):
            self.issues.setdefault(r["country"], []).append(r)
        self.asylum = self.applications()

    def read(self, name: str) -> list[dict]:
        with (self.raw / name).open() as f:
            return list(csv.DictReader(f))

    def applications(self) -> dict:
        """Asylum applications by the column of the Eurobarometer (the codes of Eurostat are the same) and year."""
        out: dict = {}
        for name in ("asyold_all", "asy_all"):
            d = json.loads((self.raw / f"eurostat/{name}.json").read_text())
            geo, time = (d["dimension"][k]["category"]["index"] for k in ("geo", "time"))
            for g, i in geo.items():
                for y, j in time.items():
                    v = d["value"].get(str(i * len(time) + j))
                    if v:
                        out.setdefault(g, {})[int(y)] = v
        return out

    def elections(self, country: str) -> list[tuple[str, dict]]:
        """Elections whose lists have at least 80 percent of the votes."""
        return sorted((d, e) for d, e in self.lists[country].items() if sum(e.values()) >= 80)

    def camps(self, lists: dict) -> dict:
        out = dict.fromkeys(CAMPS, 0.0)
        for p, v in lists.items():
            out[self.family.get(p) or "other"] += v
        out["other"] += max(100 - sum(out.values()), 0)
        total = sum(out.values())
        return {c: 100 * v / total for c, v in out.items()}

    def tide(self, country: str, date: str) -> dict:
        """Mean share of the families over the Western countries of the choice set, each at its last election before the date."""
        rows = []
        for c in WEST:
            past = [e for d, e in self.elections(c) if d < date]
            if c != country and past:
                rows.append(self.camps(past[-1]))
        return {f"tide_{k}": sum(r[k] for r in rows) / max(len(rows), 1) for k in SIX}

    def government(self, country: str, before: str | None, date: str) -> list[tuple[str, bool, float]]:
        """Parties of the last cabinet of the term that was no caretaker, else of the last such cabinet."""
        past = [(k[0], v) for k, v in sorted(self.cabinets.get(country, {}).items()) if k[0] < date and v[0] == "0" and v[1]]
        term = [x for x in past if before is None or x[0] >= before]
        return (term or past or [("", ["", []])])[-1][1][1]

    def issue(self, country: str, date: str, name: str) -> float | None:
        """Last wave before the election, at most a year and a half old."""
        rows = [r for r in self.issues.get(country, []) if r["date"] < date[:7] and r[name]]
        if not rows:
            return None
        age = int(date[:4]) - int(rows[-1]["date"][:4]) + (int(date[5:7]) - int(rows[-1]["date"][5:7])) / 12
        return float(rows[-1][name]) if age <= 1.5 else None

    def economy(self, country: str) -> dict:
        """Series by year: growth, unemployment, inflation."""
        code = {"ROU": "ROM"}.get(country, country)
        out = {}
        for name, (part, key) in {
            "gdp": ("ameco/x6/AMECO6.TXT", "1.1.0.0.OVGD"),
            "unemployment": ("ameco/x1/AMECO1.TXT", "1.0.0.0.ZUTN"),
            "prices": ("ameco/x2/AMECO2.TXT", "3.0.0.0.ZCPIN"),
        }.items():
            s: dict = {}
            for c in ("D_W", "DEU") if country == "DEU" else (code,):
                try:
                    s |= ameco(self.raw / part, f"{c}.{key}")
                except StopIteration:
                    pass
            out[name] = s
        growth = lambda s: {y: 100 * (v / s[y - 1] - 1) for y, v in s.items() if s.get(y - 1)}
        g = growth(out["gdp"])
        if country == "DEU":  # The level of the whole country does not continue that of the West.
            g.pop(1991, None)
        return {"growth": g, "unemployment": out["unemployment"], "inflation": growth(out["prices"])}


def yearly(series: dict, date: str) -> float | None:
    """Mean of the twelve months before the date of a yearly series."""
    y, w = int(date[:4]), int(date[5:7]) / 12
    return w * series[y] + (1 - w) * series[y - 1] if y in series and y - 1 in series else None


def test_set(raw: pathlib.Path, release: pathlib.Path, more: pathlib.Path | None = None) -> None:
    """All elections of the 37 countries by the release; the earlier ones give the past of the later ones."""
    w = World(raw, release, more)
    countries = [*CHOICE, *HOLDOUT["A"], *HOLDOUT["B"], "AUT"]
    table = [r for c in countries for r in rows(w, c, "test", "2100")]
    write(raw / "panel/test.csv", table)
    late = [r["country"] for r in table if r["date"] > COPY]
    print(f"test: {len(table)} elections, {len(late)} after {COPY}, of {len(set(late))} countries: {' '.join(late)}")


def rows(w: World, country: str, group: str, last: str = LAST_AUSTRIAN) -> list[dict]:
    economy, out = w.economy(country), []
    all_ = w.elections(country)
    if country == "AUT":
        with (ROOT / "regions/austria/politics/elections.csv").open() as f:
            own = [(r["date"], r) for r in csv.DictReader(f) if r["area"] == "AT" and r["date"] <= last]
        with (ROOT / "regions/austria/politics/governments.csv").open() as f:
            governments = [r for r in csv.DictReader(f) if r["area"] == "AT"]
        with (ROOT / "regions/austria/politics/drivers.csv").open() as f:
            economy["growth"] = {int(r["year"]): float(r["growth"]) for r in csv.DictReader(f)}
        all_ = own
    for k, (date, e) in enumerate(all_):
        head, partner = dict.fromkeys(CAMPS, 0.0), dict.fromkeys(CAMPS, 0.0)
        if country == "AUT":
            shares = {c: float(e[c]) for c in CAMPS}
            g = [r for r in governments if r["from"] < date]
            if g:
                head[g[-1]["head"]] = 1.0
                for c in g[-1]["partners"].split():
                    partner[c] = 1.0
        else:
            shares = w.camps(e)
            if k:
                before, old_lists = all_[k - 1]
                old = w.camps(old_lists)
                seats = w.seats[country, before]
                for p, first, mine in w.government(country, before, date):
                    camp = w.family.get(p) or "other"
                    if p not in old_lists:
                        # A member of an alliance that has the votes: its part of the seats of the camp.
                        all_seats = sum(s for q, s in seats.items() if (w.family.get(q) or "other") == camp)
                        (head if first else partner)[camp] += mine / all_seats if all_seats else 0.0
                    elif old[camp] > 0:
                        (head if first else partner)[camp] += old_lists[p] / (old[camp] * max(sum(old_lists.values()), 100) / 100)
        growth = yearly(economy["growth"], date)
        usual = [economy["growth"].get(int(date[:4]) - n) for n in range(1, 6)]
        u, before_u = yearly(economy["unemployment"], date), yearly(economy["unemployment"], f"{int(date[:4]) - 1}{date[4:]}")
        applications = w.asylum.get(EUROBAROMETER.get(country, ""), {})
        out.append(
            {
                "group": group,
                "country": country,
                "date": date,
                **shares,
                **{f"head_{c}": min(v, 1.0) for c, v in head.items()},
                **{f"partner_{c}": min(v, 1.0) for c, v in partner.items()},
                "growth": growth - sum(usual) / 5 if growth is not None and None not in usual else None,
                "unemployment": u - before_u if u is not None and before_u is not None else None,
                "inflation": yearly(economy["inflation"], date),
                **w.tide(country, date),
                "immigration": w.issue(country, date, "immigration"),
                "environment": w.issue(country, date, "environment"),
                "asylum": yearly(applications, date),
            }
        )
    return out


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--raw", type=pathlib.Path, default=ROOT / "data/politics")
    a.add_argument("--release", type=pathlib.Path, help="folder of the ParlGov release; writes test.csv only")
    a.add_argument("--more", type=pathlib.Path, help="with --release: folder with the elections after the release")
    o = a.parse_args()
    if o.release:
        test_set(o.raw, o.release, o.more)
        return
    out = o.raw / "panel"
    if not (out / "issues.csv").exists():
        write(out / "issues.csv", issues(o.raw / "eurobarometer"))
    w = World(o.raw)
    choice = [r for c in [*CHOICE, "AUT"] for r in rows(w, c, "choice")]
    holdout = [r for g, countries in HOLDOUT.items() for c in countries for r in rows(w, c, g)]
    write(out / "choice.csv", choice)
    write(out / "holdout.csv", holdout)
    write(out / "austria.csv", rows(w, "AUT", "austria", "2030"))
    for name, table in (("choice", choice), ("holdout", holdout)):
        print(f"{name}: {len(table)} elections of {len({r['country'] for r in table})} countries")
        for k in ("growth", "unemployment", "inflation", "immigration", "environment", "asylum"):
            print(f"  {k}: {sum(r[k] is not None for r in table)}")
        # A government is known when some camp holds a part of it.
        print(f"  government: {sum(any(r[f'{x}_{c}'] for x in ('head', 'partner') for c in CAMPS) for r in table)}")


if __name__ == "__main__":
    main()
