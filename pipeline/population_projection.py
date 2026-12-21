"""Builds the population path of a campaign after the record (regions/austria/population_projection.csv).

Sources (downloaded into data/raw/population-projection/ when missing):

- Statistik Austria, Bevoelkerungsprognose 2026 (25 November 2026), open data OGD_bevstprog_PR_BEVJD_11: annual mean
  population by Bundesland, sex and age group, 1952 (observed) to 2080, eleven scenarios. CC BY 4.0, "Datenquelle:
  Statistik Austria - data.statistik.gv.at". The table keeps the main scenario (main), the growth (high), ageing
  (low) and upper migration (migration) scenarios, by Bundesland (level state, code 1 to 9) and for Austria (level
  country, code 0), from 2015. An annual mean is placed at the middle of its year (time = year + 0.5).
- Statistik Austria, Bevoelkerungsbewegung 2026 (25 November 2026), open data OGD_bevbewegung_BEV_BEW_3: annual births,
  deaths, international and internal migration by Bundesland and scenario, 1961 to 2080. CC BY 4.0. For the scenario
  migration the table keeps the natural change (births minus deaths) and the net migration (international and internal
  immigration minus emigration) of the upper migration scenario (F-S25V4), by Bundesland and flow year (time = year),
  from 2015 to 2079. The net migration is the year-on-year change of the published upper migration population minus
  the natural change, so that at factor 1 the population follows the published projection exactly.
- OeROK-Regionalprognosen 2021 (Statistik Austria for the OeROK, 2022), OeROK_Prognose_2021.ods, sheet Bev_Insg_:
  population on 1 January 2021 to 2051 by Bundesland and political district (Prognoseregion; time = year). Content of
  statistik.at: reuse with the source "STATISTIK AUSTRIA" and a note of changes. The 4-digit Kennzahl is the district
  code times ten; split parts (last digit 1 or 2) are left out, the whole district is kept. Kennzahl 1020 (Eisenstadt-
  Umgebung with Rust) is written for both districts 102 (Rust) and 103 (Eisenstadt-Umgebung).
- Statistik Austria, Haushaltsprognose 2026 (9 December 2026), open data OGD_f1741_HH_Proj_202302: private households
  by Bundesland, year-end and annual mean, 2011 to 2080. CC BY 4.0. Used for the mean household size of the land take
  (population over private households, annual means), printed with --household-sizes for
  regions/common/zoning.toml [land_take] household_size.

The game combines the national and the regional projection per municipality (sim/upstream-game/src/population_path.rs,
docs/modules/population-path.md). Usage:
  uv run --project pipeline --with odfpy python -I pipeline/population_projection.py \
      [--out regions/austria/population_projection.csv] [--household-sizes]
"""

import argparse
import csv
import pathlib
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw" / "population-projection"
SA_URL = "https://data.statistik.gv.at/data/OGD_bevstprog_PR_BEVJD_11.csv"
BEW_URL = "https://data.statistik.gv.at/data/OGD_bevbewegung_BEV_BEW_3.csv"
HH_URL = "https://data.statistik.gv.at/data/OGD_f1741_HH_Proj_202302.csv"
OEROK_URL = "https://www.statistik.at/fileadmin/pages/415/OeROK_Prognose_2021.ods"
SA_SOURCE = "statistik-austria-2026"
OEROK_SOURCE = "oerok-2021"
# Scenario columns of the national projection kept in the table (header file of the OGD dataset).
SCENARIOS = {"main": "F-S25V1", "high": "F-S25V2", "low": "F-S25V3", "migration": "F-S25V4"}
MIGRATION_COLUMN = SCENARIOS["migration"]
STATES = {
    1: "Burgenland", 2: "Kaernten", 3: "Niederoesterreich", 4: "Oberoesterreich", 5: "Salzburg",
    6: "Steiermark", 7: "Tirol", 8: "Vorarlberg", 9: "Wien",
}
FIRST_YEAR = 2015
# OeROK Kennzahl of a merged region and the district codes of the municipalities it covers.
MERGED = {1020: [102, 103]}


def fetch(url: str, path: pathlib.Path) -> pathlib.Path:
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(url, timeout=120) as r:
            path.write_bytes(r.read())
    return path


def national() -> dict[tuple[str, int, int], float]:
    """Annual mean population by (scenario, state code, year), summed over sex and age."""
    path = fetch(SA_URL, RAW / "OGD_bevstprog_PR_BEVJD_11.csv")
    out: dict[tuple[str, int, int], float] = {}
    with path.open(encoding="utf-8-sig") as f:
        for row in csv.DictReader(f, delimiter=";"):
            state = int(row["C-B00-0"].removeprefix("B00-"))
            year = int(row["C-A10-0"].removeprefix("A10-"))
            if year < FIRST_YEAR:
                continue
            for name, column in SCENARIOS.items():
                key = (name, state, year)
                out[key] = out.get(key, 0.0) + float(row[column])
    return out


def components() -> dict[tuple[int, int], tuple[float, float]]:
    """(state, year) -> (natural change, net migration) of the upper migration scenario."""
    path = fetch(BEW_URL, RAW / "OGD_bevbewegung_BEV_BEW_3.csv")
    out: dict[tuple[int, int], list[float]] = {}
    with path.open(encoding="utf-8-sig") as f:
        for row in csv.DictReader(f, delimiter=";"):
            state = int(row["C-B00-0"].removeprefix("B00-"))
            year = int(row["C-A10-0"].removeprefix("A10-"))
            if state not in STATES or year < FIRST_YEAR:
                continue
            component = int(row["C-BEWART-0"].removeprefix("BEWART-"))
            value = float(row[MIGRATION_COLUMN])
            pair = out.setdefault((state, year), [0.0, 0.0])
            if component == 1:
                pair[0] += value
            elif component == 2:
                pair[0] -= value
            elif component in (3, 5):
                pair[1] += value
            elif component in (4, 6):
                pair[1] -= value
    return {key: (v[0], v[1]) for key, v in out.items()}


def households() -> dict[int, float]:
    """Annual mean of the private households of Austria by year."""
    path = fetch(HH_URL, RAW / "OGD_f1741_HH_Proj_202302.csv")
    out: dict[int, float] = {}
    with path.open(encoding="utf-8-sig") as f:
        for row in csv.DictReader(f, delimiter=";"):
            year = int(row["C-A10-0"].removeprefix("A10-"))
            out[year] = out.get(year, 0.0) + float(row["F-ISIS-725"])
    return out


def district_codes(kennzahl: int) -> list[int]:
    """Political district codes of an OeROK Kennzahl; empty for a split part of a district."""
    if kennzahl in MERGED:
        return MERGED[kennzahl]
    if kennzahl % 10:
        return []
    return [kennzahl // 10]


def regional() -> list[tuple[str, int, str, int, float]]:
    """(level, code, name, year, population) of the OeROK projection (1 January)."""
    import pandas as pd

    path = fetch(OEROK_URL, RAW / "OeROK_Prognose_2021.ods")
    df = pd.read_excel(path, sheet_name="Bev_Insg_", engine="odf", header=None)
    years: list[tuple[int, int]] = []
    for j in range(2, df.shape[1]):
        v = df.iloc[3, j]
        if pd.isna(v) or (years and int(v) <= years[-1][1]):
            break
        years.append((j, int(v)))
    out = []
    section = ""
    for i in range(4, df.shape[0]):
        key, name = df.iloc[i, 0], df.iloc[i, 1]
        if isinstance(key, str) and not key.strip().isdigit():
            section = key.strip()
            continue
        if pd.isna(key) or pd.isna(name):
            continue
        code = int(key)
        name = str(name).strip().replace(",", "")
        if section == "Bundesländer" and 1 <= code <= 9:
            targets = [("state", code)]
        elif 1000 <= code <= 9999:
            targets = [("district", d) for d in district_codes(code)]
        else:
            continue
        for level, c in targets:
            for j, y in years:
                out.append((level, c, name, y, float(df.iloc[i, j])))
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", type=pathlib.Path, default=ROOT / "regions/austria/population_projection.csv")
    ap.add_argument("--household-sizes", action="store_true", help="print the mean household size of Austria")
    args = ap.parse_args()
    nat = national()
    rows = []
    for (scenario, state, year), pop in sorted(nat.items()):
        rows.append((SA_SOURCE, scenario, "state", state, STATES[state], year + 0.5, round(pop)))
    for scenario in SCENARIOS:
        for year in sorted({y for (s, _, y) in nat if s == scenario}):
            total = sum(nat[(scenario, s, year)] for s in STATES)
            rows.append((SA_SOURCE, scenario, "country", 0, "Oesterreich", year + 0.5, round(total)))
    comp = components()
    last_year = max(y for (s, _, y) in nat if s == "migration")
    for state, name in STATES.items():
        for year in range(FIRST_YEAR, last_year):
            natural = round(comp[(state, year)][0])
            delta = round(nat[("migration", state, year + 1)] - nat[("migration", state, year)])
            migration = delta - natural
            if migration <= 0:
                raise SystemExit(f"migration scenario: state {state} year {year} net migration {migration}")
            rows.append((SA_SOURCE, "migration", "natural", state, name, year, natural))
            rows.append((SA_SOURCE, "migration", "migration", state, name, year, migration))
    reg = regional()
    states = {r[1] for r in reg if r[0] == "state"}
    if states != set(STATES):
        raise SystemExit(f"OeROK table: states {sorted(states)}")
    for level, code, name, year, pop in reg:
        rows.append((OEROK_SOURCE, "main", level, code, name, float(year), round(pop)))
    with args.out.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["source", "scenario", "level", "code", "name", "time", "population"])
        w.writerows(rows)
    districts = len({r[1] for r in reg if r[0] == "district"})
    print(f"wrote {args.out}: {len(rows)} rows, {districts} districts")
    for year in (2023, 2030, 2050, 2080):
        print(year, {s: round(sum(nat[(s, k, year)] for k in STATES)) for s in SCENARIOS})
    for year in (2023, 2030, 2050, 2080):
        nat_change = sum(comp[(k, year)][0] for k in STATES) if year < last_year else 0.0
        mig = sum(comp[(k, year)][1] for k in STATES) if year < last_year else 0.0
        print(f"migration components {year}: natural {nat_change:.0f}, net migration {mig:.0f}")
    if args.household_sizes:
        hh = households()
        for year in sorted(hh):
            if year >= FIRST_YEAR and ("main", 1, year) in nat:
                people = sum(nat[("main", k, year)] for k in STATES)
                print(f"household size {year}: {people / hh[year]:.3f} ({people:.0f} people, {hh[year]:.0f} households)")


if __name__ == "__main__":
    main()
