"""Record of elections of a country for the voter model of the game (docs/modules/politics-voters.md), from the raw folder `data/politics`.

Writes `regions/<region>/politics/`:
elections.csv    every National Council (level `nation`) and state election: turnout and the share of each camp, percent of valid votes
nation_state.csv the National Council elections since 2013 by state: turnout, valid votes and the shares of the camps
president.csv    candidates of the elections of the Federal President by round
settlement.csv   shares of the camps by state and size of the municipality at the last National Council election
drivers.csv      growth, unemployment, inflation and asylum applications by year
tide.csv         mean share of the party families in Western Europe without the country itself, by half-year

A camp holds a party and its predecessors and offshoots (`CAMPS`). `split` is the part of the third camp that stood on a list of its own.

Usage: uv run --project pipeline --with openpyxl python -I pipeline/politics_tables.py austria [--raw DIR]
"""

import argparse
import csv
import datetime
import json
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
CAMPS = ["soc", "chr", "nat", "eco", "lib", "com", "other"]
MEMBERS = {
    "soc": "SPÖ",
    "chr": "ÖVP ÖVPab2017",
    "nat": "FPÖ WdU WDU FW FPK BZÖ FPS HC",
    "eco": "GRÜNE GAL GA GAT GABL DGÖ VGÖ ALW AL/VGÖ GAV DGV PILZ JETZT",
    "lib": "LIF NEOS",
    "com": "KPÖ KLS VO LPK LINKS",
}
CAMP = {p: c for c, names in MEMBERS.items() for p in names.split()}
STATES = {
    "Burgenland": "AT-1",
    "Kärnten": "AT-2",
    "Niederösterreich": "AT-3",
    "Oberösterreich": "AT-4",
    "Salzburg": "AT-5",
    "Steiermark": "AT-6",
    "Tirol": "AT-7",
    "Vorarlberg": "AT-8",
    "Wien": "AT-9",
}
MONTHS = ["Jänner", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]
FAMILIES = {"soc": "soc", "con": "chr", "chr": "chr", "right": "nat", "eco": "eco", "lib": "lib", "com": "com"}
WEST = ["BEL", "DNK", "FIN", "FRA", "DEU", "GRC", "IRL", "ITA", "LUX", "NLD", "NOR", "PRT", "ESP", "SWE", "CHE", "GBR", "ISL"]
RESULT_2016 = [  # bmi.gv.at, Bundespraesidentenwahl 2016: first round of 24 April, repeated second round of 4 December
    ("Norbert Hofer", "FPÖ", 1499971, 2124661),
    ("Alexander Van der Bellen", "Parteilos (Die Grünen)", 913218, 2472892),
    ("Irmgard Griss", "Parteilos", 810641, 0),
    ("Rudolf Hundstorfer", "SPÖ", 482790, 0),
    ("Andreas Khol", "ÖVP", 475767, 0),
    ("Richard Lugner", "Parteilos", 96783, 0),
]
BACKING = {  # camp behind a candidate, by a part of the name of the party
    "Sozial": "soc",
    "SPÖ": "soc",
    "Volkspartei": "chr",
    "ÖVP": "chr",
    "Freiheitliche": "nat",
    "FPÖ": "nat",
    "VdU": "nat",
    "Nationaldemokratische": "nat",
    "Grün": "eco",
    "Liberales": "lib",
    "Kommunistische": "com",
}
SIZES = [("small", 0), ("medium", 3000), ("large", 20000)]  # voters entitled in the municipality


def day(text: str, year: int | None = None) -> str:
    """ISO date of the first German date in a text; elections fall on Sundays, anything else stops the run."""
    m = re.search(r"(\d{{1,2}})\.(?:&nbsp;|\s)*(?:\[\[)?({}|Januar)".format("|".join(MONTHS)), text)
    if year is None:
        year = int(re.search(r"(?:{})\s+(\d{{4}})".format("|".join(MONTHS)), text)[1])
    found = datetime.date(year, 1 if m[2] == "Januar" else MONTHS.index(m[2]) + 1, int(m[1]))
    if found.weekday() != 6 and found != datetime.date(1966, 3, 1):
        raise SystemExit(f"{found} is no Sunday")
    return found.isoformat()


def number(text: str) -> float:
    """A German number; a dash is zero."""
    digits = re.sub(r"[^\d,]", "", text).replace(",", ".")
    return float(digits) if digits else 0.0


def camps(shares: dict[str, float]) -> dict[str, float]:
    """Shares of the camps, scaled to 100, from the shares or votes of the lists; unknown lists are `other`."""
    out = dict.fromkeys(CAMPS, 0.0)
    for p, v in shares.items():
        out[CAMP.get(p, "other")] += v
    total = sum(out.values())
    return {c: 100 * v / total for c, v in out.items()}


def diagram(text: str) -> dict[str, float]:
    """Shares of the lists in the first election diagram of a page."""
    text = re.sub(r"<ref.*?(</ref>|/>)", "", text, flags=re.DOTALL)
    start = text.find("{{Wahldiagramm")
    if start < 0:
        return {}
    depth, i = 0, start
    while i < len(text):
        two = text[i : i + 2]
        if two in ("{{", "}}"):
            depth += 1 if two == "{{" else -1
            i += 2
            if depth == 0:
                break
        else:
            i += 1
    body = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", text[start:i])
    values = dict(re.findall(r"\|\s*ERGEBNIS(?:NEU)?(\d+)\s*=\s*([\d.,]+)", body))
    return {
        p.strip(): float(values[k].replace(",", ".")) for k, p in re.findall(r"\|\s*PARTEI(\d+)\s*=\s*([^|\n}]*)", body) if k in values
    }


def turnout(text: str) -> float | None:
    """Turnout in percent of a page of a state election."""
    text = re.sub(r"<ref.*?(</ref>|/>)", "", text, flags=re.DOTALL)
    for pattern in (r"TITEL2\s*=\s*W[^\n|]*?(\d\d[.,]\d+)", r"\|\s*'*(?:\[\[)?Wahlbeteiligung.*?(\d\d,\d+)", r"Wahlbeteiligung.{0,160}?(\d\d,\d+)"):
        m = re.search(pattern, text, flags=re.DOTALL)
        if m:
            return number(m[1].replace(".", ","))
    counts = [re.search(rf"\|\s*{name}[^|]*\|(?:[^|\n]*\|)?\s*'*([\d.]{{5,}})", text) for name in ("Wahlberechtigte", "Abgegebene Stimmen")]
    if all(counts):
        return 100 * number(counts[1][1]) / number(counts[0][1])
    return None


def state_elections(pages: dict[str, str], tables: str) -> list[dict]:
    """All state elections since 1945; the page of the overview fills an election without a diagram."""
    out = []
    for title, text in sorted(pages.items()):
        m = re.match(r"(?:Landtagswahl|Landtags- und Gemeinderatswahl) (?:im|in|in der) (\w+) (\d{4})$", title)
        if not m or not 1945 <= int(m[2]) <= 2026:
            continue
        shares = diagram(text) or overview(tables, m[1], m[2])
        out.append({"date": day(text, int(m[2])), "area": STATES[m[1]], "turnout": turnout(text), "lists": shares})
    return out


def overview(text: str, state: str, year: str) -> dict[str, float]:
    """Shares of one election in the overview table of all state elections."""
    part = text[text.find(f"=== Landtag {'im' if state == 'Burgenland' else 'in der' if state == 'Steiermark' else 'in'} {state} ===") :]
    table = part[part.find("{|") : part.find("\n|}")]
    head = [re.sub(r".*[|\[]", "", re.sub(r"\]\].*", "", h)).strip() for h in re.findall(r"^!(.*)$", table, flags=re.MULTILINE)][1:]
    row = next(r for r in table.split("\n|-") if f"{year}|{year}]]" in r)
    cells = [re.sub(r"\{\{.*?\}\}", "", c) for c in re.findall(r"^\|(.*)$", row, flags=re.MULTILINE)][1:]
    values = [number(c.split("|")[-1]) for c in cells]
    return {h: v for h, v in zip(head, values, strict=False) if v}


def nation_old(folder: pathlib.Path) -> list[dict]:
    """National Council elections 1945 to 2008 of the brochure of the ministry (votes)."""
    text = subprocess.run(["pdftotext", "-layout", folder / "h08_aut.pdf", "-"], capture_output=True, text=True, check=True).stdout
    small = {"1983": 93798 + 65816, "1990": 92277}  # green lists that the brochure counts with the others
    liberal = {"1994": 276580, "1995": 267026, "1999": 168612, "2002": 48083, "2006": 0, "2008": 102249}
    out = []
    for line in text.splitlines():
        m = re.match(r"\s*(\d{1,2}\. \w+ \d{4})\s*(?:2\)|1\))?\s+(\d.*)", re.sub(r"(19\d\d)([12]\))", r"\1 ", line))
        if not m:
            continue
        v = [number(x) for x in m[2].split()]
        if len(v) != 11:
            raise SystemExit(f"unexpected row: {line}")
        date = day(m[1])
        if date == "1966-03-01":  # misprint of the brochure for 1 March 1970
            date = "1970-03-01"
        year = date[:4]
        votes = dict(zip(["SPÖ", "ÖVP", "FPÖ", "GRÜNE", "BZÖ", "KPÖ", "Sonst."], v[4:], strict=True))
        votes["VGÖ"], votes["LIF"] = small.get(year, 0), liberal.get(year, 0)
        votes["Sonst."] -= votes["VGÖ"] + votes["LIF"]
        if abs(sum(votes.values()) - v[3]) > 5 or votes["Sonst."] < 0:
            raise SystemExit(f"votes of {year} do not add up")
        out.append({"date": date, "area": "AT", "turnout": 100 * v[1] / v[0], "lists": votes})
    return out


def nation_new(folder: pathlib.Path) -> tuple[list[dict], list[dict]]:
    """National Council elections since 2013: the nation and states, and the municipalities of the last one."""
    import openpyxl

    rows, towns = [], []
    for y, date in (("13", "2013-09-29"), ("17", "2017-10-15"), ("19", "2019-09-29"), ("24", "2024-09-29")):
        sheet = list(openpyxl.load_workbook(folder / f"nr{y}.xlsx", read_only=True).worksheets[0].iter_rows(values_only=True))
        first = 7 if y == "13" else 6
        for r in sheet:
            code = str(r[0])
            if not re.fullmatch(r"G\d{5}", code):
                continue
            votes = {sheet[0][k]: r[k] or 0 for k in range(first, len(sheet[0]), 2) if sheet[0][k]}
            valid = sum(votes.values())
            cast, invalid = (r[4], r[5]) if y == "13" else (r[3], r[4])
            row = {"date": date, "code": code, "eligible": r[2] or 0, "cast": cast, "valid": valid, "lists": votes}
            if code.endswith("0000"):
                if cast - invalid != valid:
                    raise SystemExit(f"votes of {code} in {date} do not add up")
                row["turnout"] = 100 * cast / r[2]
                row["area"] = "AT" if code == "G00000" else f"AT-{code[1]}"
                rows.append(row)
            elif y == "24" and valid and not code.endswith("99"):
                towns.append(row)
    return rows, towns


def settlement(towns: list[dict]) -> list[dict]:
    """Votes of the municipalities by state and size."""
    groups: dict = {}
    for t in towns:
        # The capital is one municipality; the ministry lists its districts.
        size = "large" if t["code"][1] == "9" else [n for n, least in SIZES if t["eligible"] >= least][-1]
        g = groups.setdefault((f"AT-{t['code'][1]}", size), {"valid": 0, "lists": {}})
        g["valid"] += t["valid"]
        for p, v in t["lists"].items():
            g["lists"][p] = g["lists"].get(p, 0) + v
    return [{"area": a, "size": s, "valid": g["valid"], **camps(g["lists"])} for (a, s), g in sorted(groups.items())]


def candidates(text: str) -> list[tuple[str, str, int, int]]:
    """Name, party, votes of the first and of the second round in the result template of a page."""
    text = re.sub(r"<ref.*?(</ref>|/>)", "", text, flags=re.DOTALL)
    start = text.find("{{Wahl Kandidaten")
    body = text[start:].split("\n}}")[0]
    body = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", re.sub(r"<[^>]*>", "", body))
    cells = [c.strip() for c in body.split("|")[1:]]
    second = {int(m[1]): int(m[2]) for c in cells if (m := re.match(r"z(\d)\s*=\s*(\d+)", c))}
    plain = [c for c in cells if "=" not in c and c]
    if len(plain) < 6:
        return RESULT_2016
    out = []
    for k in range(0, len(plain) - 2, 3):
        if re.fullmatch(r"\d+", plain[k + 2]):
            out.append((plain[k], plain[k + 1], int(plain[k + 2]), 0))
    # The second round names the candidates by rank, in the order of the list.
    ranked = [(n, p, v, second.get(i + 1, 0)) for i, (n, p, v, _) in enumerate(out)]
    return ranked


def series(path: pathlib.Path, **keys: str) -> dict[int, float]:
    """One yearly series of a Eurostat JSON-stat file."""
    d = json.loads(path.read_text())
    at = 0
    for name, size in zip(d["id"], d["size"], strict=True):
        index = d["dimension"][name]["category"]["index"]
        at = at * size + (index[keys[name]] if name in keys else 0)
    years = d["dimension"]["time"]["category"]["index"]
    return {int(y): d["value"][str(at + i)] for y, i in years.items() if str(at + i) in d["value"]}


def ameco(path: pathlib.Path, code: str) -> dict[int, float]:
    """One yearly series of the AMECO text files."""
    rows = [r.split(";") for r in path.read_text(encoding="latin-1").splitlines()]
    row = next(r for r in rows if r[0] == code)
    return {int(y): float(v) for y, v in zip(rows[0][5:], row[5:], strict=False) if y.strip().isdigit() and re.match(r"\s*-?[\d.]+\s*$", v)}


def tide(path: pathlib.Path) -> list[dict]:
    """Mean share of each family over the countries, each at its last election before the date."""
    seen: dict = {}
    with path.open() as f:
        for r in csv.DictReader(f):
            if r["election_type"] != "parliament" or r["country_name_short"] not in WEST or not r["vote_share"]:
                continue
            seen.setdefault((r["country_name_short"], r["election_date"]), {}).setdefault(r["party_id"], float(r["vote_share"]))
    family = {}
    with (path.parent / "view_party.csv").open() as f:
        for r in csv.DictReader(f):
            family[r["party_id"]] = FAMILIES.get(r["family_name_short"])
    rows = []
    for half in range(2 * 1949, 2 * 2023 + 2):
        date = f"{half // 2}-{'01' if half % 2 == 0 else '07'}-01"
        total, n = dict.fromkeys(CAMPS[:6], 0.0), 0
        for country in WEST:
            dates = [d for c, d in seen if c == country and "1945" < d < date]
            if not dates:
                continue
            n += 1
            for p, v in seen[country, max(dates)].items():
                if family.get(p):
                    total[family[p]] += v
        rows.append({"date": date, "countries": n, **{c: v / n for c, v in total.items()}})
    return rows


def write(path: pathlib.Path, rows: list[dict]) -> None:
    """A table with fixed columns, two decimals."""
    path.parent.mkdir(exist_ok=True)
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: "" if v is None else f"{v:.2f}" if isinstance(v, float) else v for k, v in r.items()})


def row(e: dict) -> dict:
    """A line of the table of elections."""
    share = camps(e["lists"])
    split = 100 * sum(v for p, v in e["lists"].items() if p in ("BZÖ", "HC")) / sum(e["lists"].values())
    return {"date": e["date"], "area": e["area"], "turnout": e["turnout"], **share, "split": split}


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("region")
    a.add_argument("--raw", type=pathlib.Path, default=ROOT / "data/politics")
    o = a.parse_args()
    out = ROOT / "regions" / o.region / "politics"

    pages = json.loads((o.raw / "wiki/states.json").read_text())
    states = state_elections(pages, (o.raw / "wiki/ltw.txt").read_text())
    new, towns = nation_new(o.raw / "bmi")
    nation = nation_old(o.raw / "bmi") + [r for r in new if r["area"] == "AT"]
    write(out / "elections.csv", [row(e) for e in sorted(nation + states, key=lambda e: (e["date"], e["area"]))])
    write(
        out / "nation_state.csv",
        [{"date": r["date"], "area": r["area"], "turnout": r["turnout"], "valid": r["valid"], **camps(r["lists"])} for r in new if r["area"] != "AT"],
    )
    write(out / "settlement.csv", settlement(towns))

    rows = []
    for y in (1951, 1957, 1963, 1965, 1971, 1974, 1980, 1986, 1992, 1998, 2004, 2010, 2016, 2022):
        for name, party, first, second in candidates((o.raw / f"wiki/bp{y}.txt").read_text()):
            camp = next((c for k, c in BACKING.items() if k in party), "other")
            rows.append({"year": y, "candidate": name, "backing": party, "camp": camp, "first": first, "second": second})
    write(out / "president.csv", rows)

    with (ROOT / "regions" / o.region / "gdp.csv").open() as f:
        gdp = {int(r["year"]): float(r["gdp_meur_2020"]) for r in csv.DictReader(f) if int(r["year"]) <= 2025}
    unemployment = ameco(o.raw / "ameco/x1/AMECO1.TXT", "AUT.1.0.0.0.ZUTN")
    prices = ameco(o.raw / "ameco/x2/AMECO2.TXT", "AUT.3.0.0.0.ZCPIN")
    asylum = series(o.raw / "eurostat/asyold.json", geo="AT") | series(o.raw / "eurostat/asy2.json", geo="AT", applicant="TOTAL")
    rows = []
    for y in range(1951, 2026):
        rows.append(
            {
                "year": y,
                "growth": 100 * (gdp[y] / gdp[y - 1] - 1),
                "unemployment": unemployment.get(y),
                "inflation": 100 * (prices[y] / prices[y - 1] - 1) if y - 1 in prices else None,
                "asylum": int(asylum[y]) if y in asylum else None,
            }
        )
    write(out / "drivers.csv", rows)
    write(out / "tide.csv", tide(o.raw / "parlgov/view_election.csv"))


if __name__ == "__main__":
    main()
