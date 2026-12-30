"""Downloads the open economic data of docs/research/economy-data.md into data/raw/economy-*/ (no processing).

Folders (one per publisher, each with an entry in pipeline/raw_sources.toml and a SOURCE.txt):

- economy-eurostat: Eurostat tables as SDMX-CSV, filtered to the countries and years listed in TABLES (CC BY 4.0;
  data of countries outside the EU, EFTA and the candidates may not be reused commercially, see the research note).
- economy-statistik-austria: Statistik Austria open data (CC BY 4.0): municipal results of the workplace census,
  register numbers with activity codes, annual national accounts and road freight.
- economy-oenb: ratios of annual accounts by activity and size class (OeNB on data.gv.at, CC BY 4.0).
- economy-outlook: OECD long-term scenarios and composite leading indicators (OECD terms: any use with
  attribution) and the country tables of the Ageing Reports 2024 and 2027 (European Commission, CC BY 4.0).
- economy-watercosts: cost of water supply and sewerage: Eurostat price indices (CC BY 4.0), price and cost indices of
  Statistik Austria (any use with the source named) and reports of the OeVGW, the OeWAV and the ministries. The reports
  have no open licence: they are read for single figures, which are cited, and nothing of them is redistributed.
- economy-pwt: Penn World Table 11.0 (CC BY 4.0).
- economy-gleif: legal entities with a legal or head office address in Austria and the parent relations of all
  entities (GLEIF, CC0).
- economy-wikidata: enterprises with revenue or employees and Austrian enterprises (Wikidata, CC0).
- economy-esef: annual reports of listed European firms (filings.xbrl.org, "no restrictions" on the use of the data):
  the yearly index files and, for the latest report of every firm, the undimensioned facts of ESEF_CONCEPTS. Austrian
  firms come first; the server is slow (10 to 40 s a report), so --esef-hours bounds the run and a later run resumes.
- economy-sec: annual revenue of the filers of the US Securities and Exchange Commission (public domain) and the
  industry codes of the large ones.
- economy-links: named supplier links: suppliers of 36 corporations (CERTH, CC BY 4.0) and the awards of Austrian
  public buyers (core data under the BVergG 2018, CC BY 4.0), --links-hours bounds the run. Persons are left out.
- economy-firmenbuch: figures of the filed annual accounts of the named Austrian firms (Firmenbuch, High Value Datasets, CC BY 4.0).
  Needs the key of JustizOnline in the environment variable UPSTREAM_FIRMENBUCH_KEY and is skipped without it. Address, header and
  messages follow "FBW-WebServices (HVD) Schnittstellenbeschreibung" 1.3 of the ministry; not yet run, because no key exists.

Files that exist are kept, so the script resumes. Usage:
  uv run --project pipeline python -I pipeline/economy_download.py [--folders economy-eurostat,economy-pwt]
      [--esef-hours 2]
"""

import argparse
import base64
import csv
import datetime
import gzip
import hashlib
import html
import io
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw"
USER_AGENT = "generic-data-fetch/0.1"

ESTAT = "https://ec.europa.eu/eurostat/api/dissemination"
AT_NUTS = (
    "AT,AT1,AT11,AT111,AT112,AT113,AT12,AT121,AT122,AT123,AT124,AT125,AT126,AT127,AT13,AT130,AT2,AT21,AT211,AT212,"
    "AT213,AT22,AT221,AT222,AT223,AT224,AT225,AT226,AT3,AT31,AT311,AT312,AT313,AT314,AT315,AT32,AT321,AT322,AT323,"
    "AT33,AT331,AT332,AT333,AT334,AT335,AT34,AT341,AT342"
)
AREA = "AT,DE,IT,EA20,EA19,EU27_2020"

# File name -> (table, filters). A filter value is a comma-separated list of codes.
TABLES: dict[str, tuple[str, dict[str, str]]] = {
    "naio_10_cp1700-AT": ("naio_10_cp1700", {"geo": "AT"}),
    "naio_10_cp15-AT": ("naio_10_cp15", {"geo": "AT"}),
    "namq_10_gdp-area": ("namq_10_gdp", {"geo": AREA, "s_adj": "SCA,NSA"}),
    "namq_10_an6-AT": ("namq_10_an6", {"geo": "AT", "s_adj": "SCA,NSA"}),
    "namq_10_a10-AT": ("namq_10_a10", {"geo": "AT", "s_adj": "SCA,NSA"}),
    "namq_10_fcs-AT": ("namq_10_fcs", {"geo": "AT"}),
    "nama_10_gdp-area": ("nama_10_gdp", {"geo": AREA}),
    "nama_10_a64-AT": ("nama_10_a64", {"geo": "AT"}),
    "nama_10_a64_e-AT": ("nama_10_a64_e", {"geo": "AT"}),
    "nama_10r_3gva-AT": ("nama_10r_3gva", {"geo": AT_NUTS}),
    "nama_10r_3empers-AT": ("nama_10r_3empers", {"geo": AT_NUTS}),
    "nama_10r_3gdp-AT": ("nama_10r_3gdp", {"geo": AT_NUTS}),
    "nama_10r_2gfcf-AT": ("nama_10r_2gfcf", {"geo": AT_NUTS}),
    "nama_10r_2hhinc-AT": ("nama_10r_2hhinc", {"geo": AT_NUTS}),
    "ei_bssi_m_r2-area": ("ei_bssi_m_r2", {"geo": AREA}),
    "ei_bsco_m-area": ("ei_bsco_m", {"geo": AREA}),
    "ei_bsin_q_r2-area": ("ei_bsin_q_r2", {"geo": AREA}),
    "une_rt_q-area": ("une_rt_q", {"geo": AREA, "sex": "T"}),
    "une_rt_q_h-area": ("une_rt_q_h", {"geo": AREA, "sex": "T"}),
    "nasq_10_ki-AT": ("nasq_10_ki", {"geo": "AT"}),
    "irt_st_q-area": ("irt_st_q", {}),
    "ert_bil_eur_a": ("ert_bil_eur_a", {"statinfo": "AVG"}),
    "irt_lt_mcby_q-AT": ("irt_lt_mcby_q", {"geo": "AT"}),
    "prc_hicp_midx-AT": ("prc_hicp_midx", {"geo": "AT"}),
    "sts_inpr_q-AT": ("sts_inpr_q", {"geo": "AT"}),
    "nrg_pc_204-AT": ("nrg_pc_204", {"geo": "AT"}),
    "nrg_pc_205-AT": ("nrg_pc_205", {"geo": "AT"}),
    "fats_activ-AT": ("fats_activ", {"geo": "AT"}),
    "fats_ctrl-AT": ("fats_ctrl", {"geo": "AT"}),
    "sbs_r_nuts2021-AT": ("sbs_r_nuts2021", {"geo": AT_NUTS}),
    "sbs_sc_ovw-AT": ("sbs_sc_ovw", {"geo": "AT"}),
    "sbs_ovw_act-AT": ("sbs_ovw_act", {"geo": "AT"}),
    "road_go_na_rl3g-AT": ("road_go_na_rl3g", {"geo": AT_NUTS}),
    "road_go_na_ru3g-AT": ("road_go_na_ru3g", {"geo": AT_NUTS}),
    **{
        f"figaro-ii-{side}-AT-{year}": (f"naio_10_fcp_ii{part}", {dim: "AT", "TIME_PERIOD": str(year)})
        for year, part in ((2010, 1), (2015, 2), (2019, 3), (2022, 4), (2024, 4))
        for side, dim in (("dest", "c_dest"), ("orig", "c_orig"))
    },
    "figaro-supply-world-2022": ("naio_10_fcp_s4", {"TIME_PERIOD": "2022"}),
    "sts_rb_q-AT": ("sts_rb_q", {"geo": "AT"}),
    "bd_size-AT": ("bd_size", {"geo": "AT"}),
    "bd_9bd_sz_cl_r2-AT": ("bd_9bd_sz_cl_r2", {"geo": "AT"}),
}
# Prices, wages and rates (folder economy-prices). Quarterly tables where Eurostat gives them.
PRICE_TABLES: dict[str, tuple[str, dict[str, str]]] = {
    "sts_inppd_q-AT": ("sts_inppd_q", {"geo": "AT"}),
    "sts_inpp_q-AT": ("sts_inpp_q", {"geo": "AT"}),
    "sts_inppd_q-area": ("sts_inppd_q", {"geo": "DE,EA20", "s_adj": "NSA"}),
    "sts_inpi_q-area": ("sts_inpi_q", {"geo": "AT,DE,EA20"}),
    "sts_sepp_q-AT": ("sts_sepp_q", {"geo": "AT"}),
    "lc_lci_r2_q-AT": ("lc_lci_r2_q", {"geo": "AT"}),
    "prc_hicp_midx-EA": ("prc_hicp_midx", {"geo": "EA20,EA", "unit": "I15"}),
    "prc_hicp_inw-AT": ("prc_hicp_inw", {"geo": "AT"}),
    "nrg_pc_202-AT": ("nrg_pc_202", {"geo": "AT"}),
    "nrg_pc_203-AT": ("nrg_pc_203", {"geo": "AT"}),
}
STATE_TABLES: dict[str, tuple[str, dict[str, str]]] = {
    "tour_occ_nin2-AT": ("tour_occ_nin2", {"geo": AT_NUTS, "unit": "NR", "nace_r2": "I551-I553"}),
}
WATER_AREA = "AT,BE,BG,CZ,DE,DK,ES,FI,HR,NL,NO,PL,RS,SE,SI"
WATER_TABLES: dict[str, tuple[str, dict[str, str]]] = {
    "env_wat_ind": ("env_wat_ind", {"geo": WATER_AREA}),
    "env_wat_abs-AT": ("env_wat_abs", {"geo": "AT", "unit": "MIO_M3"}),
    "nama_10_a64-water": (
        "nama_10_a64",
        {
            "geo": WATER_AREA,
            "na_item": "B1G",
            "unit": "CLV20_MEUR",
            "nace_r2": "C,C10-C12,C13-C15,C17,C19,C20,C21,C24,C29_C30",
        },
    ),
}
WATER_COST_TABLES: dict[str, tuple[str, dict[str, str]]] = {
    "prc_hicp_aind-AT": (
        "prc_hicp_aind",
        {"geo": "AT", "unit": "INX_A_AVG", "coicop": "CP00,CP0441,CP0443,CP0451"},
    ),
    "nama_10_gdp-AT": ("nama_10_gdp", {"geo": "AT", "na_item": "B1GQ,D1"}),
}
STATISTIK_PAGES = "https://www.statistik.at/fileadmin/pages"
OEVGW = "https://www.ovgw.at/uploads/Wasser/Abschlussbericht_OeVGW_Benchmarking"
BMLUK = "https://www.bmluk.gv.at"
WATER_COST_FILES = {
    "oevgw-benchmarking-2003.pdf": f"{OEVGW}_2003-2004.pdf",
    "oevgw-benchmarking-2006.pdf": f"{OEVGW}-2006.pdf",
    "oevgw-benchmarking-2016.pdf": f"{OEVGW}-2016.pdf",
    "oevgw-benchmarking-2025.pdf": f"{OEVGW}_2025.pdf",
    "oewav-ara-2021.pdf": "https://www.abwasserbenchmarking.at/downloads/public-reports/Oeffentlicher-Bericht-ARA-2021.pdf",
    "spending-review.pdf": "https://www.bmf.gv.at/dam/jcr:2c9f042b-e34a-4381-845f-12f39441b91c/"
    "Abschlussbericht_Spending_Review_Siedlungswasserwirtschaft.pdf",
    "technische-herausforderungen.pdf": "https://www.umweltfoerderung.at/fileadmin/user_upload/umweltfoerderung/betriebe/"
    "Wasser_Betriebe/Studien_Wasserwirtschaft/Technische_Herausforderungen_in_der_Siedlungswasserwirtschaft.pdf",
    "ike-2026.pdf": f"{BMLUK}/dam/jcr:6619fbd5-5a37-4f33-b032-10df59b9ca1e/"
    "Investitionskostenerhebung%20Siedlungswasserwirtschaft%202026.pdf",
    "anlagenbestand.html": f"{BMLUK}/themen/wasser/wasser-oesterreich/zahlen/anlagenbestand.html",
    "energiestudie.html": f"{BMLUK}/themen/wasser/nutzung-wasser/wasserversorgung/energiestudie-neunteufel.html",
    "statistik-impressum.html": "https://www.statistik.at/impressum",
    **{f"{n}.ods": f"{STATISTIK_PAGES}/196/{n}.ods" for n in ("BPI_Tiefbau_Gesamt", "Entwicklung_BPI_Tiefbau")},
    **{f"{n}.ods": f"{STATISTIK_PAGES}/197/{n}.ods" for n in ("BKI_SW_Basis2025", "BKI_Verkettungsfaktoren_Siedlungswasserbau")},
}
ECB = "https://data-api.ecb.europa.eu/service/data"
PRICE_FILES = {
    "ecb-negotiated-wages.csv": f"{ECB}/STS/Q..N.INWR.000000.3.ANR?format=csvdata",
    "ecb-deposit-facility.csv": f"{ECB}/FM/D.U2.EUR.4F.KR.DFR.LEV?format=csvdata",
    "ecb-brent.csv": f"{ECB}/RTD/M.S0.N.P_OILBR.E?format=csvdata",
}

STATISTIK = {
    name: f"https://data.statistik.gv.at/data/{name}.csv"
    for name in (
        "OGDEXT_AEST_GEMTAB_1",
        "OGDEXT_HVD_FBNR_OENACE_1",
        "OGD_vgr001_VGRJahresR_1",
        "OGD_vgrrgr103_RGR103_1",
    )
}
OENB = {
    "jahresabschluss-abschnitte.xlsx": "5",
    "jahresabschluss-abteilungen.xlsx": "8",
}
COMMISSION = "https://economy-finance.ec.europa.eu/document/download"
OECD = "https://sdmx.oecd.org/public/rest/data"
OUTLOOK = {
    "ageing-report-2027-country-fiches.xlsx": f"{COMMISSION}/856f1862-1355-4868-83d1-3c9ac5f1f7b1_en",
    "ageing-report-2024-horizontal-tables.xlsx": f"{COMMISSION}/403cc04f-9487-406b-a48a-22538e0d461c_en",
    "ageing-report-2024-country-fiches.xlsx": f"{COMMISSION}/e248db46-f876-4e72-8821-efae678e81ea_en",
    "oecd-long-term-AUT.csv": f"{OECD}/OECD.ECO.MAD,DSD_EO_LTB@DF_EO_LTB,/AUT...?dimensionAtObservation=AllDimensions",
    "oecd-long-term-W.csv": f"{OECD}/OECD.ECO.MAD,DSD_EO_LTB@DF_EO_LTB,/.GDPVD+GDPVTRD..?dimensionAtObservation=AllDimensions",
    "oecd-cli-AUT.csv": f"{OECD}/OECD.SDD.STES,DSD_STES@DF_CLI,/AUT.........?dimensionAtObservation=AllDimensions",
}
SEC_YEARS = range(2019, 2026)
SEC_TAGS = ("Revenues", "RevenueFromContractWithCustomerExcludingAssessedTax", "SalesRevenueNet")
COMEXT = "https://ec.europa.eu/eurostat/api/comext/dissemination/sdmx/2.1/data"
# Exports of goods reported by Austria by partner and two-digit product (CPA 2.2), euros a year. Only the eight-digit data that
# Austria declares are excluded from commercial reuse.
CPA_GOODS = "+".join(f"{k:02d}" for k in (*range(1, 4), *range(5, 9), *range(10, 33), 35, 38, 58, 59, 90))
WORLD_FILES = {
    "exports-AT.csv": f"{COMEXT}/DS-059366/A.AT..{CPA_GOODS}.2.VALUE_EUR?format=SDMX-CSV",
    "gdp-growth.zip": "https://api.worldbank.org/v2/en/indicator/NY.GDP.MKTP.KD.ZG?downloadformat=csv",
    "countries.json": "https://api.worldbank.org/v2/country?format=json&per_page=400",
}
FIRMENBUCH = "https://justizonline.gv.at/jop/api/at.gv.justiz.fbw/ws"
FIRMENBUCH_KEY = "UPSTREAM_FIRMENBUCH_KEY"
FIRMENBUCH_NS = "ns://firmenbuch.justiz.gv.at/Abfrage/"
SOURCES = {
    "economy-firmenbuch": "Bundesministerium fuer Justiz, Firmenbuch (High Value Datasets), JustizOnline; CC BY 4.0; figures of the "
    "filed annual accounts only, no persons",
    "economy-eurostat": "Eurostat, https://ec.europa.eu/eurostat; CC BY 4.0 with the exceptions of the copyright notice",
    "economy-prices": "Eurostat, CC BY 4.0 with the exceptions of the copyright notice; European Central Bank, ECB Data Portal, "
    "source to be named, buyers of a product to be told that the data are free (ecb.europa.eu/services/disclaimer)",
    "economy-world": "Eurostat Comext, CC BY 4.0 with the exceptions of the copyright notice; World Bank, World Development Indicators, "
    "CC BY 4.0",
    "economy-water": "Eurostat, CC BY 4.0 with the exceptions of the copyright notice",
    "economy-watercosts": "Eurostat, CC BY 4.0 with the exceptions of the copyright notice; STATISTIK AUSTRIA, any use with the source "
    "named (statistik.at/impressum); reports of OeVGW, OeWAV, BMLUK and BMF without an open licence, cited only",
    "economy-regional": "Eurostat, CC BY 4.0 with the exceptions of the copyright notice",
    "economy-statistik-austria": "Datenquelle: Statistik Austria - data.statistik.gv.at; CC BY 4.0",
    "economy-oenb": "Oesterreichische Nationalbank, data.gv.at bf1bc58e-5e06-44a0-b053-0c1ce859a5a9; CC BY 4.0",
    "economy-outlook": "OECD (data terms: any use with attribution); European Commission Ageing Reports, CC BY 4.0",
    "economy-pwt": "Feenstra, Inklaar and Timmer (2015), Penn World Table 11.0, doi:10.34894/FABVLR; CC BY 4.0",
    "economy-maddison": "Bolt and van Zanden (2024), Maddison Project Database 2023, doi:10.34894/INZBF2; CC BY 4.0",
    "economy-gleif": "GLEIF, https://www.gleif.org/en/meta/lei-data-terms-of-use; CC0 1.0",
    "economy-wikidata": "Wikidata, https://www.wikidata.org/wiki/Wikidata:Licensing; CC0 1.0",
    "economy-esef": "XBRL International, https://filings.xbrl.org/docs/about: no restrictions on the use of the data",
    "economy-sec": "US Securities and Exchange Commission, XBRL frames API; public domain",
    "economy-links": "CERTH, doi:10.5281/zenodo.2561880, CC BY 4.0; core data under the BVergG 2018 of the publishers in "
    "PROCUREMENT, data.gv.at, CC BY 4.0",
}


def get(url: str, headers: dict[str, str] | None = None, data: bytes | None = None, timeout: int = 900) -> bytes:
    """Body of the URL; four attempts, but none after a refusal (4xx)."""
    for attempt in range(4):
        try:
            request = urllib.request.Request(url, data=data, headers={"User-Agent": USER_AGENT, **(headers or {})})
            with urllib.request.urlopen(request, timeout=timeout) as reply:
                return reply.read()
        except urllib.error.HTTPError as e:
            if e.code != 429 and e.code < 500 or attempt == 3:
                raise
        except OSError:
            if attempt == 3:
                raise
        time.sleep(15 * (attempt + 1))
    raise AssertionError


def write(path: pathlib.Path, body: bytes) -> None:
    part = path.with_name(path.name + ".part")
    part.write_bytes(body)
    part.rename(path)
    print(f"  {path.parent.name}/{path.name}: {len(body) / 1e6:.2f} MB", flush=True)


def estat_url(table: str, filters: dict[str, str]) -> str:
    query = "&".join(f"c[{k}]={v}" for k, v in filters.items())
    tail = "format=csvdata&formatVersion=1.0"
    return f"{ESTAT}/sdmx/3.0/data/dataflow/ESTAT/{table}/1.0?{query + '&' if query else ''}{tail}"


def estat_ticket(body: bytes) -> str | None:
    """Ticket of a request that Eurostat answers asynchronously, None when the body is the table."""
    if not body.lstrip().startswith(b"<"):
        return None
    m = re.search(rb"<id>([0-9a-f-]+)</id>", body)
    if not m:
        raise ValueError(body[:300].decode("utf-8", "replace"))
    return m.group(1).decode()


def without_unknown(filters: dict[str, str], fault: str) -> dict[str, str]:
    """The filters without the codes that Eurostat rejects ("... are not allowed: GEO=AT111, GEO=AT112.")."""
    listed = fault.rpartition("not allowed:")[2]
    bad = {(k.lower(), v) for k, v in re.findall(r"(\w+)=(\w+)", listed)}
    return {k: ",".join(v for v in codes.split(",") if (k.lower(), v) not in bad) for k, codes in filters.items()}


def estat(table: str, filters: dict[str, str]) -> bytes:
    try:
        body = get(estat_url(table, filters))
    except urllib.error.HTTPError as e:
        kept = without_unknown(filters, e.read().decode("utf-8", "replace")) if e.code == 400 else filters
        if kept == filters or not all(kept.values()):
            raise
        body = get(estat_url(table, kept))
    ticket = estat_ticket(body)
    if ticket is None:
        return body
    for _ in range(120):
        time.sleep(10)
        if b"AVAILABLE" in get(f"{ESTAT}/1.0/async/status/{ticket}"):
            return get(f"{ESTAT}/1.0/async/data/{ticket}")
    raise TimeoutError(f"{table}: ticket {ticket} not ready after 20 minutes")


def fetch_eurostat(out: pathlib.Path, tables: dict[str, tuple[str, dict[str, str]]]) -> None:
    for name, (table, filters) in tables.items():
        path = out / f"{name}.csv"
        if path.exists():
            continue
        try:
            body = estat(table, filters)
        except (OSError, ValueError, TimeoutError) as e:
            print(f"  {name}: FAILED {e}", file=sys.stderr, flush=True)
            continue
        if body[:2] == b"\x1f\x8b":
            body = gzip.decompress(body)
        write(path, body)


def fetch_plain(out: pathlib.Path, files: dict[str, str], headers: dict[str, str] | None = None) -> None:
    for name, url in files.items():
        if not (out / name).exists():
            write(out / name, get(url, headers))


def fetch_gleif(out: pathlib.Path) -> None:
    """Golden copy (level 1 and level 2) of the latest publication, as published (zip)."""
    latest = json.loads(get("https://goldencopy.gleif.org/api/v2/golden-copies/publishes/latest"))["data"]
    files = {}
    for kind, name in (("rr", "relationships.csv.zip"), ("lei2", "lei-records.csv.zip")):
        files[name] = latest[kind]["full_file"]["csv"]["url"]
    fetch_plain(out, files)


# Revenue and employees are taken with their point in time; the best rank only is not enough, because editors rarely
# mark the newest value as preferred.
WIKIDATA_QUERIES = {
    "revenue": """SELECT ?c ?value ?unit ?time WHERE { ?c p:P2139 ?s . ?s psv:P2139 ?v .
      ?v wikibase:quantityAmount ?value ; wikibase:quantityUnit ?unit . OPTIONAL { ?s pq:P585 ?time } }""",
    "employees": """SELECT ?c ?value ?time WHERE { ?c p:P1128 ?s . ?s ps:P1128 ?value .
      OPTIONAL { ?s pq:P585 ?time } }""",
    "firms": """SELECT ?c ?label ?iso ?lei ?isin WHERE { { ?c wdt:P2139 [] } UNION { ?c wdt:P1128 [] }
      OPTIONAL { ?c wdt:P17 ?country . ?country wdt:P297 ?iso } OPTIONAL { ?c wdt:P1278 ?lei }
      OPTIONAL { ?c wdt:P946 ?isin } OPTIONAL { ?c rdfs:label ?label FILTER(LANG(?label) = "en") } }""",
    "industry": """SELECT ?c ?industry ?label ?nace WHERE { { ?c wdt:P2139 [] } UNION { ?c wdt:P1128 [] }
      ?c wdt:P452 ?industry . OPTIONAL { ?industry wdt:P4496 ?nace }
      OPTIONAL { ?industry rdfs:label ?label FILTER(LANG(?label) = "en") } }""",
    "type": """SELECT ?c ?type ?label WHERE { ?c wdt:P2139 [] . ?c wdt:P31 ?type .
      OPTIONAL { ?type rdfs:label ?label FILTER(LANG(?label) = "en") } }""",
    "links": """SELECT ?c ?relation ?other WHERE { VALUES ?relation { wdt:P355 wdt:P749 wdt:P127 }
      ?c ?relation ?other . { ?c wdt:P2139 [] } UNION { ?c wdt:P17 wd:Q40 } UNION { ?other wdt:P17 wd:Q40 } }""",
    "names": """SELECT ?c ?label WHERE { ?c wdt:P2139 [] . ?c rdfs:label ?label FILTER(LANG(?label) = "mul") }""",
    "cik": """SELECT ?c ?cik WHERE { ?c wdt:P5531 ?cik }""",
    "austria": """SELECT ?c ?label ?registry ?lei ?place ?coord WHERE { ?c wdt:P17 wd:Q40 .
      { ?c wdt:P31/wdt:P279* wd:Q4830453 } UNION { ?c wdt:P9307 [] } UNION { ?c wdt:P2139 [] } UNION { ?c wdt:P1278 [] }
      OPTIONAL { ?c wdt:P1278 ?lei } OPTIONAL { ?c wdt:P9307 ?registry }
      OPTIONAL { ?c wdt:P159 ?hq . ?hq rdfs:label ?place FILTER(LANG(?place) = "de") . OPTIONAL { ?hq wdt:P625 ?coord } }
      OPTIONAL { ?c rdfs:label ?label FILTER(LANG(?label) = "de") } }""",
}
WIKIDATA_PREFIXES = """PREFIX wd: <http://www.wikidata.org/entity/> PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX p: <http://www.wikidata.org/prop/> PREFIX ps: <http://www.wikidata.org/prop/statement/>
PREFIX psv: <http://www.wikidata.org/prop/statement/value/> PREFIX pq: <http://www.wikidata.org/prop/qualifier/>
PREFIX wikibase: <http://wikiba.se/ontology#> PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#> """


def fetch_wikidata(out: pathlib.Path) -> None:
    """Runs the large queries on the QLever mirror of Wikidata (no result limit), the small one on Wikidata itself."""
    for name, query in WIKIDATA_QUERIES.items():
        path = out / f"{name}.csv"
        if path.exists():
            continue
        data = urllib.parse.urlencode({"query": WIKIDATA_PREFIXES + query}).encode()
        try:
            server = "https://query.wikidata.org/sparql" if name == "cik" else "https://qlever.dev/api/wikidata"
            write(path, get(server, {"Accept": "text/csv"}, data))
        except urllib.error.HTTPError as e:
            print(f"  {name}: FAILED {e} {e.read()[:400]}", file=sys.stderr, flush=True)


def fetch_sec(out: pathlib.Path) -> None:
    for tag in SEC_TAGS:
        for year in SEC_YEARS:
            path = out / f"{tag}-CY{year}.json"
            if path.exists():
                continue
            try:
                write(path, get(f"https://data.sec.gov/api/xbrl/frames/us-gaap/{tag}/USD/CY{year}.json"))
            except urllib.error.HTTPError as e:
                print(f"  {path.name}: {e}", file=sys.stderr, flush=True)
            time.sleep(0.5)
    fetch_sec_industries(out)


def large_filers(frames: list[dict], limit: float) -> list[int]:
    """CIK numbers of the filers that reached the revenue limit in any of the frames."""
    return sorted({row["cik"] for frame in frames for row in frame["data"] if row["val"] >= limit})


def fetch_sec_industries(out: pathlib.Path, limit: float = 1e9) -> None:
    """SIC code, state and LEI of the filers above the limit, one small table instead of the full submission files."""
    path = out / "industries.csv"
    if path.exists():
        return
    lines = ["cik\tname\tsic\tsic_description\tstate\tcountry\tlei\n"]
    for cik in large_filers([json.loads(p.read_bytes()) for p in sorted(out.glob("*-CY*.json"))], limit):
        try:
            d = json.loads(get(f"https://data.sec.gov/submissions/CIK{cik:010d}.json"))
        except urllib.error.HTTPError as e:
            print(f"  CIK {cik}: {e}", file=sys.stderr, flush=True)
            continue
        business = (d.get("addresses") or {}).get("business") or {}
        row = [cik, d["name"], d["sic"], d["sicDescription"], d["stateOfIncorporation"],
               business.get("stateOrCountryDescription"), d.get("lei")]
        lines.append("\t".join("" if v is None else str(v) for v in row) + "\n")
        time.sleep(0.25)
    path.write_text("".join(lines), encoding="utf-8")


ESEF = "https://filings.xbrl.org"
ESEF_CONCEPTS = {
    f"ifrs-full:{c}"
    for c in (
        "Revenue", "RevenueFromContractsWithCustomers", "InterestRevenueExpense", "ProfitLoss", "ProfitLossBeforeTax",
        "FinanceCosts", "Assets", "CurrentAssets", "Equity", "Liabilities", "CurrentLiabilities", "NoncurrentLiabilities",
        "CashAndCashEquivalents", "Inventories", "PurchaseOfPropertyPlantAndEquipmentClassifiedAsInvestingActivities",
        "NumberOfEmployees", "AverageNumberOfEmployees", "EmployeeBenefitsExpense",
        "RawMaterialsAndConsumablesUsed",
    )
}  # fmt: skip


def esef_facts(report: dict) -> list[list[str]]:
    """Rows concept, unit, period, value of the undimensioned facts (group totals) of an xBRL-JSON report."""
    rows = set()
    for fact in report.get("facts", {}).values():
        dims = fact["dimensions"]
        if dims.get("concept") in ESEF_CONCEPTS and not set(dims) - {"concept", "entity", "period", "unit", "language"}:
            rows.add((dims["concept"], dims.get("unit", ""), dims.get("period", ""), str(fact.get("value"))))
    return [list(r) for r in sorted(rows)]


def latest_filings(index: list[dict]) -> list[dict]:
    """The newest report with data of every firm (first part of the filing id), Austrian firms first."""
    best: dict[str, dict] = {}
    for filing in index:
        a = filing["attributes"]
        firm = a["fxo_id"].split("-")[0]
        if a["json_url"] and (firm not in best or a["period_end"] > best[firm]["period_end"]):
            best[firm] = a
    return sorted(best.values(), key=lambda a: (a["country"] != "AT", a["fxo_id"][::-1]))


def fetch_esef(out: pathlib.Path, hours: float) -> None:
    index = []
    for year in range(2020, 2027):
        path = out / f"filings-{year}.json"
        if not path.exists():
            write(path, get(f"{ESEF}/indexes/{path.name}"))
        index += json.loads(path.read_bytes())["data"]
    (out / "facts").mkdir(exist_ok=True)
    end = time.monotonic() + hours * 3600
    for a in latest_filings(index):
        path = out / "facts" / f"{a['fxo_id']}.json"
        if path.exists() or time.monotonic() > end:
            continue
        try:
            rows = esef_facts(json.loads(get(ESEF + urllib.parse.quote(a["json_url"]))))
        except (OSError, ValueError) as e:
            print(f"  {path.name}: {e}", file=sys.stderr, flush=True)
            continue
        path.write_text(json.dumps({"country": a["country"], "period_end": a["period_end"], "facts": rows}))


PROCUREMENT = {
    "bbg": "https://opendata.bbg.gv.at/kerndaten/bbg_kerndaten_viii-2-1.xml",
    "vemap": "https://bekanntmachungen.vemap.com/vemap-kdq-01.xml",
    # ogd.ankoe.at is left out: its robots.txt refuses AI agents by name (read on 2026-12-30). The owner fetches it
    # himself with pipeline/ankoe_download.py.
    "oebb": "https://www.provia.at/bieterportal/ExternalProViaOpenDataService/KerndatenQuelle/oebb",
    "asfinag": "https://www.provia.at/bieterportal/ExternalProViaOpenDataService/KerndatenQuelle/asfinag",
    "kerndaten-at": "https://kdq.kerndaten.at",
}
LEGAL_FORM = re.compile(
    r"\b(gmbh|g\.?m\.?b\.?h|ges\.?m\.?b\.?h|ag|aktiengesellschaft|kg|og|se|e\.?gen|gesellschaft|genossenschaft)\b",
    re.IGNORECASE,
)
AWARD_COLUMNS = ("notice", "date", "buyer", "buyer_id", "contractor", "contractor_id", "value", "currency", "cpv")


def notice_urls(index: str) -> list[str]:
    return [html.unescape(u.strip()) for u in re.findall(r"<item[^>]*>\s*<url>([^<]+)</url>", index)]


def register_number(text: str) -> str:
    """Austrian company register number in the form 191155k, or an empty string."""
    m = re.fullmatch(r"(?:FN)?0*(\d{1,6}[a-z])", re.sub(r"[\s.]", "", text), flags=re.IGNORECASE)
    return m[1].lower() if m else ""


def awards(notice: str, data: bytes) -> list[list[str]]:
    """Rows of a core data notice. Contractors with neither a register number nor a legal form in
    the name may be natural persons and are left out."""
    root = ET.fromstring(data)

    def texts(node: ET.Element, *path: str) -> list[str]:
        nodes = [node]
        for tag in path:
            nodes = [n for parent in nodes for n in parent.iter() if n.tag.rsplit("}", 1)[-1] == tag]
        return ["".join(n.itertext()).strip() for n in nodes]

    first = lambda values: values[0] if values else ""
    buyer = first(texts(root, "ADDRESS_CONTRACTING_BODY", "OFFICIALNAME"))
    buyer_id = register_number(first(texts(root, "ADDRESS_CONTRACTING_BODY", "NATIONALID")))
    cpv = next((n.get("CODE", "") for n in root.iter() if n.tag.endswith("CPV_CODE")), "")
    rows = []
    for award in (n for n in root.iter() if n.tag.rsplit("}", 1)[-1] == "AWARDED_CONTRACT"):
        value = next((n for n in award.iter() if n.tag.rsplit("}", 1)[-1] == "VAL_TOTAL"), None)
        amount, currency = ("", "") if value is None else (value.text or "", value.get("CURRENCY", ""))
        for c in (n for n in award.iter() if n.tag.rsplit("}", 1)[-1] == "ADDRESS_CONTRACTOR"):
            number = register_number(first(texts(c, "NATIONALID")))
            name = first(texts(c, "OFFICIALNAME"))
            if number or LEGAL_FORM.search(name):
                date = first(texts(award, "DATE_CONCLUSION_CONTRACT"))
                rows.append([notice, date, buyer, buyer_id, name, number, amount, currency, cpv])
    return rows


def fetch_links(out: pathlib.Path, hours: float) -> None:
    """Named supplier links: the CERTH table and the awards of Austrian public buyers (resumable, one request at a time)."""
    fetch_plain(out, {"certh-suppliers.csv": "https://zenodo.org/api/records/2561880/files/Suppliers.csv/content"})
    end = time.monotonic() + hours * 3600
    for name, url in PROCUREMENT.items():
        done_path, rows_path = out / f"awards-{name}-done.txt", out / f"awards-{name}.csv"
        done = set(done_path.read_text().split("\n")) if done_path.exists() else set()
        stop = min(end, time.monotonic() + hours * 3600 / len(PROCUREMENT))
        try:
            urls = notice_urls(get(url).decode("utf-8", "replace"))
        except OSError as e:
            print(f"  {name}: {e}", file=sys.stderr, flush=True)
            continue
        # a fixed pseudo-random order, so that an interrupted download is still a fair sample
        urls.sort(key=lambda u: hashlib.sha256(u.encode()).digest())
        new = not rows_path.exists()
        with rows_path.open("a", newline="", encoding="utf-8") as rows, done_path.open("a") as log:
            table = csv.writer(rows)
            if new:
                table.writerow(AWARD_COLUMNS)
            for u in urls:
                if u in done or time.monotonic() > stop:
                    continue
                try:
                    table.writerows(awards(u, get(u, timeout=30)))
                except (OSError, ET.ParseError) as e:
                    print(f"  {u}: {e}", file=sys.stderr, flush=True)
                    continue
                log.write(u + "\n")
                rows.flush()
                log.flush()
                time.sleep(0.2)
        print(f"  {name}: {len(urls)} notices listed", flush=True)


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """A redirect would send the key to another address."""

    def redirect_request(self, *args):
        return None


def soap(operation: str, field: str, value: str) -> bytes:
    """Request of the service, SOAP 1.2: `SucheUrkunde` with `FNR`, `Urkunde` with `KEY`."""
    name = f"{operation.upper()}REQUEST"
    return (
        '<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" '
        f'xmlns:r="{FIRMENBUCH_NS}{operation}Request"><soap:Header/><soap:Body><r:{name}>'
        f"<r:{field}>{html.escape(value)}</r:{field}></r:{name}></soap:Body></soap:Envelope>"
    ).encode()


def local(node: ET.Element) -> str:
    return node.tag.rsplit("}", 1)[-1]


def newest_accounts(answer: bytes) -> str | None:
    """Key of the newest annual accounts (document type 48) in XML."""
    found = []
    for r in (n for n in ET.fromstring(answer).iter() if local(n) == "ERGEBNIS"):
        v = {local(n): (n.text or "").strip() for n in r.iter()}
        if v.get("CODE") == "48" and v.get("DATEIENDUNG", "").lower() == "xml":
            found.append((v.get("STICHTAG", ""), v["KEY"]))
    return max(found)[1] if found else None


# Parts of a document about people (signatures, contacts); their numbers are not kept.
PERSONAL = re.compile(r"PERS|NAME|UNTERZ|UNTERSCHR|GEB|TEL|FAX|MAIL|PLZ|STRASSE|ADRESSE|ANSCHRIFT|SVNR", re.IGNORECASE)


def figures(document: bytes) -> list[tuple[str, str]]:
    """Path and value of every number of the accounts. Names, dates, texts and the parts about persons are left out."""
    out = []

    def walk(node: ET.Element, path: str) -> None:
        path = f"{path}/{local(node)}"
        if PERSONAL.search(local(node)):
            return
        text = (node.text or "").strip()
        if len(node) == 0 and re.fullmatch(r"-?\d+([.,]\d+)?", text):
            out.append((path, text))
        for child in node:
            walk(child, path)

    walk(ET.fromstring(document), "")
    return out


def fetch_firmenbuch(out: pathlib.Path, key: str) -> None:
    """Figures of the newest annual accounts of the named firms of the model, one file a firm (resumable, one request at a time)."""
    inputs = ROOT / "data/processed/austria/economy"
    with open(inputs / "inputs/firms.csv", newline="") as f:
        named = {r["id"] for r in csv.DictReader(f)}
    with open(inputs / "entities_austria.csv", newline="") as f:
        numbers = {r["lei"]: r["register_number"] for r in csv.DictReader(f) if r["lei"] in named}
    opener = urllib.request.build_opener(_NoRedirect)

    def call(body: bytes) -> bytes:
        headers = {"User-Agent": USER_AGENT, "X-API-KEY": key, "Content-Type": "application/soap+xml;charset=UTF-8"}
        with opener.open(urllib.request.Request(FIRMENBUCH, data=body, headers=headers), timeout=60) as reply:
            return reply.read()

    for lei, number in sorted(numbers.items()):
        path = out / f"{lei}.csv"
        if path.exists() or not re.fullmatch(r"\d{1,6}[a-z]", number):
            continue
        try:
            accounts = newest_accounts(call(soap("SucheUrkunde", "FNR", number)))
            time.sleep(1)
            rows = []
            if accounts:
                answer = ET.fromstring(call(soap("Urkunde", "KEY", accounts)))
                content = next((n.text for n in answer.iter() if local(n) == "CONTENT"), None)
                rows = figures(base64.b64decode(content)) if content else []
                time.sleep(1)
        except urllib.error.HTTPError as e:
            # 401: key refused; 429: load limit of the service. A later run resumes.
            if e.code in (401, 403, 429):
                raise SystemExit(f"Firmenbuch: stopped with HTTP status {e.code}") from None
            print(f"  {lei}: HTTP status {e.code}", flush=True)
            continue
        text = io.StringIO()
        csv.writer(text).writerows([("item", "value"), *rows])
        write(path, text.getvalue().encode())


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--folders", default=",".join(SOURCES))
    parser.add_argument("--links-hours", type=float, default=1.0, help="time limit of the procurement notices")
    parser.add_argument("--esef-hours", type=float, default=2.0, help="time limit of the report downloads")
    args = parser.parse_args()
    for folder in args.folders.split(","):
        out = RAW / folder
        if folder == "economy-firmenbuch" and not os.environ.get(FIRMENBUCH_KEY):
            print(f"economy-firmenbuch: skipped, {FIRMENBUCH_KEY} is not set", flush=True)
            continue
        out.mkdir(parents=True, exist_ok=True)
        print(folder, flush=True)
        if folder == "economy-eurostat":
            fetch_eurostat(out, TABLES)
        elif folder == "economy-prices":
            fetch_eurostat(out, PRICE_TABLES)
            fetch_plain(out, PRICE_FILES)
        elif folder == "economy-world":
            fetch_plain(out, WORLD_FILES)
        elif folder == "economy-firmenbuch":
            fetch_firmenbuch(out, os.environ[FIRMENBUCH_KEY])
        elif folder == "economy-regional":
            fetch_eurostat(out, STATE_TABLES)
        elif folder == "economy-water":
            fetch_eurostat(out, WATER_TABLES)
        elif folder == "economy-watercosts":
            fetch_eurostat(out, WATER_COST_TABLES)
            fetch_plain(out, WATER_COST_FILES)
        elif folder == "economy-statistik-austria":
            fetch_plain(out, {f"{k}.csv": v for k, v in STATISTIK.items()})
        elif folder == "economy-oenb":
            base = "https://www.oenb.at/oearb/jahresabschluss/download"
            fetch_plain(out, {name: f"{base}?systematik={s}&subValue=ALL&kennzahlen=ALL&unternehmen=ALL&statistik=ALL"
                              for name, s in OENB.items()})
        elif folder == "economy-outlook":
            fetch_plain(out, OUTLOOK, {"Accept": "application/vnd.sdmx.data+csv, */*;q=0.5"})
        elif folder == "economy-links":
            fetch_links(out, args.links_hours)
        elif folder == "economy-pwt":
            meta = json.loads(get("https://dataverse.nl/api/datasets/:persistentId/?persistentId=doi:10.34894/FABVLR"))
            files = {f["dataFile"]["filename"]: f"https://dataverse.nl/api/access/datafile/{f['dataFile']['id']}"
                     for f in meta["data"]["latestVersion"]["files"]
                     if re.fullmatch(r"pwt110\.(xlsx|tab)", f["dataFile"]["filename"])}
            fetch_plain(out, files)
        elif folder == "economy-maddison":
            fetch_plain(out, {"mpd2023_web.xlsx": "https://dataverse.nl/api/access/datafile/421302"})
        elif folder == "economy-gleif":
            fetch_gleif(out)
        elif folder == "economy-wikidata":
            fetch_wikidata(out)
        elif folder == "economy-esef":
            fetch_esef(out, args.esef_hours)
        elif folder == "economy-sec":
            fetch_sec(out)
        else:
            raise SystemExit(f"unknown folder {folder}")
        source = out / "SOURCE.txt"
        if not source.exists():
            source.write_text(f"{SOURCES[folder]}\nFetched {datetime.date.today()} by pipeline/economy_download.py\n")


if __name__ == "__main__":
    main()
