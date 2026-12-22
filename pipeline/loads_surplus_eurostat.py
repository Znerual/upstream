"""National gross nutrient balance per hectare of utilised agricultural area (Eurostat).

Format conversion only. Dataset aei_pr_gnb (Gross nutrient balance), Eurostat, licence CC BY 4.0
(Commission Decision 2011/833/EU on the reuse of Commission documents). Kept series: BAL_UAA
(gross balance, inputs minus outputs, kg per ha UAA) for N and P, and the UAA (1000 ha).
The balance is a national mean; regional or per-class values are not in this dataset, so the
split between cropland and grassland is a model assumption (regions/<country>/loads.toml).
The N series can start before the P series (Austria: N 1985, P 2000). Those years are kept, with P at
its first published value, which is what the model assumes before the first year of the table.

Writes OUT.csv: year, n_kg_ha, p_kg_ha, uaa_kha. Raw JSON is cached in RAW_DIR.

Usage: uv run --project pipeline python -I pipeline/loads_surplus_eurostat.py RAW_DIR GEO OUT.csv
"""

import argparse
import csv
import json
import pathlib
import urllib.request

URL = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/aei_pr_gnb?geo={geo}&format=JSON&lang=en"


def fill_leading_p(rows: list[tuple]) -> list[tuple]:
    """Rows (year, n, p, uaa) with P: the years before the first P value take it, later gaps are dropped."""
    first = next((r[2] for r in rows if r[2] is not None), None)
    if first is None:
        return []
    start = next(i for i, r in enumerate(rows) if r[2] is not None)
    return [(y, n, first if i < start else p, a) for i, (y, n, p, a) in enumerate(rows) if i < start or p is not None]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("geo")
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    args.raw.mkdir(parents=True, exist_ok=True)
    cache = args.raw / f"aei_pr_gnb-{args.geo}.json"
    if not cache.exists():
        with urllib.request.urlopen(URL.format(geo=args.geo), timeout=60) as r:
            cache.write_bytes(r.read())
    d = json.loads(cache.read_text())
    dims = d["id"]
    sizes = d["size"]
    idx = {k: d["dimension"][k]["category"]["index"] for k in dims}

    def value(nutrient, indic, year):
        pos = {"freq": 0, "nutrient": idx["nutrient"][nutrient], "indic_ag": idx["indic_ag"][indic],
               "geo": 0, "time": idx["time"][year]}
        flat = 0
        for k, n in zip(dims, sizes):
            flat = flat * n + pos[k]
        return d["value"].get(str(flat))

    rows = []
    for year in sorted(idx["time"]):
        n, p, a = value("N", "BAL_UAA", year), value("P", "BAL_UAA", year), value("N", "UAA", year)
        if n is not None:
            rows.append((year, n, p, a if a is not None else ""))
    rows = fill_leading_p(rows)
    with open(args.out, "w", newline="") as h:
        w = csv.writer(h)
        w.writerow(["year", "n_kg_ha", "p_kg_ha", "uaa_kha"])
        w.writerows(rows)
    print(f"{len(rows)} years; last {rows[-1]}")


if __name__ == "__main__":
    main()
