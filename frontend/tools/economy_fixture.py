#!/usr/bin/env python3
"""A small game with the economic model on, for the checks (docs/modules/economy.md, "Window").

    uv run -q --no-project python -I frontend/tools/economy_fixture.py PACKAGE OUT

Copies the package PACKAGE to OUT under its own name (the scenarios go by it) and the region tables to OUT/regions (the model on
in each), and writes the tables of the model (`economy/`, `transport/` with `transport/passengers/`) with invented numbers: all industries of `regions/common/explain.toml`, nine states, a quarterly
record of made-up waves, invented firms. The real tables come with a country package and stay out of git; these exist so that the
window can be checked with every package. Nothing here is a figure of a real economy.
"""

import csv
import math
import random
import re
import shutil
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STATES = ["Burgenland", "Kärnten", "Niederösterreich", "Oberösterreich", "Salzburg", "Steiermark", "Tirol", "Vorarlberg", "Wien"]
SHOCKS = ["area_gdp", "area_confidence", "exports", "industry_confidence", "consumer_confidence", "consumption", "investment", "government", "gdp"]
VARIABLES = [*SHOCKS, "gap", "interest", "unemployment"]
EQUATIONS = """area_gdp area_gdp 1 0.5|area_gdp area_confidence 1 0|area_confidence area_confidence 1 0.7|area_confidence area_gdp 0 0.4
exports area_gdp 0 2|exports exports 1 0|industry_confidence industry_confidence 1 0.8|industry_confidence area_gdp 0 0.4|industry_confidence gdp 1 0
consumer_confidence consumer_confidence 1 0.9|consumer_confidence gdp 1 0|consumption consumption 1 -0.2|consumption consumer_confidence 1 0.2|consumption gap 1 -0.05
investment investment 1 -0.2|investment industry_confidence 1 0.3|investment gdp 1 0.5|investment gap 1 -0.05|government government 1 -0.4
interest interest 1 0.95|interest area_confidence 0 0.2|unemployment unemployment 1 0.9|unemployment gdp 0 -0.1
gdp consumption 0 0.35|gdp investment 0 0.15|gdp government 0 0.18|gdp exports 0 0.32"""
QUARTERS = [f"{y}Q{q}" for y in range(1996, 2027) for q in range(1, 5)][:-1]


def tables(out: Path, units: list[int]) -> None:
    r = random.Random(1)
    words = tomllib.loads((ROOT / "regions/common/explain.toml").read_text())
    products = [k.removeprefix("industry.") for part in words.values() if isinstance(part, dict) for k in part if k.startswith("industry.")]
    n, m = len(products), len(STATES)

    def write(name: str, head: str, rows) -> None:
        with (out / name).open("w", newline="") as f:
            w = csv.writer(f, lineterminator="\n")
            w.writerow(head.split(","))
            w.writerows(rows)

    # Every industry buys from six others; a state buys most of a product at home.
    buys = [{i: r.uniform(0.02, 0.09) for i in r.sample(range(n), 6)} for _ in range(n)]
    trade = [[0.0] * m for _ in range(m)]
    for s in range(m):
        for k in range(m):
            trade[k][s] = 0.6 if k == s else 0.4 / (m - 1)
    size = [r.uniform(0.4, 2.0) for _ in STATES]
    demand = [[[size[s] * r.uniform(20, 400) * w for w in (0.5, 0.1, 0.1, 0.3, 0.0)] for _ in products] for s in range(m)]
    wanted = [[exports[3] + sum(trade[k][s] * (sum(demand[s][i]) - demand[s][i][3]) for s in range(m)) for i, exports in enumerate(demand[k])] for k in range(m)]
    x = [row[:] for row in wanted]
    for _ in range(60):
        need = [[0.0] * n for _ in range(m)]
        for s in range(m):
            for j, b in enumerate(buys):
                for i, a in b.items():
                    need[s][i] += a * x[s][j]
        x = [[wanted[k][i] + sum(trade[k][s] * need[s][i] for s in range(m)) for i in range(n)] for k in range(m)]
    code = range(1, m + 1)
    write("states.csv", "code,name", zip(code, STATES))
    write("coefficients.csv", "supplier,buyer,coefficient", [(products[i], products[j], f"{a:.6f}") for j, b in enumerate(buys) for i, a in b.items()])
    cells = []
    for s in range(m):
        for i, p in enumerate(products):
            added = 0.9 * x[s][i] * (1.0 - sum(buys[i].values()))
            cells.append((code[s], p, f"{x[s][i]:.3f}", f"{added:.3f}", f"{12 * added:.1f}", *(f"{v:.3f}" for v in demand[s][i])))
    write("cells.csv", "state,product,output_meur,value_added_meur,persons,consumption,investment,government,exports,other", cells)
    write("trade.csv", "product,from,to,share", [(p, code[a], code[b], f"{trade[a][b]:.6f}") for p in products for a in range(m) for b in range(m)])
    # Every industry imports three products, everyone trades with the five groups of partners; three products have large firms.
    imports = [{i: r.uniform(0.01, 0.05) for i in r.sample(range(n), 3)} for _ in range(n)]
    write("import_coefficients.csv", "supplier,buyer,coefficient", [(products[i], products[j], f"{a:.6f}") for j, b in enumerate(imports) for i, a in b.items()])
    shares = {"east_asia": (0.1, 0.05), "euro_area": (0.5, 0.6), "europe": (0.2, 0.2), "north_america": (0.1, 0.1), "others": (0.1, 0.05)}
    write("partner_shares.csv", "product,group,imports,exports", [(p, g, *v) for p in products for g, v in shares.items()])
    write("firm_sizes.csv", "product,large_firms,large_share", [(p, 20, 0.4) for p in products if p[0] == "C"])
    write("cycle.csv", "equation,regressor,lag,coefficient", [e.split() for e in re.split(r"[|\n]", EQUATIONS)])
    write("residuals.csv", ",".join(["quarter", *SHOCKS]), [(q, *(f"{r.gauss(0, 0.5):.4f}" for _ in SHOCKS)) for q in QUARTERS])
    wave = [[f"{0.8 * math.sin(k / 6 + v):.4f}" for v in range(len(VARIABLES))] for k in range(len(QUARTERS))]
    write("record.csv", ",".join(["quarter", *VARIABLES]), [["mean", *["0.4"] * len(VARIABLES)], *([q, *w] for q, w in zip(QUARTERS, wave))])
    write("trend.csv", "year,potential_growth,population_growth", [(2025, 0.8, 0.2), (2100, 0.8, 0.0)])
    ratios = {"equity": (15, 35, 58), "cash": (1, 7, 20), "operating_result": (2, 6, 15), "bank_debt": (0, 18, 41), "turnover": (0.6, 1.3, 2.1), "material": (30, 45, 58)}
    write("firm_ratios.csv", "section,ratio,lower,median,upper", [(s, k, *v) for s in sorted({p[0] for p in products}) for k, v in ratios.items()])
    write("prices.csv", "kind,name,labour,import_energy,import_goods,import_services",
        [*(("cost", p, 0.2, 0.01, 0.1, 0.03) for p in products), *(("consumer", g, 25, "", "", "") for g in ("food", "energy", "goods", "services")),
            *(("shock", q, f"{r.gauss(0, 6):.3f}", f"{r.gauss(0, 0.6):.3f}", "", "") for q in QUARTERS)])
    firms = [(f"T{k}", f"Musterwerk {k + 1} GmbH", r.choice(products), r.choice(code), f"{r.uniform(0.005, 0.1):.4f}", "revenue", "", 10, 2024, "", "test") for k in range(120)]
    write("firms.csv", "id,name,product,state,share,basis,flag,revenue_meur,year,parent,source", firms)
    write("world_companies.csv", "name,country,product,revenue_meur,year", [("Exempla Corp", "US", products[5], 1000, 2024)])
    # The map lies in two states, two thirds of it in the first.
    write("unit_states.csv", "unit,state,persons,workplaces", [(u, 3 if k < 2 * len(units) / 3 else 4, 100, 50) for k, u in enumerate(units)])


def transport(out: Path, units: list[int]) -> None:
    """Invented roads, railways and a river on a ring of the states, with a place abroad: the folder `transport/`."""

    def write(name: str, head: str, rows) -> None:
        text = "\n".join([head, *(",".join(map(str, row)) for row in rows)])
        (out / name).write_text(text + "\n")

    m = len(STATES)
    write("nodes.csv", "node,lon,lat,state,country,name", [*((f"N{k}", 10 + 0.7 * k, 47 + 0.1 * k, k + 1, "AT", f"Musterstadt {k + 1}") for k in range(m)), ("X", 18, 48, 0, "HU", "Musterhausen")])
    ring = [(f"N{k}", f"N{(k + 1) % m}") for k in range(m)]
    lines = [*(("road", a, b) for a, b in ring), ("road", f"N{m - 1}", "X"), *(("rail", a, b) for a, b in ring), ("water", "N2", "N3")]
    write("links.csv", "link,mode,from,to,km,hours,toll_eur,climb_m,extra_eur_t,abroad,access,protection_years,avalanche",
        [(f"{mode}:{a}-{b}", mode, a, b, 100, 1.5, 10, 200, 0, 0, "all", 3 if mode == "water" else 30, 1) for mode, a, b in lines])
    write("link_units.csv", "link,unit,km,open_km,wet10,wet20,wet50,wet100,wet200,wet500",
        [(f"{mode}:{a}-{b}", units[k % len(units)], 20, 20, 1, 1, 2, 2, 3, 3) for k, (mode, a, b) in enumerate(lines)])
    pairs = [(a, b) for a in range(m) for b in range(m) if a != b]
    write("flows.csv", "layer,group,from,to,kt", [
        *(("road", group, f"N{a}", f"N{b}", 100) for group in (1, 4, 6, 10) for a, b in pairs), *(("rail", 0, f"N{a}", f"N{b}", 60) for a, b in pairs),
        ("road", 0, "X", "N0", 300), ("road", 0, "N0", "X", 300), ("water", 0, "N2", "N3", 200)])
    # The travel of persons on the same roads and railways (docs/modules/economy.md, 5e); market_fixture.py switches it on. Every second line has a count.
    (out / "passengers").mkdir()
    write("passengers/links.csv", "link,mode,from,to,km,hours,own,heavy,kind,capacity,abroad,tunnel_km,main",
        [(f"{mode}:{a}-{b}", mode, a, b, 100, 1.2, *((20000 + 5000 * k, 2000) if mode == "road" else (40, 30)), "count" if k % 2 == 0 else "rule",
            80000 if mode == "road" else 145, int(b == "X"), 0, 1) for k, (mode, a, b) in enumerate(lines) if mode != "water"])
    write("passengers/pairs.csv", "market,from,to,car,rail,transit,car_km,rail_km,transit_km",
        [(market, f"N{a}", f"N{b}", 3000, 400, 300, 100, 100, 100) for market in ("work", "long") for a, b in pairs if a < b])
    write("passengers/openings.csv", "link,from,to,km,hours,trains,capacity,tunnel_km,year,season,opens,source", [])
    write("passengers/history.csv", "year,fuel,fare,trains", [(1950, 1, 1, 1), (2024, 1, 1, 1)])


def main() -> int:
    package, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    shutil.copytree(package, out / package.name, symlinks=False)
    shutil.copytree(ROOT / "regions", out / "regions")
    for rules in (out / "regions").glob("*/economy2.toml"):
        text = re.sub(r"(?m)^enabled = false$", "enabled = true", rules.read_text())
        # The window without the firm network; market_fixture.py turns it on for the window with it.
        text = re.sub(r"(?m)^firm_network = true$", "firm_network = false", text)
        # The checks start in 1950, so the invented table counts from then on.
        rules.write_text(re.sub(r"(\[structure_year\]\nvalue = )\d+", r"\g<1>1950", text))
    economy = out / package.name / "economy"
    shutil.rmtree(economy, ignore_errors=True)
    economy.mkdir()
    with (package / "units.csv").open() as f:
        units = [int(row.get("unit", k)) for k, row in enumerate(csv.DictReader(f))]
    tables(economy, units)
    links = out / package.name / "transport"
    shutil.rmtree(links, ignore_errors=True)
    links.mkdir()
    transport(links, units)
    print(f"economy fixture: {len(units)} units in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
