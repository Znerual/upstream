"""Table of real politicians for the elections of the game (docs/modules/politics-voters.md, sections 14 and 17).

Reads the raw folder `data/politics/persons` (party leaders: the timelines of the German Wikipedia, years; NEOS, chancellors and
presidents: Wikidata, dates) and writes `regions/austria/politics/persons.csv`. Dates of birth and death come from Wikidata. Only names,
roles and dates are taken: facts, no text.

Usage: uv run --no-project python -I pipeline/politics_persons.py [--raw DIR]
"""

import argparse
import csv
import json
import pathlib
import re
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
TIMELINES = {"soc": ("z_spoe.txt", "SPÖ"), "chr": ("z_oevp.txt", "ÖVP"), "nat": ("z_fpoe.txt", "FPÖ"), "eco": ("z_gr.txt", "GRÜNE")}
# Rows that no timeline has: name, camp, from, to, source.
MORE = [
    ("Herbert Alois Kraus", "nat", "1949", "1952", "de.wikipedia.org, Herbert Alois Kraus (VdU)"),
    ("Max Stendebach", "nat", "1952", "1956", "de.wikipedia.org, Max Stendebach (VdU)"),
    ("Heide Schmidt", "lib", "1993", "2000", "Wikidata Q699381, P488 (LIF)"),
    ("Matthias Strolz", "lib", "2013", "2018", "Wikidata Q13564543, P488"),
    ("Beate Meinl-Reisinger", "lib", "2018", "", "Wikidata Q13564543, P488"),
    ("Johann Koplenig", "com", "1927", "1965", "de.wikipedia.org, Kommunistische Partei Österreichs"),
    ("Franz Muhri", "com", "1965", "1990", "de.wikipedia.org, Kommunistische Partei Österreichs"),
    ("Walter Baier (Politiker)", "com", "1994", "2006", "de.wikipedia.org, Kommunistische Partei Österreichs"),
    ("Mirko Messner", "com", "2012", "2021", "de.wikipedia.org, Kommunistische Partei Österreichs"),
    ("Günther Hopfgartner", "com", "2021", "2026", "de.wikipedia.org, Kommunistische Partei Österreichs"),
    ("Tobias Schweiger", "com", "2026", "", "de.wikipedia.org, Kommunistische Partei Österreichs"),
]
OFFICES = {"Federal Chancellor of Austria": "chancellor", "President of Austria": "president"}


def leaders(raw: pathlib.Path) -> list[dict]:
    out = []
    for camp, (name, short) in TIMELINES.items():
        for line in (raw / name).read_text().splitlines():
            m = re.search(r"from:\s*(\d{4})\S*\s+till:\s*(\w+)\S*\s.*text:\s*\[\[([^\]|]+)", line)
            if m and "egierung" not in m[3]:
                to = "" if m[2] == "end" else m[2][:4]
                source = f"de.wikipedia.org, Vorlage:Zeitleiste Bundesparteiobleute ({short})"
                out.append({"role": "leader", "camp": camp, "title": m[3], "from": m[1], "to": to, "source": source})
    out += [{"role": "leader", "camp": c, "title": n, "from": a, "to": b, "source": s} for n, c, a, b, s in MORE]
    return out


def lives(raw: pathlib.Path, titles: list[str]) -> dict:
    """Dates of birth and death by title of the German Wikipedia, kept in the raw folder."""
    path = raw / "lives.json"
    if not path.exists():
        urls = " ".join(f"<https://de.wikipedia.org/wiki/{urllib.parse.quote(t.replace(' ', '_'))}>" for t in titles)
        query = f"""SELECT ?a ?born ?died WHERE {{ VALUES ?a {{ {urls} }} ?a schema:about ?x.
            OPTIONAL {{ ?x wdt:P569 ?born }} OPTIONAL {{ ?x wdt:P570 ?died }} }}"""
        body = urllib.parse.urlencode({"query": query}).encode()
        head = {"Accept": "application/sparql-results+json", "User-Agent": "strategy-game-table-builder/1.0"}
        with urllib.request.urlopen(urllib.request.Request("https://query.wikidata.org/sparql", body, head)) as f:
            path.write_bytes(f.read())
    out: dict = {}
    for r in json.loads(path.read_text())["results"]["bindings"]:
        title = urllib.parse.unquote(r["a"]["value"].rsplit("/", 1)[1]).replace("_", " ")
        out.setdefault(title, {k: r[k]["value"][:4] if k in r else "" for k in ("born", "died")})
    return out


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--raw", type=pathlib.Path, default=ROOT / "data/politics/persons")
    raw = a.parse_args().raw
    rows = leaders(raw)
    known = lives(raw, [r["title"] for r in rows])
    for r in rows:
        r |= known.get(r["title"], {"born": "", "died": ""})
        r["name"] = re.sub(r" \(.*\)$", "", r.pop("title"))
    seen = set()
    with (raw / "office.csv").open() as f:
        for r in csv.DictReader(f):
            if r["from"] < "1945-12" or (key := (r["office"], r["from"])) in seen:
                continue
            seen.add(key)
            rows.append(
                {"role": OFFICES[r["office"]], "camp": "", "name": r["name"], "from": r["from"][:10], "to": r["to"][:10]}
                | {"born": r["born"][:4], "died": r["died"][:4], "source": f"Wikidata, P39 {r['office']}"}
            )
    # Missing in the answer of Wikidata.
    timeline = "de.wikipedia.org, Sozialdemokratische Partei Österreichs, SPÖ-Bundeskanzler"
    rows.append(
        {"role": "chancellor", "camp": "", "name": "Fred Sinowatz", "from": "1983-05-24", "to": "1986-06-16"}
        | {"born": "1929", "died": "2008", "source": timeline}
    )
    rows.sort(key=lambda r: (["leader", "chancellor", "president"].index(r["role"]), r["camp"], r["from"], r["to"] or "9"))
    with (ROOT / "regions/austria/politics/persons.csv").open("w", newline="") as f:
        w = csv.DictWriter(f, ["role", "camp", "name", "from", "to", "born", "died", "source"], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{len(rows)} rows, {sum(not r['born'] for r in rows)} without a date of birth")


if __name__ == "__main__":
    main()
