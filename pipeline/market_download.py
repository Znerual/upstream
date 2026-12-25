"""Downloads the open data of docs/research/news-data.md and docs/research/market-data.md whose terms allow shipping (no processing).

Folders (each with an entry in pipeline/raw_sources.toml and a SOURCE.txt):

- market-eurostat: stocks, transactions and revaluations of shares in the financial accounts of Austria, the euro area and Germany,
  distributed income and profits of the Austrian sectors, long-term interest rates (CC BY 4.0). The stock of listed shares and its
  transactions give an implicit price index of the listed Austrian shares: r = (stock - transactions) / stock before - 1.
- market-epu: Economic Policy Uncertainty indices of Europe and of all countries (Baker, Bloom and Davis, CC BY 4.0).
- market-gpr: Geopolitical Risk index (Caldara and Iacoviello, CC BY).
- market-gdelt: sums of the GDELT 1.0 events by day for Austria, Germany and the world (free use with citation and link). The archives
  are about 15 GB; they are streamed and only the sums are kept: all files to March 2013, afterwards every fourth day.
- market-wikipedia: daily page views of articles of the German Wikipedia from July 2015 (Wikimedia Analytics API, CC0 1.0).
- market-wikidata: companies listed at the Wiener Boerse with ISIN and LEI (Wikidata, CC0 1.0).
- market-hanze: floods with impacts in Europe 1870 to 2025 (HANZE 3.1, CC BY 4.0), for the dates of the floods.

Files that exist are kept, so the script resumes. Usage:
  uv run --project pipeline python -I pipeline/market_download.py [--folders market-eurostat,market-epu] [--out data/raw]
"""

import argparse
import collections
import csv
import datetime
import hashlib
import io
import json
import pathlib
import sys
import time
import urllib.error
import urllib.parse
import zipfile
from collections.abc import Iterable

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from economy_download import RAW, fetch_eurostat, fetch_plain, get, write

SHARES = "F5,F51,F511,F512,F52"
TABLES: dict[str, tuple[str, dict[str, str]]] = {
    f"nasq_10_f_{kind}-{geo}": (f"nasq_10_f_{kind}", {"geo": geo, "na_item": SHARES})
    for kind in ("bs", "tr", "gl")
    for geo in ("AT", "EA20", "DE")
} | {
    "nasq_10_nf_tr-AT": ("nasq_10_nf_tr", {"geo": "AT", "na_item": "D42,D4,B2A3G,B4G,B1G"}),
    "irt_lt_mcby_m-area": ("irt_lt_mcby_m", {"geo": "AT,DE,EA"}),
    "irt_h_cgby_q": ("irt_h_cgby_q", {"geo": "AT,DE"}),
}
EPU = {
    name: f"https://www.policyuncertainty.com/media/{name}"
    for name in ("Europe_Policy_Uncertainty_Data.xlsx", "All_Country_Data.xlsx")
}
GPR = {"data_gpr_export.xls": "https://www.matteoiacoviello.com/gpr_files/data_gpr_export.xls"}
HANZE = {"HANZE_events_v3_1.csv": "https://zenodo.org/api/records/25014146/files/HANZE_events_v3_1.csv/content"}
GDELT = "http://data.gdeltproject.org/events/"
GDELT_DAILY_START = datetime.date(2013, 4, 1)
# FIPS codes of GDELT: AU is Austria, GM is Germany.
GDELT_AREAS = ("AU", "GM")
PAGEVIEWS = "https://wikimedia.org/api/rest_v1/metrics/pageviews/per-article/de.wikipedia/all-access/user"
ARTICLES = (
    "Hochwasser", "Dürre", "Stromausfall", "Inflation", "Rezession", "Wirtschaftskrise", "Insolvenz", "Kurzarbeit",
    "Energiekrise", "Strompreis", "Trinkwasser", "Nitrat", "Austrian_Traded_Index", "Börsenkrach", "Signa_Holding",
    "Nationalratswahl_in_Österreich_2019", "Nationalratswahl_in_Österreich_2024",
)  # fmt: skip
WIKIDATA = "https://query.wikidata.org/sparql"
# Q698535: Wiener Boerse; P414 stock exchange, P946 ISIN, P1278 LEI, P580 and P582 start and end.
LISTED = """SELECT DISTINCT ?c ?cLabel ?isin ?lei ?start ?end WHERE { ?c p:P414 ?s. ?s ps:P414 wd:Q698535.
OPTIONAL { ?s pq:P580 ?start } OPTIONAL { ?s pq:P582 ?end } OPTIONAL { ?c wdt:P946 ?isin } OPTIONAL { ?c wdt:P1278 ?lei }
SERVICE wikibase:label { bd:serviceParam wikibase:language "de,en". } }"""
SOURCES = {
    "market-eurostat": "Eurostat, https://ec.europa.eu/eurostat; CC BY 4.0 with the exceptions of the copyright notice",
    "market-epu": "Economic Policy Uncertainty, https://www.policyuncertainty.com; Baker, Bloom and Davis (2016) and the "
    "authors of the national indices named in the files; CC BY 4.0",
    "market-gpr": "Caldara and Iacoviello, Geopolitical Risk Index, https://www.matteoiacoviello.com/gpr.htm; CC BY",
    "market-gdelt": "The GDELT Project, https://www.gdeltproject.org/; unlimited use with citation and link; sums by day, "
    "computed while streaming",
    "market-wikipedia": "Wikimedia Foundation, Analytics API (page views); CC0 1.0",
    "market-wikidata": "Wikidata, https://www.wikidata.org/wiki/Wikidata:Licensing; CC0 1.0",
    "market-hanze": "Paprotny et al., HANZE 3.1, doi:10.5281/zenodo.25014146; CC BY 4.0",
}


def gdelt_files(md5sums: str) -> dict[str, str]:
    """Name -> checksum of the archives to read: all yearly and monthly ones, and every fourth daily one (four and seven have no
    common factor, so all weekdays are covered equally)."""
    sums = {name: md5 for md5, name in (line.split() for line in md5sums.splitlines() if len(line.split()) == 2)}
    use = {}
    for name in sorted(sums):
        stem = name.split(".")[0]
        if not stem.isdigit() or len(stem) not in (4, 6, 8):
            continue
        if len(stem) == 8:
            day = datetime.datetime.strptime(stem, "%Y%m%d").date()
            if (day - GDELT_DAILY_START).days % 4:
                continue
        use[name] = sums[name]
    return use


def gdelt_sums(lines: Iterable[bytes], day: bytes | None) -> dict[tuple[str, str], list[float]]:
    """(day, area) -> events, mentions, sum of the tone, sum of tone x mentions, events of conflict (QuadClass 3 and 4). With `day`
    only events of that day count: the daily files also hold older events that were found late."""
    total: dict[tuple[str, str], list[float]] = collections.defaultdict(lambda: [0, 0, 0.0, 0.0, 0])
    for line in lines:
        cell = line.split(b"\t")
        try:
            mentions, tone, area = int(cell[31]), float(cell[34]), cell[51].decode()
        except (IndexError, ValueError):
            continue
        if day is not None and cell[1] != day:
            continue
        for key in ("ALL", *((area,) if area in GDELT_AREAS else ())):
            row = total[cell[1].decode(), key]
            row[0] += 1
            row[1] += mentions
            row[2] += tone
            row[3] += tone * mentions
            row[4] += cell[29] in (b"3", b"4")
    return dict(total)


def fetch_gdelt(out: pathlib.Path) -> None:
    for name, md5 in gdelt_files(get(GDELT + "md5sums").decode()).items():
        stem = name.split(".")[0]
        path = out / f"{stem}.csv"
        if path.exists():
            continue
        body = get(GDELT + name)
        if hashlib.md5(body).hexdigest() != md5:
            print(f"  {name}: checksum differs", file=sys.stderr, flush=True)
            continue
        archive = zipfile.ZipFile(io.BytesIO(body))
        with archive.open(archive.namelist()[0]) as lines:
            total = gdelt_sums(lines, stem.encode() if len(stem) == 8 else None)
        text = io.StringIO()
        table = csv.writer(text, lineterminator="\n")
        table.writerow(["day", "area", "events", "mentions", "tone", "tone_mentions", "conflict"])
        table.writerows([*key, *(round(x, 3) for x in row)] for key, row in sorted(total.items()))
        write(path, text.getvalue().encode())


def fetch_wikipedia(out: pathlib.Path) -> None:
    end = datetime.date.today() - datetime.timedelta(days=2)
    for article in ARTICLES:
        path = out / f"{article}.csv"
        if path.exists():
            continue
        try:
            items = json.loads(get(f"{PAGEVIEWS}/{urllib.parse.quote(article, safe='')}/daily/20150701/{end:%Y%m%d}"))["items"]
        except urllib.error.HTTPError as e:
            print(f"  {article}: FAILED {e}", file=sys.stderr, flush=True)
            continue
        write(path, ("day,views\n" + "".join(f"{i['timestamp'][:8]},{i['views']}\n" for i in items)).encode())
        time.sleep(1)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--folders", default=",".join(SOURCES))
    parser.add_argument("--out", type=pathlib.Path, default=RAW, help="parent folder (default: data/raw)")
    args = parser.parse_args()
    for folder in args.folders.split(","):
        if folder not in SOURCES:
            raise SystemExit(f"unknown folder {folder}")
        out = args.out / folder
        out.mkdir(parents=True, exist_ok=True)
        print(folder, flush=True)
        if folder == "market-eurostat":
            fetch_eurostat(out, TABLES)
        elif folder == "market-epu":
            fetch_plain(out, EPU)
        elif folder == "market-gpr":
            fetch_plain(out, GPR)
        elif folder == "market-gdelt":
            fetch_gdelt(out)
        elif folder == "market-wikipedia":
            fetch_wikipedia(out)
        elif folder == "market-wikidata":
            query = urllib.parse.urlencode({"query": LISTED})
            fetch_plain(out, {"listed.csv": f"{WIKIDATA}?{query}"}, {"Accept": "text/csv"})
        elif folder == "market-hanze":
            fetch_plain(out, HANZE)
        source = out / "SOURCE.txt"
        if not source.exists():
            source.write_text(f"{SOURCES[folder]}\nFetched {datetime.date.today()} by pipeline/market_download.py\n")


if __name__ == "__main__":
    main()
