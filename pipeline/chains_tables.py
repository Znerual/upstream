"""Input tables of the supply chains of the economic model (docs/modules/economy.md, sections 2a, 3c and 6b) from the raw folders.

Converts formats and joins codes only; every estimate is made by `upstream-cli economy` and the examples `economy2_trade`,
`economy2_foreign` and `economy2_chains`. Writes into `data/processed/<country>/economy/inputs/` (or `--inputs DIR`):

state_trade.csv          trade between the states by group of products, million EUR (PBL, trade between NUTS 2 regions of 2013)
state_freight.csv        tonnes loaded and unloaded by state and type of goods, national road transport (Eurostat), mean of the years
partner_imports.csv      imports of goods by product, group of partners and year, million EUR (Eurostat Comext)
firm_sizes.csv           enterprises with 250 and more persons by product: number and share of the turnover (Eurostat sbs_sc_ovw)
industry_output.csv      production index of mining, manufacturing and energy by product and quarter (Eurostat sts_inpr_q)
io_imports.csv           imported flows between the products and to final demand of the reference year (Eurostat naio_10_cp1700)
offline/state_tables.csv regional tables of the states (Rokicki et al. 2021, as distributed with Zenodo 7765776): output, sales to
                         the other states and abroad by product; own and other states' inputs by user. Offline only, never shipped.

Usage: uv run --project pipeline --with openpyxl python -I pipeline/chains_tables.py austria [--inputs DIR] [--raw DIR]
"""

import argparse
import io
import pathlib
import sys
import tomllib
import zipfile

import pandas as pd

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import chains_download as cd
import economy_tables as et

ROOT = pathlib.Path(__file__).resolve().parents[1]
# Sheets of the trade file of PBL and the section letters of their products. K and L are one sheet twice in the file.
TRADE_SHEETS = {"A": "A", "B-E": "BCDE", "F": "F", "G-I": "GHI", "J": "J", "K": "KL", "M_N": "MN", "O-Q": "OPQ", "R-U": "RST"}
# Types of goods of NST 2007 and the products that they hold (the classification follows the CPA).
NST = {"GT01": ["A01", "A02", "A03"], "GT03": ["B"], "GT04": ["C10-12"], "GT05": ["C13-15"], "GT06": ["C16", "C17", "C18"],
       "GT07": ["C19"], "GT08": ["C20", "C21", "C22"], "GT09": ["C23"], "GT10": ["C24", "C25"], "GT11": ["C26", "C27", "C28"],
       "GT12": ["C29", "C30"], "GT13": ["C31_32"]}
# The 56 sectors of the regional tables in the order of their rows; "+" joins products of the model.
TABLE_SECTORS = ["A01", "A02", "A03", "B", "C10-12", "C13-15", "C16", "C17", "C18", "C19", "C20", "C21", "C22", "C23", "C24", "C25",
                 "C26", "C27", "C28", "C29", "C30", "C31_32", "C33", "D", "E36", "E37-39", "F", "G45+G46+G47", "H49", "H50", "H51",
                 "H52", "H53", "I", "J58", "J59_60", "J61", "J62_63", "K64", "K65", "K66", "L68B+L68A", "M69_70", "M71", "M72", "M73",
                 "M74_75", "N77", "N78", "N79", "N80-82", "O", "P", "Q86", "Q87_88", "R90-92+R93+S94+S95+S96+T"]


def state_trade(archive: zipfile.ZipFile, codes: dict[str, int]) -> pd.DataFrame:
    """Flows between the states of the country in the trade file of PBL, long format."""
    import openpyxl

    book = openpyxl.load_workbook(io.BytesIO(archive.read("Code/REGIO/Trade Data EU 2013 ref.xlsx")), read_only=True, data_only=True)
    rows = []
    for sheet, letters in TRADE_SHEETS.items():
        table = list(book[sheet].iter_rows(values_only=True))
        column = {name: k for k, name in enumerate(table[0]) if name in codes}
        for line in table[1:]:
            if line[0] in codes:
                rows += [(letters, codes[line[0]], codes[to], float(line[k])) for to, k in column.items()]
    out = pd.DataFrame(rows, columns=["products", "from", "to", "meur"])
    if out.meur.isna().any() or len(out) != len(TRADE_SHEETS) * len(codes) ** 2:
        raise ValueError("trade file: cells of the states missing")
    return out


def state_freight(folder: pathlib.Path, codes: dict[str, int], years: tuple[int, int]) -> pd.DataFrame:
    """Mean tonnes loaded and unloaded by state and type of goods, thousand tonnes a year."""
    parts = []
    for side, name in (("loaded_kt", "road_go_na_rl3g"), ("unloaded_kt", "road_go_na_ru3g")):
        t = pd.read_csv(next(folder.glob(f"{name}-*.csv")))
        t = t[t.geo.isin(codes) & t.nst07.isin(NST) & t.TIME_PERIOD.between(*years)]
        t = t.assign(state=t.geo.map(codes)).groupby(["nst07", "state"]).OBS_VALUE.mean().rename(side)
        parts.append(t)
    out = pd.concat(parts, axis=1).reset_index()
    out.insert(1, "products", out.nst07.map(lambda g: "+".join(NST[g])))
    return out


def state_tables(archive: zipfile.ZipFile, codes: dict[str, int]) -> pd.DataFrame:
    """Rows `state,product,item,meur` of the regional tables: output, sold_states, sold_abroad by product; inputs_own,
    inputs_states, inputs_abroad by using product."""
    rows = []
    for region, state in codes.items():
        t = pd.read_csv(io.BytesIO(archive.read(f"Code/Technical validation/Austria/{region}.csv")), index_col=0)
        t = t.loc[:, ~t.columns.str.startswith("Unnamed")]
        n = len(TABLE_SECTORS)
        for k, product in enumerate(TABLE_SECTORS):
            line, column = t.iloc[k], t.iloc[:, k]
            for item, value in (("output", line["Total"]), ("sold_states", line["61 EXPROC"]), ("sold_abroad", line["60 EXPROW"]),
                                ("inputs_own", column.iloc[:n].sum()), ("inputs_states", column["71 ROCimp"]),
                                ("inputs_abroad", column["70 ROWimp"])):
                rows.append((state, product, item, float(value)))
    return pd.DataFrame(rows, columns=["state", "product", "item", "meur"])


def partner_imports(file: pathlib.Path, groups: pd.DataFrame) -> pd.DataFrame:
    """Imports of goods by product of the model, group of partners and year, million EUR (as `economy_tables.partners`)."""
    t = pd.read_csv(file, dtype={"product": str}, keep_default_na=False)
    t["OBS_VALUE"] = pd.to_numeric(t.OBS_VALUE)
    group = groups.set_index("iso2").group
    division = {f"{d:02d}": p for p in et.PRODUCTS for d in et.ef.divisions(p)}
    # Greece is GR in the trade statistics of Eurostat as in the table of the groups; unknown partners and aggregates are left out.
    t = t.assign(group=t.partner.map(group), product=t["product"].map(division)).dropna(subset=["group", "product"])
    out = t.groupby(["TIME_PERIOD", "product", "group"]).OBS_VALUE.sum().div(1e6).reset_index()
    return out.rename(columns={"TIME_PERIOD": "year", "OBS_VALUE": "meur"})


def io_imports(file: pathlib.Path, year: int) -> pd.DataFrame:
    """Imported flows of the symmetric table: product, use (product or final use), million EUR."""
    t = pd.read_csv(file)
    t = t[(t.stk_flow == "IMP") & (t.unit == "MIO_EUR") & (t.TIME_PERIOD == year)]
    code = {f"CPA_{p}": p for p in et.PRODUCTS}
    use = code | et.FINAL
    t = t.assign(product=t.prd_ava.map(code), use=t.prd_use.map(use)).dropna(subset=["product", "use"])
    out = t.groupby(["product", "use"]).OBS_VALUE.sum().reset_index().rename(columns={"OBS_VALUE": "meur"})
    return out[out.meur != 0]


def industry_output(file: pathlib.Path) -> pd.DataFrame:
    """Production index of mining, the manufacturing divisions and energy by quarter, seasonally adjusted (Eurostat sts_inpr_q)."""
    t = pd.read_csv(file)
    code = {p.replace("-", "-C") if p.startswith("C") and "-" in p else p.replace("_", "_C"): p
            for p in et.PRODUCTS if p[0] in "BCD"}
    t = t[(t.s_adj == "SCA") & (t.unit == "I21") & t.nace_r2.isin(code)].dropna(subset=["OBS_VALUE"])
    out = pd.DataFrame({"quarter": t.TIME_PERIOD.str.replace("-", ""), "product": t.nace_r2.map(code), "index": t.OBS_VALUE})
    return out.sort_values(["product", "quarter"])


def divisions(product: str) -> list[str]:
    """NACE divisions of a product of the table: C10-12 gives C10, C11, C12; J59_60 gives J59, J60; B gives B."""
    letter, rest = product[0], product[1:].rstrip("AB")
    if not rest:
        return [letter]
    if "-" in rest:
        first, last = rest.split("-")
        return [f"{letter}{k}" for k in range(int(first), int(last) + 1)]
    return [letter + part for part in rest.split("_")]


def firm_sizes(file: pathlib.Path, year: int) -> pd.DataFrame:
    """Enterprises with 250 and more persons by product: their number and their share of the turnover (Eurostat sbs_sc_ovw)."""
    t = pd.read_csv(file)
    t = t[(t.TIME_PERIOD == year) & t.indic_sbs.isin(["ENT_NR", "NETTUR_MEUR"]) & t.size_emp.isin(["GE250", "TOTAL"])]
    value = t.set_index(["nace_r2", "indic_sbs", "size_emp"]).OBS_VALUE.dropna()
    rows = []
    for product in et.PRODUCTS:
        keys = [(d, i, z) for d in divisions(product) for i in ("ENT_NR", "NETTUR_MEUR") for z in ("GE250", "TOTAL")]
        # A product with a confidential or missing division is left out: no large firms are made up for it.
        if any(k not in value.index for k in keys):
            continue
        total = {(i, z): sum(value[d, i, z] for d in divisions(product)) for _, i, z in keys}
        if total["NETTUR_MEUR", "TOTAL"] > 0:
            share = total["NETTUR_MEUR", "GE250"] / total["NETTUR_MEUR", "TOTAL"]
            rows.append((product, int(total["ENT_NR", "GE250"]), round(min(share, 1.0), 4)))
    return pd.DataFrame(rows, columns=["product", "large_firms", "large_share"])


def stock_days(file: pathlib.Path, years: tuple[int, int]) -> pd.DataFrame:
    """Days of turnover that an industry holds as stocks, by product: 365 times the mean of the stocks at the beginning and the end
    of the year over the turnover, summed over `years` (Annual Business Survey of the United Kingdom). This is the measure of
    Pichler et al. (2022, Journal of Economic Dynamics and Control 144, appendix B). Column `from`: all divisions of the product,
    those with figures in every year, the section of the product, or, for a service that the survey does not cover, all services
    it covers (as in the paper). Agriculture is not covered and left out."""
    import openpyxl

    sums: dict[str, list[float]] = {}
    book = openpyxl.load_workbook(file, read_only=True, data_only=True)
    for sheet in book.worksheets:
        if not sheet.title.startswith("Section "):
            continue
        letter = sheet.title.split()[1]
        for code, _, year, _, turnover, *_, end, begin in sheet.iter_rows(min_row=9, max_col=12, values_only=True):
            code = str(code).strip().removesuffix(" (part)")
            key = letter + code if len(code) == 2 and code.isdigit() else code if code == letter else None
            numbers = all(isinstance(x, (int, float)) for x in (turnover, end, begin))
            if key and numbers and years[0] <= int(year) <= years[1]:
                total = sums.setdefault(key, [0.0, 0.0, 0])
                total[0] += turnover
                total[1] += (end + begin) / 2
                total[2] += 1
    count = years[1] - years[0] + 1
    whole = {k: v for k, v in sums.items() if v[2] == count and v[0] > 0}

    def days(parts: list[list[float]]) -> float:
        return round(365 * sum(v[1] for v in parts) / sum(v[0] for v in parts), 1)

    services = [v for k, v in whole.items() if len(k) == 1 and k >= "H"]
    rows = []
    for product in et.PRODUCTS:
        own = divisions(product)
        parts = [whole[d] for d in own if d in whole]
        if product[0] == "A":
            continue
        if parts:
            rows.append((product, days(parts), "divisions" if len(parts) == len(own) else "part of the divisions"))
        elif product[0] in whole:
            rows.append((product, days([whole[product[0]]]), "section"))
        elif product[0] >= "H":
            rows.append((product, days(services), "all services"))
    return pd.DataFrame(rows, columns=["product", "days", "from"])


#: NAICS 2017 industries of the Annual Survey of Manufactures behind every product of manufacturing. C33 (repair and installation
#: of machinery) is no manufacturing industry in NAICS and has no row.
MATERIALS = {
    "C10-12": ["311", "312"], "C13-15": ["313", "314", "315", "316"], "C16": ["321"], "C17": ["322"], "C18": ["323"],
    "C19": ["324"], "C20": ["3251", "3252", "3253", "3255", "3256", "3259"], "C21": ["3254"], "C22": ["326"], "C23": ["327"],
    "C24": ["331"], "C25": ["332"], "C26": ["334"], "C27": ["335"], "C28": ["333"], "C29": ["3361", "3362", "3363"],
    "C30": ["3364", "3365", "3366", "3369"], "C31_32": ["337", "339"],
}  # fmt: skip


def materials_days(archive: pathlib.Path, years: tuple[int, int]) -> pd.DataFrame:
    """Days that the stock of materials of a manufacturing industry lasts, by product: 365 times the mean of the inventories of
    materials and supplies at the beginning and the end of the year over the cost of materials, parts, containers and
    packaging, summed over `years` and over the industries of the product (Annual Survey of Manufactures of the United States,
    table AM1831BASIC01, national rows). Finished goods and work in process are not counted: they do not help when an input
    is missing."""
    with zipfile.ZipFile(archive) as z, z.open(z.namelist()[0]) as f:
        table = pd.read_csv(f, sep="|", dtype=str)
    table = table.rename(columns={table.columns[0]: table.columns[0].lstrip("#")})
    table = table[(table.GEOTYPE == "01") & table.YEAR.astype(int).between(*years)]
    figures = table[["INVMATB", "INVMATE", "CSTMPRT"]].apply(pd.to_numeric, errors="coerce")
    table = table.assign(stock=(figures.INVMATB + figures.INVMATE) / 2, used=figures.CSTMPRT).dropna(subset=["stock", "used"])
    count = years[1] - years[0] + 1
    rows = []
    for product, industries in MATERIALS.items():
        part = table[table.NAICS2017.isin(industries)]
        if len(part) != count * len(industries):
            raise SystemExit(f"materials stocks: {product} has {len(part)} of {count * len(industries)} rows")
        rows.append((product, round(365 * part.stock.sum() / part.used.sum(), 1), "+".join(industries)))
    return pd.DataFrame(rows, columns=["product", "days", "naics"])


#: Industries of the ratings (WIOD release 2016) that are no product of the table by their code: the code or prefix that is.
RATED = {
    "C10-C12": "C10-12", "C13-C15": "C13-15", "C31_C32": "C31_32", "D35": "D", "E37-E39": "E37-39", "J59_J60": "J59_60",
    "J62_J63": "J62_63", "L68": "L68", "M69_M70": "M69_70", "M74_M75": "M74_75", "O84": "O", "P85": "P", "R_S": "R",
}  # fmt: skip


def input_ratings(archive: pathlib.Path, inputs: str) -> pd.DataFrame:
    """Which inputs an industry needs to produce, as rated by industry analysts of IHS Markit for Pichler, Pangallo, del
    Rio-Chanona, Lafond and Farmer (2022): 1 critical, 0.5 important, 0 not critical; an input without a rating is left out. Rows: the industry by the
    code or prefix of its products, the input likewise, the rating. Only inputs of the sections `inputs` are kept, since
    the solver takes no other input for critical. The matrix has the inputs in rows and the industries in columns; the
    industries R_S are written twice, as R and as S, and N stands for N77 to N82 as a prefix."""
    with zipfile.ZipFile(archive) as z, z.open("covid19inputoutput/data/IHS_matrices_processed/IHS_Markit_results_compact.csv") as f:
        matrix = pd.read_csv(f, index_col=0)

    def codes(name: str) -> list[str]:
        return ["R", "S"] if name == "R_S" else [RATED.get(name, name)]

    rows = []
    for industry in matrix.columns:
        for supplier, rating in matrix[industry].items():
            if supplier[0] in inputs and pd.notna(rating):
                rows += [(k, codes(supplier)[0], rating) for k in codes(industry)]
    return pd.DataFrame(rows, columns=["industry", "input", "rating"])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("country")
    parser.add_argument("--inputs", type=pathlib.Path)
    parser.add_argument("--raw", type=pathlib.Path, help="root of raw folders that are not yet in data/raw")
    args = parser.parse_args()
    settings = tomllib.loads((ROOT / "regions" / args.country / "economy_tables.toml").read_text())
    inputs = args.inputs or ROOT / "data/processed" / args.country / "economy/inputs"
    (inputs / "offline").mkdir(parents=True, exist_ok=True)
    codes = {s["nuts2"]: s["code"] for s in settings["state"]}

    def write(name: str, table: pd.DataFrame) -> None:
        table.to_csv(inputs / name, index=False, float_format="%.4f")
        print(f"{name}: {len(table)} rows")

    with zipfile.ZipFile(cd.raw_folder("economy-regional-trade", args.raw) / "compress.zip") as archive:
        write("state_trade.csv", state_trade(archive, codes))
        write("offline/state_tables.csv", state_tables(archive, codes))
    eurostat = ROOT / "data/raw/economy-eurostat"
    write("state_freight.csv", state_freight(eurostat, codes, (2008, 2025)))
    imports = cd.raw_folder("economy-world", args.raw) / "imports-AT.csv"
    if not imports.exists():
        imports = (args.raw or ROOT / "data/logs/chains/raw") / "economy-world" / "imports-AT.csv"
    write("partner_imports.csv", partner_imports(imports, pd.read_csv(inputs / "country_groups.csv")))
    stocks = cd.raw_folder("economy-stocks", args.raw) / "abssectionsas.xlsx"
    if stocks.exists():
        write("stock_days.csv", stock_days(stocks, (2015, 2019)))
    materials = cd.raw_folder("economy-materials", args.raw) / "AM1831BASIC01.zip"
    if materials.exists():
        write("materials_days.csv", materials_days(materials, (2018, 2019)))
    ratings = cd.raw_folder("economy-criticality", args.raw) / "covid19inputoutput.zip"
    if ratings.exists():
        write("input_ratings.csv", input_ratings(ratings, "ABCDE"))
    write("firm_sizes.csv", firm_sizes(eurostat / f"sbs_sc_ovw-{settings['country']}.csv", 2022))
    write("industry_output.csv", industry_output(eurostat / f"sts_inpr_q-{settings['country']}.csv"))
    write("io_imports.csv", io_imports(eurostat / f"naio_10_cp1700-{settings['country']}.csv", settings["year"]))


if __name__ == "__main__":
    main()
