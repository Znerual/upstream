"""Companies of a country and of the world from open registers, for the economy tables (economy_tables.py).

Sources: Wikidata (CC0), GLEIF (CC0), US SEC XBRL frames (public domain), the industry codes of the register numbers of
Statistik Austria (CC BY 4.0) and Eurostat structural business statistics (CC BY 4.0). The ESEF reports stay out: the rights
in them are not cleared (docs/research/economy-data.md). Everything here is conversion and matching; no result of the game is
computed. Natural persons are left out: a register entry enters only with the legal form of a capital company or cooperative.
"""

import json
import pathlib
import re
import zipfile

import numpy as np
import pandas as pd

# US standard industrial classification to the 64 products, first match wins.
SIC = [(100, 999, "A01"), (1000, 1499, "B"), (1500, 1799, "F"), (2000, 2199, "C10-12"), (2200, 2399, "C13-15"),
       (2400, 2499, "C16"), (2500, 2599, "C31_32"), (2600, 2699, "C17"), (2700, 2799, "J58"), (2830, 2839, "C21"),
       (2800, 2899, "C20"), (2900, 2999, "C19"), (3000, 3099, "C22"), (3100, 3199, "C13-15"), (3200, 3299, "C23"),
       (3300, 3399, "C24"), (3400, 3499, "C25"), (3570, 3579, "C26"), (3500, 3599, "C28"), (3660, 3679, "C26"),
       (3600, 3699, "C27"), (3710, 3716, "C29"), (3700, 3799, "C30"), (3840, 3859, "C31_32"), (3800, 3899, "C26"),
       (3900, 3999, "C31_32"), (4500, 4599, "H51"), (4400, 4499, "H50"), (4000, 4299, "H49"), (4600, 4699, "H49"),
       (4700, 4799, "H52"), (4800, 4899, "J61"), (4940, 4949, "E36"), (4950, 4959, "E37-39"), (4900, 4999, "D"),
       (5500, 5599, "G45"), (5010, 5015, "G45"), (5000, 5199, "G46"), (5810, 5819, "I"), (5200, 5999, "G47"),
       (6300, 6411, "K65"), (6200, 6299, "K66"), (6500, 6599, "L68B"), (6798, 6798, "L68B"), (6000, 6799, "K64"),
       (7000, 7099, "I"), (7370, 7379, "J62_63"), (7810, 7849, "J59_60"), (7310, 7319, "M73"), (7350, 7359, "N77"),
       (7360, 7369, "N78"), (7500, 7599, "N77"), (7300, 7399, "N80-82"), (7900, 7999, "R93"), (8000, 8099, "Q86"),
       (8200, 8299, "P"), (8710, 8719, "M71"), (8730, 8739, "M72"), (8700, 8799, "M69_70")]

# Words of the Wikidata industry or type to the 64 products, first match wins (rough).
WORDS = [("C29", "automotive|automobile|motor vehicle|car manufactur|auto part"),
         ("C30", "aerospace|aircraft|shipbuild|rolling stock|defen[cs]e|arms ind|rail vehicle"),
         ("C21", "pharma|biotech|drug"),
         ("C26", "semiconductor|electronics|computer hardware|consumer electr|telecommunications equip|integrated circuit"),
         ("C27", "electrical|electrotech|battery|home appliance"), ("C19", "refin"),
         ("B", "petroleum|oil and gas|oil ind|mining|coal|natural gas ind|extraction|fossil"),
         ("D", "electric|energy|power|utilit|gas supply|heating"), ("C20", "chemi|cosmetic|personal care|fertili"),
         ("C24", "steel|metallurg|alumin|iron|metal ind|copper"), ("C25", "metalwork|metal product|weapon|firearm"),
         ("C28", "machin|mechanical eng|elevator|tool"),
         ("C23", "cement|glass|ceramic|building material|construction material"),
         ("C10-12", "food|beverage|brew|tobacco|dairy|meat|drink|confection|wine|sugar"),
         ("C13-15", "textile|clothing|fashion|apparel|footwear|shoe|luxury|leather"), ("C17", "paper|pulp|packag"),
         ("C16", "wood|timber"), ("C22", "plastic|rubber|tire|tyre"),
         ("C31_32", "furniture|toy|medical (device|technol|equip)|jewel|sport.*good"), ("K65", "insur"),
         ("K64", "bank|financ|investment|holding|asset manag|private equity|venture"),
         ("G47", "retail|supermarket|e-commerce|department store|online shop|convenience"),
         ("G46", "wholesale|trading|distribut|commodity|trade"), ("J61", "telecom|mobile network"),
         ("J62_63", "software|information tech|internet|cloud|it serv|consulting.*tech|data proc|technology"),
         ("J59_60", "film|television|broadcast|music|mass media|entertain|media"), ("J58", "publish|video game|newspaper"),
         ("H51", "airline|air transport|aviation"), ("H50", "shipping|maritime|ferry"),
         ("H53", "postal|courier|mail|package delivery"), ("H49", "rail|public transport|road transport|truck|transport"),
         ("H52", "logistic|airport|port|freight"), ("F", "construct|building|civil eng"),
         ("L68B", "real estate|property|housing"), ("I", "hotel|hospitality|restaurant|catering|gastronom|tourism|accommodation"),
         ("Q86", "health|hospital"), ("N80-82", "security|facility|cleaning|business serv|outsourc"),
         ("N78", "staffing|employment|human resource|recruit"), ("M69_70", "consult|account|audit|legal|law"),
         ("M71", "engineering|architect|testing"), ("M73", "advert|market"), ("E37-39", "waste|recycl|sewer"),
         ("E36", "water supply|water ind"), ("R93", "sport|fitness|recreation"), ("R90-92", "gambl|casino|lotter|betting"),
         ("A01", "agricult|farm"), ("P", "educat"), ("C31_32", "manufactur|conglomerate|industr")]
NOT_FIRM = ("nonprofit|non-profit|charit|universit|school|college|museum|foundation|government agenc|ministr|municipal|hospital|"
            "association|501|church|library|sovereign state|city|political|orchestra|football club|theat|intergovernment|"
            "organization$|trust$|country|public body|cooperative federation|social insurance")
FIRM = ("business|enterprise|company|corporation|bank|insur|manufactur|retail|airline|conglomerate|holding|group of|brand|"
        "supermarket|producer|operator|konzern|aktien|subsidiary|store|utility|brewery|supplier|provider|publisher|studio|carrier")
US_STATES = {"Alabama", "Alaska", "Arizona", "Arkansas", "California", "Colorado", "Connecticut", "Delaware",
             "Florida", "Georgia", "Hawaii", "Idaho", "Illinois", "Indiana", "Iowa", "Kansas", "Kentucky",
             "Louisiana", "Maine", "Maryland", "Massachusetts", "Michigan", "Minnesota", "Mississippi", "Missouri",
             "Montana", "Nebraska", "Nevada", "Ohio", "Oklahoma", "Oregon", "Pennsylvania", "Tennessee", "Texas",
             "Utah", "Vermont", "Virginia", "Washington", "Wisconsin", "Wyoming"}
COUNTRIES = {"China": "CN", "Bermuda": "BM", "Hong Kong": "HK", "Canada": "CA", "Israel": "IL", "Ireland": "IE",
             "United Kingdom": "GB", "Switzerland": "CH", "Luxembourg": "LU", "Netherlands": "NL", "Japan": "JP",
             "Singapore": "SG", "Brazil": "BR", "Mexico": "MX", "Greece": "GR", "Cayman Islands": "KY", "Argentina": "AR",
             "Germany": "DE", "France": "FR", "Monaco": "MC", "Puerto Rico": "PR", "Australia": "AU",
             "Korea, Republic of": "KR", "Taiwan": "TW", "Taiwan, Province of China": "TW", "Jersey": "JE", "Guernsey": "GG",
             "India": "IN", "Spain": "ES", "Italy": "IT", "Panama": "PA"}


def product_of_sic(code: float) -> str | None:
    """The product of a US industry code (`SIC`)."""
    return next((p for a, b, p in SIC if a <= code <= b), None)


def product_of_words(labels: list) -> str | None:
    """The product that the industry labels suggest (`WORDS`); None when no word matches."""
    text = " ; ".join(x.lower() for x in labels if isinstance(x, str))
    return next((p for p, k in WORDS if re.search(k, text)), None)


def divisions(product: str) -> list[int]:
    """The NACE divisions of a product of the 64: `C10-12` gives 10, 11, 12."""
    single = {"B": range(5, 10), "D": [35], "F": range(41, 44), "I": [55, 56], "O": [84], "P": [85], "T": [97, 98]}
    if product in single:
        return list(single[product])
    parts = [int(x) for x in re.findall(r"\d+", product)]
    return list(range(parts[0], parts[-1] + 1))


def product_of_code(code: str, products: list[str]) -> str | None:
    """The product of a five-digit national activity code whose leading zero may be missing (`1110` is 01.11.0). Real
    estate goes to `L68B`: `L68A` holds the imputed rents of owners, which no firm produces."""
    if not isinstance(code, str) or not code.isdigit():
        return None
    division = int(code.zfill(5)[:2])
    if division == 68:
        return "L68B"
    return next((p for p in products if division in divisions(p)), None)


def name_key(name: str) -> str:
    """A company name without legal form, punctuation and case, to match two sources."""
    s = re.sub(r"/.*$", "", str(name).lower())
    for word in ("wholesale", ".com", "incorporated", "communications"):
        s = s.replace(word, "")
    return re.sub(r"\b(inc|corp|corporation|co|company|plc|ltd|limited|ag|se|sa|nv|group|holdings?|the|de|llc|lp)\b|[^a-z0-9]",
                  "", s)


def state_of_postcode(postcode: str, prefixes: dict[str, int]) -> int | None:
    """State of a postcode by its longest known prefix."""
    code = str(postcode).strip()
    return next((prefixes[code[:n]] for n in range(len(code), 0, -1) if code[:n] in prefixes), None)


class Rates:
    """Yearly average exchange rates of the ECB (Eurostat ert_bil_eur_a), units of a currency for one euro."""

    def __init__(self, file: pathlib.Path):
        t = pd.read_csv(file)
        t = t[t.unit == "NAC"].pivot_table(index="TIME_PERIOD", columns="currency", values="OBS_VALUE")
        t["EUR"] = 1.0
        self.table = t.ffill()

    def eur(self, value: float, year: float, currency: str) -> float:
        year = int(min(year, self.table.index.max()))
        rate = self.table.at[year, currency] if currency in self.table else np.nan
        return value / rate


def _id(column: pd.Series) -> pd.Series:
    return column.str.rsplit("/", n=1).str[1]


def wikidata(folder: pathlib.Path, rates: Rates) -> pd.DataFrame:
    """Companies with a revenue since 2015: latest value in million EUR, employees, product, parent. A latest value that
    jumps by more than a factor of five against the one before is replaced by the last value without a jump."""
    f = pd.read_csv(folder / "firms.csv")
    f["id"] = _id(f.c)
    f = f.drop_duplicates("id")[["id", "label", "iso", "lei", "isin"]].set_index("id")
    names = pd.read_csv(folder / "names.csv")
    names["id"] = _id(names.c)
    f["label"] = f.label.fillna(names.drop_duplicates("id").set_index("id").label)
    r = pd.read_csv(folder / "revenue.csv")
    r["id"], r["year"] = _id(r.c), pd.to_numeric(r.time.str[:4], errors="coerce")
    r["cur"] = _id(r.unit).map(pd.read_csv(folder / "currencies.csv").set_index("unit").iso)
    r = r[r.year.between(2015, 2026) & r.cur.notna() & (r.value > 0)]
    r["meur"] = [rates.eur(v, y, c) / 1e6 for v, y, c in zip(r.value, r.year, r.cur)]
    r = r.dropna(subset=["meur"]).sort_values(["id", "year", "meur"])
    groups = r.groupby("id")
    last = groups.tail(1).set_index("id")[["year", "meur"]]
    r["jump"] = r.meur / groups.meur.shift(1)
    calm = r[~((r.jump > 5) | (r.jump < 0.2))].groupby("id").tail(1).set_index("id")
    last["n"], last["jump"] = groups.size(), r.groupby("id").jump.last()
    jumps = last.index[(last.jump > 5) | (last.jump < 0.2)].intersection(calm.index)
    last.loc[jumps, ["year", "meur"]] = calm.loc[jumps, ["year", "meur"]]
    last["replaced"] = last.index.isin(jumps)
    kinds = pd.read_csv(folder / "type.csv").dropna(subset=["label"])
    kinds["id"] = _id(kinds.c)
    industry = pd.read_csv(folder / "industry.csv")
    industry["id"] = _id(industry.c)
    d = last.join(f).join(employees(folder)).join(kinds.groupby("id").label.agg(" ; ".join).rename("types"))
    d = d.join(industry.groupby("id").label.agg(list).rename("industries"))
    types = d.types.fillna("")
    good, bad = types.str.contains(FIRM, case=False), types.str.contains(NOT_FIRM, case=False)
    d = d[(good | d["isin"].notna()) & ~(bad & ~good & d["isin"].isna())].copy()
    d["product"] = [product_of_words(x if isinstance(x, list) else []) or product_of_words([y])
                    for x, y in zip(d.industries, d.types)]
    links = pd.read_csv(folder / "links.csv")
    links["a"], links["b"], relation = _id(links.c), _id(links.other), _id(links.relation)
    up = links[relation == "P749"][["a", "b"]]
    down = links[relation == "P355"].rename(columns={"a": "b", "b": "a"})[["a", "b"]]
    parents = pd.concat([up, down])
    parents = parents[parents.b.isin(d.index) & (parents.a != parents.b)]
    d["parent"] = d.index.map(parents.groupby("a").b.first())
    cik = pd.read_csv(folder / "cik.csv")
    cik["id"], cik["cik"] = _id(cik.c), pd.to_numeric(cik.cik, errors="coerce")
    d["cik"] = d.index.map(cik.dropna().drop_duplicates("id").set_index("id").cik)
    d["source"] = "wikidata"
    return d.rename_axis("id").reset_index()


def employees(folder: pathlib.Path) -> pd.Series:
    """Latest number of employees by Wikidata id."""
    e = pd.read_csv(folder / "employees.csv")
    e["id"], e["value"] = _id(e.c), pd.to_numeric(e.value, errors="coerce")
    e["year"] = pd.to_numeric(e.time.str[:4], errors="coerce").fillna(0)
    return e.sort_values(["id", "year"]).groupby("id").tail(1).set_index("id").value.rename("employees")


def sec(folder: pathlib.Path, rates: Rates) -> pd.DataFrame:
    """Filers of the US SEC: latest revenue in million EUR, product by industry code, country."""
    rows: dict = {}
    for file in sorted(folder.glob("*-CY*.json")):
        year = int(file.stem[-4:])
        for x in json.loads(file.read_bytes())["data"]:
            key = (x["cik"], year)
            rows[key] = max(rows.get(key, (0, ""))[0], x["val"]), x["entityName"]
    d = pd.DataFrame([(c, y, rates.eur(v, y, "USD") / 1e6, n) for (c, y), (v, n) in rows.items() if v > 0],
                     columns=["cik", "year", "meur", "label"]).sort_values(["cik", "year"])
    groups = d.groupby("cik")
    last = groups.tail(1).copy()
    last["jump"] = (d.meur / groups.meur.shift(1)).loc[last.index]
    last["n"] = groups.size().to_numpy()
    info = pd.read_csv(folder / "industries.csv", sep="\t").set_index("cik")
    codes = last.cik.map(pd.to_numeric(info.sic, errors="coerce"))
    last["product"] = [None if pd.isna(x) else product_of_sic(x) for x in codes]
    country, last["lei"] = last.cik.map(info.country), last.cik.map(info.lei)
    home = country.isna() | country.astype(str).str.fullmatch("[A-Z]{2}") | country.isin(US_STATES)
    last["iso"] = np.where(home, "US", country.map(COUNTRIES).fillna(country))
    last["source"] = "sec"
    return last


def companies(raw: pathlib.Path, rates: Rates) -> pd.DataFrame:
    """Wikidata and SEC joined by the SEC number or by name; the SEC value wins. Columns `flag` (doubts), `ok` (value kept
    after the checks) and `group` (not consolidated in a listed parent of at least the same revenue)."""
    w, s = wikidata(raw / "economy-wikidata", rates), sec(raw / "economy-sec", rates)
    w["key"], s["key"] = w.label.map(name_key), s.label.map(name_key)
    by_cik = w.dropna(subset=["cik"]).drop_duplicates("cik").set_index("cik")["id"]
    by_name = w[(w.iso == "US") & (w.key != "")].drop_duplicates("key").set_index("key")["id"]
    s["wid"] = s.cik.map(by_cik).fillna(s.key.map(by_name))
    both = s.dropna(subset=["wid"]).drop_duplicates("wid").set_index("wid")
    w = w.set_index("id")
    shared = w.index.intersection(both.index)
    for c in ("meur", "year", "jump"):
        w.loc[shared, c] = both[c].reindex(shared)
    w.loc[shared, "product"] = both["product"].reindex(shared).fillna(w.loc[shared, "product"])
    w.loc[shared, "source"] = "sec"
    d = pd.concat([w.rename_axis("id").reset_index(), s[s.wid.isna()]], ignore_index=True)
    usd = np.array([rates.table.at[int(min(y, rates.table.index.max())), "USD"] for y in d.year]) * d.meur * 1e6
    head = usd / d.employees
    odd = ((head > 2e7) & ~d["product"].isin(["G46", "B", "C19"])) | (head > 5e8) | (head < 2e3)
    jump, old = (d.jump > 5) | (d.jump < 0.2), d.year < 2021
    single = (d.n == 1) & (d.source == "wikidata")
    marks = [(odd, "revenue per employee"), (jump, "jump"), (old, "old"), (d.employees.isna(), "no employees"),
             (single, "single value")]
    d["flag"] = ["; ".join(name for mask, name in marks if mask[i]) for i in d.index]
    bad = (jump & (d.source == "wikidata") & (d.replaced != True)) | (odd & (d.source != "sec"))
    bad |= single & (usd > 1.5e11) & d.iso.isin(["CN", "JP"])
    revenue = d.dropna(subset=["id"]).drop_duplicates("id").set_index("id").meur
    d = d.assign(ok=~bad, group=~(d.parent.map(revenue) >= d.meur), usd=usd).sort_values("meur", ascending=False)
    d["group"] &= ~d.duplicated(["iso", "year", "meur"])
    return d


def register(raw: pathlib.Path, country: str, products: list[str]) -> pd.DataFrame:
    """Active legal entities of `country` with an LEI: register number, product by the national activity code, postcode and
    the ultimate parent."""
    def first(name: str):
        z = zipfile.ZipFile(raw / "economy-gleif" / name)
        return z.open(z.namelist()[0])

    columns = {"LEI": "lei", "Entity.LegalName": "name", "Entity.LegalAddress.Country": "iso",
               "Entity.LegalAddress.PostalCode": "postcode", "Entity.LegalAddress.City": "city",
               "Entity.RegistrationAuthority.RegistrationAuthorityEntityID": "number", "Entity.EntityStatus": "status",
               "Entity.EntityCategory": "category"}
    parts = pd.read_csv(first("lei-records.csv.zip"), usecols=list(columns), dtype=str, chunksize=400000)
    every = pd.concat(parts).rename(columns=columns)
    links = pd.read_csv(first("relationships.csv.zip"), dtype=str)
    child, up = "Relationship.StartNode.NodeID", "Relationship.EndNode.NodeID"
    top = links[links["Relationship.RelationshipType"] == "IS_ULTIMATELY_CONSOLIDATED_BY"].drop_duplicates(child)
    d = every[(every.iso == country) & (every.status == "ACTIVE") & every.category.isin(["GENERAL", "BRANCH"])].copy()
    number = d.number.fillna("").str.lower().str.replace(r"[^0-9a-z]", "", regex=True).str.replace("^fn", "", regex=True)
    d["number"] = number.str.extract(r"^0*(\d+[a-z])$")[0]
    codes = pd.read_csv(raw / "economy-statistik-austria/OGDEXT_HVD_FBNR_OENACE_1.csv", sep=";", dtype=str)
    codes["number"] = codes.FB_NUMMER.str.extract(r"^0*(\d+[a-z])$")[0]
    code = d.number.map(codes.drop_duplicates("number").set_index("number").OENACE_ZUORD)
    d["product"] = [product_of_code(c, products) for c in code]
    d["parent"] = d.lei.map(top.set_index(child)[up])
    parent = every.drop_duplicates("lei").set_index("lei").reindex(d.parent)
    d["parent_name"], d["parent_iso"] = parent.name.to_numpy(), parent.iso.to_numpy()
    return d[["lei", "number", "name", "product", "postcode", "city", "parent_name", "parent_iso"]]


def structure(raw: pathlib.Path, country: str, products: list[str], year: int) -> pd.DataFrame:
    """By product: net turnover (million EUR) and employed persons of all firms, and the mean turnover of a firm under
    foreign control (structural business statistics and foreign affiliates of Eurostat; the mean of the section where the division
    is secret). NaN where secret or not surveyed."""
    e = raw / "economy-eurostat"
    s = pd.read_csv(e / f"sbs_ovw_act-{country}.csv")
    s = s[s.TIME_PERIOD == year].pivot_table(index="nace_r2", columns="indic_sbs", values="OBS_VALUE")
    f = pd.read_csv(e / f"fats_activ-{country}.csv")
    f = f[(f.TIME_PERIOD == year) & f.c_ctrl.isin(["INT_EU27_2020", "EXT_EU27_2020"])]
    f = f.pivot_table(index="nace_r2", columns="indic_sbs", values="OBS_VALUE", aggfunc=lambda x: x.sum(min_count=2))
    rows = {}
    mean = lambda t: t.NETTUR_MEUR.sum(min_count=1) / t.ENT_NR.sum() if len(t) and t.ENT_NR.sum() > 0 else np.nan
    f = f.dropna(subset=["NETTUR_MEUR", "ENT_NR"])
    for p in products:
        codes = [p] if p in s.index else [f"{p[0]}{n:02d}" for n in divisions(p)]
        t, own, section = s.reindex(codes), f[f.index.isin(codes)], f[f.index == p[0]]
        rows[p] = {"turnover_meur": t.NETTUR_MEUR.sum(min_count=1), "persons": t.EMP_NR.sum(min_count=1),
                   "foreign_mean_meur": mean(own if len(own) else section)}
    return pd.DataFrame(rows).T


# Legal forms of capital companies and cooperatives at the end of a name; partnerships may carry the name of a person.
CAPITAL_FORM = re.compile(r"(gmbh|g\.m\.b\.h\.?|m\.b\.h\.?|mbh\.?|aktiengesellschaft|\bag|\bse|egen|flexco|haftung)\.?\s*$", re.IGNORECASE)


def national_firms(everyone: pd.DataFrame, entities: pd.DataFrame, sizes: pd.DataFrame, output: pd.Series, settings: dict,
                   people: pd.Series, wikidata_ids: pd.Series) -> pd.DataFrame:
    """The named firms of the country with their product, state and share of the national turnover of the product.

    `basis` says how the size is known: `revenue` (published), `employees` (published number of employees over the persons of
    the product) or `foreign_mean` (mean turnover of the foreign-controlled firms of the product: an estimate, the same for all of
    them). A group revenue contains foreign business; the game limits the share of a firm in its cell."""
    home, prefixes = settings["country"], settings["postcode_state"]
    fix, skip = settings.get("firm", {}), settings.get("exclude", {})
    by_lei = entities.drop_duplicates("lei").set_index("lei")
    base = sizes.turnover_meur.fillna(output)
    rows, seen = [], set()

    def add(ident, name, product, state, share, basis, flag, **more):
        extra = fix.get(ident, {})
        product, state = extra.get("product", product), extra.get("state", state)
        if ident in skip or ident in seen or not isinstance(product, str) or not state or not share > 0:
            return
        seen.add(ident)
        rows.append(dict(id=ident, name=name, product=product, state=int(state), share=share, basis=basis, flag=flag, **more))

    own = everyone[(everyone.iso == home) & everyone.ok]
    revenue = own.dropna(subset=["id"]).drop_duplicates("id").set_index("id").meur
    # A subsidiary of a foreign group counts, one of a named national group is part of that group.
    own = own[own.meur.ge(settings["min_revenue_meur"]) & ~(own.parent.map(revenue) >= own.meur)]
    for r in own.itertuples():
        ident = r.lei if isinstance(r.lei, str) else fix.get(r.id, {}).get("lei", r.id)
        known = ident in by_lei.index
        e = by_lei.loc[ident] if known else None
        product = fix.get(ident, {}).get("product", r.product or (e["product"] if known else None))
        if not isinstance(product, str) or not (known or isinstance(r.label, str)):
            continue
        state = state_of_postcode(e.postcode, prefixes) if known else None
        add(ident, r.label if isinstance(r.label, str) else e["name"], product, state, r.meur / base[product], "revenue", r.flag, revenue_meur=round(r.meur, 1),
            year=int(r.year), parent="", parent_country="", source=r.source)
    staff = pd.DataFrame({"lei": wikidata_ids, "employees": people}).dropna().drop_duplicates("lei").set_index("lei").employees
    capital = entities[entities.name.map(lambda n: bool(CAPITAL_FORM.search(str(n)))) & entities["product"].notna()]
    capital = capital[~capital["product"].isin(settings["holding_products"])]
    for r in capital[capital.lei.isin(staff.index)].itertuples():
        n = staff[r.lei]
        if n >= settings["min_employees"] and sizes.persons.get(r.product, np.nan) > 0:
            add(r.lei, r.name, r.product, state_of_postcode(r.postcode, prefixes), n / sizes.persons[r.product], "employees", "",
                parent=r.parent_name, parent_country=r.parent_iso, source="gleif, wikidata")
    for r in capital[capital.parent_iso.notna() & (capital.parent_iso != home)].itertuples():
        mean = sizes.foreign_mean_meur.get(r.product, np.nan)
        add(r.lei, r.name, r.product, state_of_postcode(r.postcode, prefixes), mean / base[r.product], "foreign_mean",
            "size estimated", parent=r.parent_name, parent_country=r.parent_iso, source="gleif, eurostat fats")
    d = pd.DataFrame(rows)
    return d.sort_values(["share", "id"], ascending=[False, True])
