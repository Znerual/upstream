"""Compare two country validation tables (validation.csv of `upstream-cli country run`) as Markdown tables: KGE medians
per period (all scored gauges of each run and the gauges both score), per region (hydrographic service of the eHYD
gauge, from the first digits of its database number; GKD gauges as Bavaria), by published catchment size, and every
gauge of at least 2,500 km2. Used for the 10 km and 5 km country networks (docs/modules/country.md, section 7).

Usage: uv run --project pipeline python -I pipeline/compare_country_validation.py A.csv B.csv [--names "10 km,5 km"]
       [--half all|decide|report] [--max-area-error 0.05]
The halves split the gauges sorted by number into every second one (decide: even positions, report: odd), for choices
decided on one half and reported on the other.

A gauge is scored at the unit outlet nearest to its published area, up to 20 % off; the simulated flow is not scaled. Two
networks place the same gauge at outlets of different areas, which shows as a difference of volume that is none of the
model's (the Mur at Zeltweg: 3,348 km2 of 10 km units and 2,758 km2 of 5 km units for a gauge of 2,958 km2).
`--max-area-error X` keeps only the gauges whose outlet lies within the share X of the published area in both tables.
"""
import argparse
import csv
import pathlib
import statistics

P = ["1963_1992", "1993_2023"]
REGION = {1: "Burgenland", 2: "Carinthia", 3: "Lower Austria", 4: "Upper Austria", 5: "Salzburg", 6: "Styria",
          7: "Tyrol", 8: "Vorarlberg", 9: "Lower Austria", 10: "Danube (viadonau)", 11: "Lower Austria"}


def load(path):
    with open(path, newline="") as handle:
        return {r["hzb"]: r for r in csv.DictReader(handle)}


STATIONS = pathlib.Path(__file__).resolve().parent.parent / "data/raw/ehyd/owf/messstellen_owf.csv"


def services(raw=STATIONS):
    with open(raw, encoding="latin-1", newline="") as handle:
        rows = list(csv.reader(handle, delimiter=";"))[1:]
    return {r[1].strip(): REGION.get(int(r[0]) // 1000000, "other") for r in rows}


def kge(r, p):
    if r is None or r[f"kge_{p}"] in ("NaN", "") or int(r[f"days_{p}"]) < 3650:
        return None
    return float(r[f"kge_{p}"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("a")
    ap.add_argument("b")
    ap.add_argument("--names", default="10 km,5 km")
    ap.add_argument("--half", default="all")
    ap.add_argument("--max-area-error", type=float)
    args = ap.parse_args()
    na, nb = args.names.split(",")
    A, B = load(args.a), load(args.b)
    keys = sorted(set(A) | set(B), key=lambda h: (h.startswith("gkd"), h))
    if args.half != "all":
        keep = keys[0::2] if args.half == "decide" else keys[1::2]
        keys = keep
    if args.max_area_error is not None:
        keys = [k for k in keys if placed_within(A.get(k), args.max_area_error) and placed_within(B.get(k), args.max_area_error)]
    reg = services()
    print(f"## all scored gauges ({args.half})")
    print(f"| Period | {na} n | {na} median | {nb} n | {nb} median | common n | {na} | {nb} | share > 0.5 {na} / {nb} |")
    print("|---|---|---|---|---|---|---|---|---|")
    for p in P:
        a = [kge(A.get(k), p) for k in keys]
        b = [kge(B.get(k), p) for k in keys]
        aa = [x for x in a if x is not None]
        bb = [x for x in b if x is not None]
        common = [(x, y) for x, y in zip(a, b) if x is not None and y is not None]
        ca = [x for x, _ in common]
        cb = [y for _, y in common]
        print(f"| {p.replace('_', '-')} | {len(aa)} | {statistics.median(aa):.3f} | {len(bb)} | {statistics.median(bb):.3f} | "
              f"{len(common)} | {statistics.median(ca):.3f} | {statistics.median(cb):.3f} | "
              f"{100 * sum(x > 0.5 for x in ca) / len(ca):.0f} / {100 * sum(x > 0.5 for x in cb) / len(cb):.0f} % |")
    print("\n## by region (common gauges)")
    print(f"| Region | 1963-1992 n | {na} | {nb} | 1993-2023 n | {na} | {nb} |")
    print("|---|---|---|---|---|---|---|")
    groups = {}
    for k in keys:
        g = "Bavaria (GKD)" if k.startswith("gkd") else reg.get(k, "other")
        groups.setdefault(g, []).append(k)
    for g in sorted(groups):
        cells = []
        for p in P:
            pairs = [(kge(A.get(k), p), kge(B.get(k), p)) for k in groups[g]]
            pairs = [(x, y) for x, y in pairs if x is not None and y is not None]
            if pairs:
                cells.append(f"{len(pairs)} | {statistics.median(x for x, _ in pairs):.2f} | "
                             f"{statistics.median(y for _, y in pairs):.2f}")
            else:
                cells.append("0 | - | -")
        print(f"| {g} | {' | '.join(cells)} |")
    print("\n## by catchment size (published area, common gauges)")
    bins = [(100, 250), (250, 500), (500, 1000), (1000, 2500), (2500, 1e9)]
    print(f"| Area km2 | 1963-1992 n | {na} | {nb} | 1993-2023 n | {na} | {nb} |")
    print("|---|---|---|---|---|---|---|")
    for lo, hi in bins:
        sel = [k for k in keys if lo <= float((A.get(k) or B.get(k))["area_km2"]) < hi]
        cells = []
        for p in P:
            pairs = [(kge(A.get(k), p), kge(B.get(k), p)) for k in sel]
            pairs = [(x, y) for x, y in pairs if x is not None and y is not None]
            cells.append(f"{len(pairs)} | {statistics.median(x for x, _ in pairs):.2f} | "
                         f"{statistics.median(y for _, y in pairs):.2f}" if pairs else "0 | - | -")
        label = f"{lo:.0f}-{hi:.0f}" if hi < 1e8 else f">= {lo:.0f}"
        print(f"| {label} | {' | '.join(cells)} |")
    print("\n## large rivers (>= 2500 km2)")
    print(f"| Gauge | River | km2 | {na} 63-92 | {nb} 63-92 | {na} 93-23 | {nb} 93-23 | alpha / beta {nb} 93-23 |")
    print("|---|---|---|---|---|---|---|---|")
    big = [k for k in keys if float((A.get(k) or B.get(k))["area_km2"]) >= 2500]
    big.sort(key=lambda k: ((A.get(k) or B.get(k))["river"], float((A.get(k) or B.get(k))["area_km2"])))
    for k in big:
        r = A.get(k) or B.get(k)
        b = B.get(k)
        ab = f"{float(b['alpha_1993_2023']):.2f} / {float(b['beta_1993_2023']):.2f}" if b and b["alpha_1993_2023"] not in ("NaN", "") else "-"
        print(f"| {r['name']} | {r['river']} | {float(r['area_km2']):.0f} | {f(kge(A.get(k), P[0]))} | {f(kge(B.get(k), P[0]))} | "
              f"{f(kge(A.get(k), P[1]))} | {f(kge(B.get(k), P[1]))} | {ab} |")


def placed_within(r, share):
    """Whether the gauge's unit outlet lies within `share` of its published area."""
    return r is not None and abs(float(r["unit_area_km2"]) / float(r["area_km2"]) - 1) <= share


def f(x):
    return "-" if x is None else f"{x:.2f}"


if __name__ == "__main__":
    main()
