"""Input tables of the economic model of a country (docs/modules/economy.md) from the raw folders `economy-*`.

Converts formats and joins codes only. The regional split, the estimates and everything else that decides a result are computed by
`upstream-cli economy` from these tables. Writes into `data/processed/<country>/economy/inputs/`:

io.csv               domestic flows between the 64 products and to final demand, by year (Eurostat naio_10_cp1700)
io_totals.csv        output and value added by product and year
states.csv           states with position, household income and investment
state_sectors.csv    value added and employment by group of sections and state (regional accounts)
state_growth.csv     value added by group of sections, state and year at current prices and at prices of the year before
industry_water.csv   water use (million m3) and real value added (million EUR of 2020) of manufacturing by branch, country and year
builders.csv         companies with awarded civil engineering works, and the number of their awards in the sample
country_groups.csv   group of partners of every country (euro area, other Europe, North America, East Asia, others)
partner_exports.csv  exports of goods by product, group of partners and year, million EUR
partner_growth.csv   real growth of GDP of the groups, weighted by the exports of the country in the year before
state_nights.csv     nights in tourist accommodation by state and year
state_persons.csv    employed persons by product and state (structural business statistics; empty = secret)
quarterly.csv        quarterly accounts, confidence, unemployment, interest rate
io_costs.csv         labour cost and imports of every buying product by year (Eurostat naio_10_cp1700)
prices.csv           quarterly prices, wages and consumer prices; import prices are those of a neighbour (Eurostat)
long_gdp.csv         GDP and population of countries by year since 1850 (Maddison Project Database 2023)
trend.csv            potential growth and population growth of the Ageing Report
firm_ratios.csv      quartiles of balance-sheet ratios by section (OeNB)
firms.csv            named firms with product, state and share (economy_firms.py)
world_companies.csv  companies of the world above one billion USD
unit_states.csv      units of the package by state: persons and workplaces

Usage: uv run --project pipeline --with openpyxl python -I pipeline/economy_tables.py austria [--package DIR] [--keep-firms]
"""

import argparse
import io
import json
import pathlib
import re
import sys
import tomllib
import zipfile

import numpy as np
import pandas as pd

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import economy_firms as ef

ROOT = pathlib.Path(__file__).resolve().parents[1]
PRODUCTS = ["A01", "A02", "A03", "B", "C10-12", "C13-15", "C16", "C17", "C18", "C19", "C20", "C21", "C22", "C23",
            "C24", "C25", "C26", "C27", "C28", "C29", "C30", "C31_32", "C33", "D", "E36", "E37-39", "F", "G45", "G46",
            "G47", "H49", "H50", "H51", "H52", "H53", "I", "J58", "J59_60", "J61", "J62_63", "K64", "K65", "K66",
            "L68B", "L68A", "M69_70", "M71", "M72", "M73", "M74_75", "N77", "N78", "N79", "N80-82", "O", "P", "Q86",
            "Q87_88", "R90-92", "R93", "S94", "S95", "S96", "T"]
# Final uses of the table: households, non-profit institutions, government, investment, stocks, valuables, exports.
FINAL = {"P3_S14": "households", "P3_S15": "npish", "P3_S13": "government", "P51G": "investment", "P52": "stocks",
         "P53": "valuables", "P6": "exports"}
SECTIONS = {"A": "A", "B-E": "BDE", "C": "C", "F": "F", "G-I": "GHI", "J": "J", "K": "K", "L": "L", "M_N": "MN", "O-Q": "OPQ",
            "R-U": "RST"}
OENB_SECTIONS = {"Bergbau": "B", "Herstellung von Waren": "C", "Energieversorgung": "D", "Wasserversorgung": "E", "Bau": "F",
                 "Handel; Instandhaltung": "G", "Verkehr und Lagerei": "H", "Beherbergung": "I", "Information": "J",
                 "Grundst": "L", "Erbringung von frei": "M", "Erbringung von sonst": "N"}
OENB_RATIOS = {"equity": "Eigenkapitalquote", "cash": "Barmittel und kurzfristige Veranlagungen in Prozent der Bilanzsumme",
               "operating_result": "Betriebsergebnis in Prozent der Bilanzsumme", "bank_debt": "Bankverschuldungsquote",
               "turnover": "Gesamtkapitalumschlag", "material": "Materialaufwand in Prozent des Umsatzes"}


def select(table: pd.DataFrame, **keys) -> pd.DataFrame:
    """Rows of an SDMX table with the given values."""
    for column, value in keys.items():
        table = table[table[column] == value]
    return table


def quarterly_series(table: pd.DataFrame, **keys) -> pd.Series:
    """One series by quarter (`2001Q3`); monthly values become means of complete quarters."""
    x = select(table, **keys).set_index("TIME_PERIOD").OBS_VALUE.astype(float)
    if not x.index.is_unique or x.empty:
        raise ValueError(f"series not unique or empty: {keys}")
    if "-Q" in x.index[0]:
        x.index = [q.replace("-", "") for q in x.index]
        return x.sort_index()
    quarter = pd.PeriodIndex(x.index, freq="M").asfreq("Q").astype(str)
    g = x.groupby(quarter)
    return g.mean()[g.count() == 3]


def quarterly(folder: pathlib.Path, country: str, first: str) -> pd.DataFrame:
    """Quarterly accounts (million EUR, chained volumes 2020), survey balances, unemployment and interest rate."""
    read = lambda name: pd.read_csv(folder / f"{name}.csv", low_memory=False)
    accounts, survey = read("namq_10_gdp-area"), read("ei_bssi_m_r2-area")
    volume = lambda item, geo=country: quarterly_series(accounts, unit="CLV20_MEUR", s_adj="SCA", na_item=item, geo=geo)
    balance = lambda name, geo=country: quarterly_series(survey, s_adj="SA", indic=name, geo=geo)
    new, old = read("une_rt_q-area"), read("une_rt_q_h-area")
    jobless = quarterly_series(new, s_adj="SA", age="Y15-74", unit="PC_ACT", geo=country)
    before = quarterly_series(old, s_adj="SA", age="Y15-74", unit="PC_ACT", geo=country)
    start = jobless.index[0]
    before = before[before.index < start] + (jobless[start] - before[start])  # the old series joined at the level of the new one
    # The balance of the 20 countries ends when the euro area grows; the EU series continues it at its level of the last four quarters.
    area, union = balance("BS-ICI-BAL", "EA20").dropna(), balance("BS-ICI-BAL", "EU27_2020").dropna()
    shift = (area - union).dropna().iloc[-4:].mean()
    area = pd.concat([area, union[union.index > area.index[-1]] + shift])
    d = pd.DataFrame({"gdp": volume("B1GQ"), "consumption": volume("P31_S14_S15"), "investment": volume("P51G"),
                      "government": volume("P3_S13"), "exports": volume("P6"), "gdp_area": volume("B1GQ", "EA20"),
                      "industry_confidence": balance("BS-ICI-BAL"), "consumer_confidence": balance("BS-CSMCI-BAL"),
                      "industry_confidence_area": area, "unemployment": pd.concat([before, jobless]),
                      "interest": quarterly_series(read("irt_st_q-area"), int_rt="IRT_M3", geo="EA")})
    d = d[d.index >= first]
    return d[d.gdp.notna()]


def input_output(file: pathlib.Path, years: list[int]) -> tuple[pd.DataFrame, pd.DataFrame]:
    """The domestic table in long form and the totals, million EUR at basic prices."""
    d = pd.read_csv(file, usecols=["unit", "stk_flow", "prd_use", "prd_ava", "TIME_PERIOD", "OBS_VALUE"])
    d = d[(d.unit == "MIO_EUR") & d.TIME_PERIOD.between(*years)]
    names = {"CPA_" + p: p for p in PRODUCTS}
    flows = d[(d.stk_flow == "DOM") & d.prd_ava.isin(names) & d.prd_use.isin([*names, *FINAL])]
    flows = pd.DataFrame({"year": flows.TIME_PERIOD, "product": flows.prd_ava.map(names),
                          "use": flows.prd_use.map({**names, **FINAL}), "meur": flows.OBS_VALUE})
    flows = flows[flows.meur.fillna(0) != 0]
    totals = d[(d.stk_flow == "TOTAL") & d.prd_use.isin(names)]
    out = totals[totals.prd_ava == "P1"].set_index(["TIME_PERIOD", "prd_use"]).OBS_VALUE
    va = totals[totals.prd_ava == "B1G"].set_index(["TIME_PERIOD", "prd_use"]).OBS_VALUE
    rows = [(y, p, out.get((y, "CPA_" + p), 0.0), va.get((y, "CPA_" + p), 0.0))
            for y in sorted(flows.year.unique()) for p in PRODUCTS]
    return flows.sort_values(["year", "product", "use"]), pd.DataFrame(rows, columns=["year", "product", "output_meur",
                                                                                      "value_added_meur"]).fillna(0.0)


def state_growth(file: pathlib.Path, country: str, codes: dict[str, int]) -> pd.DataFrame:
    """Value added by group of sections, state and year, million EUR: `now` at current prices, `volume` at prices of the year before.
    State 0 is the country; sections "total" are all of them."""
    d = pd.read_csv(file)
    d = d[d.geo.isin([country, *codes])].pivot_table(index=["geo", "TIME_PERIOD", "nace_r2"], columns="unit", values="OBS_VALUE")
    rows = []
    for (geo, year), g in d.groupby(level=[0, 1]):
        g = g.droplevel([0, 1])[["CP_MEUR", "PYP_MEUR"]]
        for name, letters in {**SECTIONS, "TOTAL": "total"}.items():
            v = g.loc[name] - g.loc["C"] if name == "B-E" else g.loc[name]
            rows.append((year, codes.get(geo, 0), letters, v.CP_MEUR, v.PYP_MEUR))
    return pd.DataFrame(rows, columns=["year", "state", "sections", "now", "volume"])


def state_nights(file: pathlib.Path, codes: dict[str, int]) -> pd.DataFrame:
    d = select(pd.read_csv(file), c_resid="TOTAL")
    d = d[d.geo.isin(codes)]
    out = pd.DataFrame({"year": d.TIME_PERIOD, "state": d.geo.map(codes), "nights": d.OBS_VALUE})
    return out.dropna().sort_values(["year", "state"])


def input_costs(file: pathlib.Path, years: list[int]) -> pd.DataFrame:
    """Compensation of employees (product "labour") and imported inputs of every buying product, million EUR."""
    d = pd.read_csv(file, usecols=["unit", "stk_flow", "prd_use", "prd_ava", "TIME_PERIOD", "OBS_VALUE"])
    names = {"CPA_" + p: p for p in PRODUCTS}
    d = d[(d.unit == "MIO_EUR") & d.TIME_PERIOD.between(*years) & d.prd_use.isin(names) & (d.OBS_VALUE.fillna(0) != 0)]
    d = d[((d.stk_flow == "IMP") & d.prd_ava.isin(names)) | ((d.stk_flow == "TOTAL") & (d.prd_ava == "D1"))]
    out = pd.DataFrame({"year": d.TIME_PERIOD, "product": d.prd_ava.map({**names, "D1": "labour"}), "use": d.prd_use.map(names),
                        "meur": d.OBS_VALUE})
    return out.sort_values(["year", "use", "product"])


def prices(folder: pathlib.Path, country: str, neighbour: str) -> pd.DataFrame:
    """Quarterly index series in long form: domestic producer prices `price:<product>`, import prices `import:<product>` of
    `neighbour` (few are published for small countries), consumer prices `hicp:<group>`, those of the euro area `area_hicp` and
    wages `wage` (labour cost index, wages and salaries, B to S, calendar and seasonally adjusted)."""
    read = lambda name: pd.read_csv(folder / f"economy-prices/{name}.csv", low_memory=False)
    code = {"C10-12": "C10-C12", "C13-15": "C13-C15", "C31_32": "C31_C32"}
    home, away = read(f"sts_inppd_q-{country}"), read("sts_inpi_q-area")
    home = select(home, unit="I21", s_adj="NSA")
    away = select(away, unit="I21", s_adj="NSA", geo=neighbour, indic_bt="PRC_IMP")
    consumer = pd.read_csv(folder / f"economy-eurostat/prc_hicp_midx-{country}.csv", low_memory=False)
    out = {}
    for p in PRODUCTS:
        rows = home[home.nace_r2 == code.get(p, p)]
        if len(rows):
            out[f"price:{p}"] = quarterly_series(rows)
        rows = away[away.cpa2_1 == f"CPA_{p}"]
        if len(rows):
            out[f"import:{p}"] = quarterly_series(rows)
    for name, group in {"all": "CP00", "food": "FOOD", "energy": "NRG", "goods": "IGD_NNRG", "services": "SERV"}.items():
        out[f"hicp:{name}"] = quarterly_series(consumer, unit="I15", coicop=group)
    out["area_hicp"] = quarterly_series(read("prc_hicp_midx-EA"), unit="I15", coicop="CP00", geo="EA20")
    out["wage"] = quarterly_series(read(f"lc_lci_r2_q-{country}"), unit="I20", s_adj="SCA", lcstruct="D11", nace_r2="B-S")
    out = {name: x.dropna() for name, x in out.items()}
    rows = [(q, name, v) for name, x in out.items() if len(x) > 40 for q, v in x.items()]  # short series ended long ago
    return pd.DataFrame(rows, columns=["quarter", "series", "value"])


def consumer_weights(file: pathlib.Path) -> pd.DataFrame:
    """Weights of the groups in the consumer price index of the last year, per mille."""
    d = pd.read_csv(file)
    d = d[d.TIME_PERIOD == d.TIME_PERIOD.max()].set_index("coicop").OBS_VALUE
    names = {"food": "FOOD", "energy": "NRG", "goods": "IGD_NNRG", "services": "SERV"}
    return pd.DataFrame([(k, d[c]) for k, c in names.items()], columns=["group", "weight"])


def states(folder: pathlib.Path, country: str, settings: dict) -> tuple[pd.DataFrame, pd.DataFrame, pd.DataFrame]:
    """Tables `states`, `state_sectors` and `state_persons` of the reference year."""
    year, codes = settings["year"], {s["nuts2"]: s["code"] for s in settings["state"]}
    read = lambda name: pd.read_csv(folder / f"{name}-{country}.csv")
    income = select(read("nama_10r_2hhinc"), unit="MIO_EUR", direct="BAL", na_item="B6N", TIME_PERIOD=year)
    invest = select(read("nama_10r_2gfcf"), sector="S1", currency="MIO_EUR", nace_r2="TOTAL", TIME_PERIOD=year)
    table = pd.DataFrame(settings["state"])
    table["income_meur"] = table.nuts2.map(income.set_index("geo").OBS_VALUE)
    table["investment_meur"] = table.nuts2.map(invest.set_index("geo").OBS_VALUE)
    pivot = lambda d: d.pivot_table(index="nace_r2", columns="geo", values="OBS_VALUE")[list(codes)]
    gva = pivot(select(read("nama_10r_3gva"), unit="CP_MEUR", TIME_PERIOD=year))
    persons = pivot(select(read("nama_10r_3empers"), unit="THS", wstatus="EMP", TIME_PERIOD=year))
    rows = []
    for name, letters in SECTIONS.items():
        g, e = gva.loc[name], persons.loc[name]
        if name == "B-E":  # industry without manufacturing
            g, e = g - gva.loc["C"], e - persons.loc["C"]
        rows += [(letters, codes[geo], g[geo], 1000 * e[geo]) for geo in codes]
    sectors = pd.DataFrame(rows, columns=["sections", "state", "value_added_meur", "persons"])
    local = select(read("sbs_r_nuts2021"), indic_sbs="EMP_LOC_NR", TIME_PERIOD=year)
    local = local.pivot_table(index="nace_r2", columns="geo", values="OBS_VALUE")
    rows = []
    for p in PRODUCTS:
        names = [p] if p in local.index else [f"{p[0]}{n:02d}" for n in ef.divisions(p)]
        if p == "D":
            names = ["D35"]
        for n in names:
            if n in local.index:
                rows += [(p, n, codes[geo], local.loc[n, geo], local.loc[n, country]) for geo in codes]
    return table, sectors, pd.DataFrame(rows, columns=["product", "division", "state", "persons", "country_persons"])


# Civil engineering in the procurement vocabulary: site preparation, bridges, tunnels, pipelines, roads, water works. Buildings
# (452, 4521, 4526), plants and installations are left out.
CIVIL_WORKS = ("4511", "4512", "4522", "4523", "4524")
LEGAL_FORM = re.compile(r"\s*(ges(ellschaft)?\.?\s?m\.?\s?b\.?\s?h\.?|g\.?\s?m\.?\s?b\.?\s?h\.?|ag|se)(\s?&\s?co\.?\s?kg)?\b\.?", re.IGNORECASE)


def builders(files: list[pathlib.Path]) -> pd.DataFrame:
    """Contractors of civil engineering works. Only names with the legal form of a corporation, so that no person is named; the
    most frequent spelling stands for all. One award of the sample may be a mistake of the code, so two are needed."""
    d = pd.concat([pd.read_csv(f, dtype=str) for f in files]).drop_duplicates(["notice", "contractor"])
    d = d[d.cpv.str[:4].isin(CIVIL_WORKS) & d.contractor.notna()]
    rows = []
    for name in d.contractor:
        form = None
        for form in LEGAL_FORM.finditer(name):
            pass
        if form is not None and form.start() > 2:
            # What follows the legal form is a branch or an address.
            rows.append((re.sub(r"[^a-z0-9]", "", name[: form.start()].lower()), name[: form.end()].strip()))
    r = pd.DataFrame(rows, columns=["key", "name"])
    counts = r.groupby("key").name.agg(awards="size", name=lambda s: s.value_counts().index[0])
    counts = counts[counts.awards >= 2]
    return counts.sort_values(["awards", "name"], ascending=[False, True]).reset_index()[["name", "awards"]]


def country_groups(file: pathlib.Path, euro: list[str]) -> pd.DataFrame:
    """Country codes and the group: the euro area, and the regions of the World Bank with the small ones together."""
    names = {"Europe & Central Asia": "europe", "North America": "north_america", "East Asia & Pacific": "east_asia"}
    rows = [
        (c["iso2Code"], c["id"], "euro_area" if c["iso2Code"] in euro else names.get(c["region"]["value"].strip(), "others"))
        for c in json.loads(file.read_text())[1]
        if c["region"]["value"] != "Aggregates"
    ]
    return pd.DataFrame(rows, columns=["iso2", "iso3", "group"]).sort_values("iso2")


def partners(exports: pathlib.Path, growth: pathlib.Path, groups: pd.DataFrame) -> tuple[pd.DataFrame, pd.DataFrame]:
    """Exports by product of the input-output table and group, and the growth of the groups."""
    d = pd.read_csv(exports, dtype={"product": str}, keep_default_na=False)
    d = d.rename(columns={"partner": "iso2"}).merge(groups, on="iso2")
    digits = {f"{n:02d}": p for p in PRODUCTS for n in ef.divisions(p)}
    d["io"] = d["product"].map(digits)
    d["meur"] = pd.to_numeric(d.OBS_VALUE) / 1e6
    table = d.dropna(subset="io").groupby(["TIME_PERIOD", "io", "group"], as_index=False).meur.sum()
    table.columns = ["year", "product", "group", "meur"]
    with zipfile.ZipFile(growth) as z:
        name = next(n for n in z.namelist() if n.startswith("API_"))
        g = pd.read_csv(io.BytesIO(z.read(name)), skiprows=4).set_index("Country Code")
    g = g[[c for c in g.columns if c.isdigit()]].rename(columns=int)
    weight = d.groupby(["iso3", "TIME_PERIOD"]).meur.sum().unstack()
    of = groups.set_index("iso3").group
    rows = []
    # Seven years before the first exports take the weights of that year.
    for year in (y for y in g.columns if y >= weight.columns.min() - 7):
        w = weight[min(max(year - 1, weight.columns.min()), weight.columns.max())]
        v = pd.DataFrame({"w": w, "g": g[year].reindex(w.index)}).dropna()
        for group, x in v.groupby(of.reindex(v.index)):
            # Late years lack countries: a group needs nine tenths of its weight.
            if x.w.sum() >= 0.9 * w[of.reindex(w.index) == group].sum():
                rows.append((year, group, (x.w * x.g).sum() / x.w.sum()))
    return table, pd.DataFrame(rows, columns=["year", "group", "growth"])


WATER_BRANCHES = {
    "C": ["C"],
    "C10_C11": ["C10-C12"],
    "C13-C15": ["C13-C15"],
    "C17": ["C17"],
    "C19-C21": ["C19", "C20", "C21"],
    "C24": ["C24"],
    "C29_C30": ["C29_C30"],
}


def industry_water(use: pathlib.Path, accounts: pathlib.Path) -> pd.DataFrame:
    """Water use (public and own supply) and value added at prices of 2020; the parts of a branch are added up, which is only
    approximately right for chained volumes. Years without one of the numbers or with a zero are left out."""
    w = pd.read_csv(use).pivot_table(index=["geo", "TIME_PERIOD", "nace_r2"], columns="wat_proc", values="OBS_VALUE")
    v = pd.read_csv(accounts).pivot_table(index=["geo", "TIME_PERIOD"], columns="nace_r2", values="OBS_VALUE")
    rows = []
    for (geo, year, branch), x in w.dropna().iterrows():
        if branch not in WATER_BRANCHES or (geo, year) not in v.index:
            continue
        value = v.loc[(geo, year), WATER_BRANCHES[branch]].sum(skipna=False)
        water = x.PWS + x.SOWS
        if value > 0 and water > 0:
            rows.append((geo, branch, year, water, value))
    return pd.DataFrame(rows, columns=["country", "branch", "year", "water", "value"]).sort_values(["country", "branch", "year"])


def long_gdp(file: pathlib.Path, first: int, rows: int) -> pd.DataFrame:
    """GDP per head (international dollars of 2011) and population (thousands) of the countries with at least `rows` years since `first`."""
    d = pd.read_excel(file, sheet_name="Full data")
    d = d[(d.year >= first) & d.gdppc.notna()]
    d = d[d.groupby("countrycode").year.transform("count") >= rows]
    return d[["countrycode", "year", "gdppc", "pop"]].rename(columns={"countrycode": "country", "pop": "population"})


def firm_ratios(file: pathlib.Path) -> pd.DataFrame:
    """Quartiles of the balance-sheet ratios of all sizes, mean of the last three years, percent."""
    d = pd.read_excel(file, header=8)
    years = list(range(2020, 2025))
    d.columns = ["section", "ratio", "size", "quantile", *years]
    d[["section", "ratio", "size", "quantile"]] = d[["section", "ratio", "size", "quantile"]].ffill()
    d = d[d["size"] == "insgesamt"]
    d["value"] = d[years[-3:]].apply(pd.to_numeric, errors="coerce").mean(axis=1)
    rows = []
    for start, code in OENB_SECTIONS.items():
        for name, title in OENB_RATIOS.items():
            q = d[d.section.str.startswith(start) & (d.ratio == title)].set_index("quantile").value
            rows.append((code, name, q["Unteres Quartil"], q["Median"], q["Oberes Quartil"]))
    return pd.DataFrame(rows, columns=["section", "ratio", "lower", "median", "upper"])


def water_prices(eurostat: pathlib.Path, extra: pathlib.Path, code: str) -> pd.DataFrame:
    """Prices of water supply, sewerage and what they buy over the price of GDP, 2010 = 1, by year; `gdp` and `gdp_hour` are volumes."""
    a = pd.read_csv(eurostat / f"nama_10_a64-{code}.csv")
    hours = pd.read_csv(eurostat / f"nama_10_a64_e-{code}.csv")

    def account(industry: str, item: str, unit: str) -> pd.Series:
        return a[(a.nace_r2 == industry) & (a.na_item == item) & (a.unit == unit)].set_index("TIME_PERIOD").OBS_VALUE

    def worked(item: str) -> pd.Series:
        return hours[(hours.nace_r2 == "TOTAL") & (hours.na_item == item) & (hours.unit == "THS_HW")].set_index("TIME_PERIOD").OBS_VALUE

    price = lambda industry: account(industry, "P1", "CP_MEUR") / account(industry, "P1", "CLV20_MEUR")
    g = pd.read_csv(extra / f"nama_10_gdp-{code}.csv")
    g = g[g.na_item == "B1GQ"].pivot_table(index="TIME_PERIOD", columns="unit", values="OBS_VALUE")
    fees = pd.read_csv(extra / f"prc_hicp_aind-{code}.csv").pivot(index="TIME_PERIOD", columns="coicop", values="OBS_VALUE")
    d = pd.DataFrame({
        "wage": account("TOTAL", "D1", "CP_MEUR") / worked("SAL_DC"),
        "construction": price("F"),
        "materials": price("C"),
        "electricity": fees.CP0451,
        "supply": price("E36"),
        "fee_water": fees.CP0441,
        "fee_sewage": fees.CP0443,
    }).div(g.PD20_EUR, axis=0)
    d["gdp"], d["gdp_hour"] = g.CLV20_MEUR, g.CLV20_MEUR / worked("EMP_DC")
    d = d / d.loc[2010]
    d["capital_share"] = account("E36", "P51C", "CP_MEUR") / account("E36", "P1", "CP_MEUR")
    return d.dropna(how="any").rename_axis("year").reset_index()


def outlook(file: pathlib.Path, sheet: str) -> pd.DataFrame:
    """Potential growth and population growth by year, percent (Ageing Report, baseline)."""
    a = pd.read_excel(file, sheet_name=sheet, header=None)
    label = a[1].astype(str).str.strip()
    row = lambda name: a[label == name].iloc[0]
    years = next(a.iloc[k] for k in range(20) if (pd.to_numeric(a.iloc[k, 3:], errors="coerce").between(2000, 2100)).sum() > 30)
    growth, people = row("Potential GDP (growth rate)"), row("Population (million)")
    rows, before = [], None
    for c in a.columns[3:]:
        year, n = pd.to_numeric(years[c], errors="coerce"), pd.to_numeric(people[c], errors="coerce")
        if not (2000 < year < 2101) or not np.isfinite(n):
            continue
        rows.append((int(year), float(growth[c]), 100 * (n / before - 1) if before else np.nan))
        before = n
    d = pd.DataFrame(rows, columns=["year", "potential_growth", "population_growth"])
    return d.bfill()


def unit_states(zones: pathlib.Path, places: pathlib.Path) -> pd.DataFrame:
    """Persons and workplaces of every unit by state: the employees of a municipality follow its people over the units."""
    z = pd.read_csv(zones, dtype={"zone": str, "country": str})
    z = z[z.country.isna() & z.unit.ge(0)]
    g = pd.read_csv(places, sep=";", dtype=str)
    g = g[g.JAHR == g.JAHR.max()].set_index("GCD")
    jobs = pd.to_numeric(g.BESCH_AST.str.replace(",", "."), errors="coerce")
    z = z.assign(share=z.persons / z.groupby("zone").persons.transform("sum"), jobs=z.zone.map(jobs))
    missing = z[z.jobs.isna()].zone.unique()
    if len(missing):
        print(f"unit_states: no workplaces for municipalities {', '.join(missing)}")
    z["workplaces"], z["state"] = (z.share * z.jobs).fillna(0.0), z.zone.str[0].astype(int)
    d = z.groupby(["unit", "state"])[["persons", "workplaces"]].sum().reset_index()
    return d[d.persons + d.workplaces > 0].round(1)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("country", help="folder in regions/ and data/processed/")
    parser.add_argument("--package", type=pathlib.Path, help="package with demand/unit-zones-*.csv (default data/export/<country>)")
    parser.add_argument("--units", type=pathlib.Path, help="write only the table of the units by state of --package to this file")
    parser.add_argument("--keep-firms", action="store_true", help="keep existing firm tables (the entity register is large)")
    args = parser.parse_args()
    settings = tomllib.loads((ROOT / "regions" / args.country / "economy_tables.toml").read_text())
    raw, code = ROOT / "data/raw", settings["country"]
    package = args.package or ROOT / "data/export" / args.country
    if args.units:
        table = unit_states(max(package.glob("demand/unit-zones-*.csv")),
                            raw / "economy-statistik-austria/OGDEXT_AEST_GEMTAB_1.csv")
        args.units.parent.mkdir(parents=True, exist_ok=True)
        table.to_csv(args.units, index=False)
        return
    out = ROOT / "data/processed" / args.country / "economy/inputs"
    out.mkdir(parents=True, exist_ok=True)
    eurostat = raw / "economy-eurostat"

    def write(name: str, table: pd.DataFrame, digits: int = 4) -> None:
        table.round(digits).to_csv(out / name, index=False)
        print(f"{name}: {len(table)} rows")

    flows, totals = input_output(eurostat / f"naio_10_cp1700-{code}.csv", settings["io_years"])
    write("io.csv", flows, 3)
    write("io_totals.csv", totals, 3)
    write("io_costs.csv", input_costs(eurostat / f"naio_10_cp1700-{code}.csv", settings["io_years"]), 3)
    write("prices.csv", prices(raw, code, settings["import_price_country"]), 3)
    write("consumer_weights.csv", consumer_weights(raw / f"economy-prices/prc_hicp_inw-{code}.csv"), 2)
    for name, table in zip(("states.csv", "state_sectors.csv", "state_persons.csv"), states(eurostat, code, settings)):
        write(name, table)
    write("quarterly.csv", quarterly(eurostat, code, settings["quarter_first"]).rename_axis("quarter").reset_index(), 3)
    codes = {s["nuts2"]: s["code"] for s in settings["state"]}
    write("state_growth.csv", state_growth(eurostat / f"nama_10r_3gva-{code}.csv", code, codes), 2)
    write("state_nights.csv", state_nights(raw / f"economy-regional/tour_occ_nin2-{code}.csv", codes), 0)
    write("builders.csv", builders(sorted((raw / "economy-links").glob("awards-*.csv"))), 0)
    world = raw / "economy-world"
    groups = country_groups(world / "countries.json", settings["euro_area"])
    write("country_groups.csv", groups)
    for name, table in zip(("partner_exports.csv", "partner_growth.csv"),
                           partners(world / "exports-AT.csv", world / "gdp-growth.zip", groups)):
        write(name, table, 3)
    water = raw / "economy-water"
    write("industry_water.csv", industry_water(water / "env_wat_ind.csv", water / "nama_10_a64-water.csv"), 3)
    write("water_prices.csv", water_prices(eurostat, raw / "economy-watercosts", code), 5)
    write("long_gdp.csv", long_gdp(raw / "economy-maddison/mpd2023_web.xlsx", 1850, 150), 1)
    write("trend.csv", outlook(raw / "economy-outlook/ageing-report-2027-country-fiches.xlsx", settings["outlook_sheet"]))
    write("firm_ratios.csv", firm_ratios(raw / "economy-oenb/jahresabschluss-abschnitte.xlsx"), 3)
    if args.keep_firms and (out / "firms.csv").exists():
        return
    rates = ef.Rates(eurostat / "ert_bil_eur_a.csv")
    everyone = ef.companies(raw, rates)
    big = everyone[(everyone.usd >= 1e9) & everyone.ok & everyone.group & everyone.label.notna()]
    write("world_companies.csv", pd.DataFrame({"name": big.label, "country": big.iso, "product": big["product"],
                                               "revenue_meur": big.meur.round(1), "year": big.year.astype(int),
                                               "employees": big.employees, "flag": big.flag, "source": big.source}))
    entities = ef.register(raw, code, PRODUCTS)
    people = pd.read_csv(raw / "economy-wikidata/firms.csv", usecols=["c", "lei"]).dropna().drop_duplicates("c")
    leis = people.assign(id=people.c.str.rsplit("/", n=1).str[1]).set_index("id").lei
    totals = totals[totals.year == settings["year"]].set_index("product").output_meur
    sizes = ef.structure(raw, code, PRODUCTS, settings["year"])
    firms = ef.national_firms(everyone, entities, sizes, totals, settings, ef.employees(raw / "economy-wikidata"), leis)
    write("firms.csv", firms, 6)
    print(firms.groupby("basis").agg(firms=("id", "size"), share=("share", "sum")).to_string())


if __name__ == "__main__":
    main()
