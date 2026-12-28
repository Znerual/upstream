"""Families of the parties that ParlGov does not know, by the fixed rule of docs/modules/politics-voters.md, section 15.5.

Reads `new.csv` of the folder (party_id, country, name, wikidata, predecessor: the entry whose family a merger keeps). With --fetch it asks
Wikidata (CC0) for the ideology, the alignment and the memberships of each party and writes them to `statements.csv`. Then it writes
`party.csv` (party_id, family_name_short, reason) in the columns that politics_panel.py reads.

Usage: uv run --no-project python -I pipeline/politics_families.py --release DIR [--folder DIR] [--fetch]
"""

import argparse
import csv
import json
import pathlib
import re
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
ORDER = ["nat", "com", "eco", "soc", "chr", "lib"]
SHORT = {"soc": "soc", "chr": "chr", "con": "chr", "right": "nat", "eco": "eco", "lib": "lib", "com": "com"}
FAMILY = {"soc": "soc", "chr": "con", "nat": "right", "eco": "eco", "lib": "lib", "com": "com", "other": "none"}
EUROPEAN = [  # label of a European party or of a group of the European Parliament
    (r"party of european socialists|progressive alliance of socialists", "soc"),
    (r"european people's party", "chr"),
    (r"alliance of liberals and democrats|european democratic party|renew europe", "lib"),
    (r"european green party", "eco"),
    (r"party of the european left|european left alliance|the left in the european|european united left", "com"),
    (r"identity and democracy|patriots\.eu|patriots for europe|europe of sovereign nations", "nat"),
    (r"european conservatives and reformists", "ecr"),
    (r"european free alliance|european christian political", "other"),
]
WORDS = [
    (r"anti-communism", None),
    (r"democratic socialism", "soc"),
    (r"left-wing nationalism", "com"),
    (r"civic nationalism", None),
    (r"green|ecolog|environment", "eco"),
    (r"communis|marx|trotsky|socialis|left-wing populis|anti-capital|far-left|left-wing extrem", "com"),
    (r"social democra|labour|centre-left", "soc"),
    # "right-wing extremism" and "opposition to immigration" are the labels of Wikidata for "far-right" and "anti-immigration".
    (
        (
            r"nationalis|national liberal|right-wing populis|national conserv|far-right|right-wing extrem|radical right"
            r"|anti-immigration|opposition to immigration|identitarian|fascis"
        ),
        "nat",
    ),
    (r"christian|conservati|centre-right", "chr"),
    (r"liberal|libertarian", "lib"),
]


def word(label: str) -> str | None:
    """Family of one statement by the words of its label."""
    return next((f for p, f in WORDS if re.search(p, label.lower())), None)


def by_words(labels: list[str]) -> str | None:
    """Family with the most statements, on a tie the first in the fixed order."""
    found = [f for f in map(word, labels) if f]
    return max(ORDER, key=lambda f: (found.count(f), -ORDER.index(f))) if found else None


def family(european: list[str], labels: list[str]) -> tuple[str, str]:
    """Camp and the reason for it."""
    words = by_words(labels)
    for pattern, camp in EUROPEAN:
        hit = next((e for e in european if re.search(pattern, e.lower())), None)
        if hit:
            return ("nat" if words == "nat" else "chr") if camp == "ecr" else camp, hit
    return (words, "; ".join(labels)) if words else ("other", "; ".join(labels) or "no statement")


def fetch(new: list[dict]) -> list[dict]:
    items = " ".join(f"wd:{q}" for q in sorted({r["wikidata"] for r in new if r["wikidata"]}))
    query = f"""SELECT ?party ?kind ?label WHERE {{ VALUES ?party {{ {items} }}
      VALUES (?p ?kind) {{ (wdt:P1142 "ideology") (wdt:P1387 "alignment") (wdt:P463 "member") (wdt:P361 "member") (wdt:P4100 "member") }}
      ?party ?p ?v . ?v rdfs:label ?label . FILTER(LANG(?label) = "en") }} ORDER BY ?party ?kind ?label"""
    url = "https://query.wikidata.org/sparql?" + urllib.parse.urlencode({"query": query, "format": "json"})
    request = urllib.request.Request(url, headers={"User-Agent": "politics-panel/1.0 (research script)"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        rows = json.load(answer)["results"]["bindings"]
    return [{"wikidata": r["party"]["value"].split("/")[-1], "kind": r["kind"]["value"], "label": r["label"]["value"]} for r in rows]


def read(path: pathlib.Path) -> list[dict]:
    with path.open(encoding="utf-8-sig") as f:
        return list(csv.DictReader(f))


def write(path: pathlib.Path, rows: list[dict]) -> None:
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--folder", type=pathlib.Path, default=ROOT / "pipeline/politics_test")
    a.add_argument("--release", type=pathlib.Path, required=True, help="folder of ParlGov with view_party.csv")
    a.add_argument("--fetch", action="store_true")
    o = a.parse_args()
    new = read(o.folder / "new.csv")
    if o.fetch:
        write(o.folder / "statements.csv", fetch(new))
    statements = read(o.folder / "statements.csv")
    known = {r["party_id"]: r["family_name_short"] for r in read(o.release / "view_party.csv")}
    out = []
    for r in new:
        mine = [s for s in statements if s["wikidata"] == r["wikidata"]]
        if r["predecessor"]:
            camp, reason = SHORT.get(known[r["predecessor"]], "other"), f"merger, largest predecessor {r['predecessor']}"
        else:
            member = [s["label"] for s in mine if s["kind"] == "member"]
            camp, reason = family(member, [s["label"] for s in mine if s["kind"] != "member"])
        out.append({"party_id": r["party_id"], "family_name_short": FAMILY[camp], "name": r["name"], "reason": reason})
    write(o.folder / "party.csv", out)
    print(f"{len(out)} parties, {sum(r['family_name_short'] == 'none' for r in out)} without a family")


if __name__ == "__main__":
    main()
