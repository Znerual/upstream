"""Downloads the open data of the supply chains of the economic model (docs/research/supply-chains.md), no processing.

Folders (each with a SOURCE.txt: address, date, licence sentence and checksum of every file):

- economy-regional-trade: "European Multi Regional Input Output Data for 2008-2018" (Huang and Koutroumpis 2023, Zenodo 7765776,
  CC BY 4.0). The archive holds the trade between the NUTS 2 regions of 2013 by ten groups of industries (PBL Netherlands
  Environmental Assessment Agency) and nine regional tables of Austria that the authors obtained from others; the latter are used
  offline only.
- economy-world (additions): imports of goods that Austria reports, by partner and two-digit product, by year and, for the
  partners of MONTHLY_PARTNERS, by month (Eurostat Comext DS-059366; CC BY 4.0, the copyright notice excludes only the data that
  Austria declares at eight digits).
- economy-stocks: Annual Business Survey of the United Kingdom, sections A to S (Office for National Statistics; Open Government
  Licence v3.0): turnover and stocks at the beginning and the end of the year by division, 2008 to 2024.
- economy-criticality: reproduction package of Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022), Forecasting the
  propagation of pandemic shocks with a dynamic input-output model (Zenodo 7113762, CC BY 4.0), 560 MB: the ratings of every input
  of every industry as critical, important or not (survey of IHS Markit analysts) and the stocks by industry. Only on request
  (`--folders economy-criticality`).
- economy-ted: award notices of the Tenders Electronic Daily of the European Union, yearly files (free reuse for commercial and
  non-commercial purposes, legal notice of ted.europa.eu); only with --ted, 90 to 110 MB a year.

Files that exist are kept. `--out DIR` writes into another root than data/raw (a worktree whose data/raw is a link into the main
checkout must not write through it). Usage:
  uv run --project pipeline python -I pipeline/chains_download.py [--out data/logs/chains/raw] [--ted 2021,2022,2023]
"""

import argparse
import datetime
import hashlib
import pathlib
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw"
USER_AGENT = "upstream-pipeline/0.1 (reproducible data fetch)"
COMEXT = "https://ec.europa.eu/eurostat/api/comext/dissemination/sdmx/2.1/data"
# Goods by CPA division, as in economy_download.py.
CPA_GOODS = "+".join(f"{k:02d}" for k in (*range(1, 4), *range(5, 9), *range(10, 33), 35, 38, 58, 59, 90))
# Partners whose months are kept: the large suppliers outside the euro area and the neighbours, for the recorded episodes.
MONTHLY_PARTNERS = "CN+JP+KR+TW+VN+MY+TH+SG+IN+RU+UA+US+GB+CH+CZ+HU+PL+TR+DE+IT+WORLD"

SOURCES: dict[str, tuple[str, dict[str, str]]] = {
    "economy-regional-trade": (
        ("Huang and Koutroumpis 2023, European Multi Regional Input Output Data for 2008-2018, Zenodo record 7765776; licence field of "
        "the record: Creative Commons Attribution 4.0 International. The regional tables of Austria in Code/Technical validation come "
        "from third parties and are used offline only."),
        {"compress.zip": "https://zenodo.org/api/records/7765776/files/compress.zip/content"},
    ),
    "economy-world": (
        ("Eurostat Comext, DS-059366 (EU trade since 2002 by CPA 2.1); copyright notice of Eurostat: reuse 'for commercial or "
        "non-commercial purposes is authorised provided the source is acknowledged', except trade data of Austria at eight digits of "
        "the Combined Nomenclature."),
        {
            "imports-AT.csv": f"{COMEXT}/DS-059366/A.AT..{CPA_GOODS}.1.VALUE_EUR?format=SDMX-CSV",
            "imports-AT-monthly.csv": f"{COMEXT}/DS-059366/M.AT.{MONTHLY_PARTNERS}.{CPA_GOODS}.1.VALUE_EUR?format=SDMX-CSV",
        },
    ),
    "economy-stocks": (
        ("Office for National Statistics, Annual Business Survey, UK non-financial business economy, sections A to S; footer of "
        "ons.gov.uk: 'All content is available under the Open Government Licence v3.0, except where otherwise stated.'"),
        {
            "abssectionsas.xlsx": "https://www.ons.gov.uk/file?uri=/businessindustryandtrade/business/businessservices/datasets/"
            "uknonfinancialbusinesseconomyannualbusinesssurveysectionsas/current/abssectionsas.xlsx",
        },
    ),
}
# Large, and read by no step of the package: only with --folders.
ON_REQUEST: dict[str, tuple[str, dict[str, str]]] = {
    "economy-criticality": (
        ("Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer 2022, reproduction code and data for 'Forecasting the propagation of "
        "pandemic shocks with a dynamic input-output model', Zenodo record 7113762; licence field of the record: Creative Commons "
        "Attribution 4.0 International."),
        {"covid19inputoutput.zip": "https://zenodo.org/api/records/7113762/files/covid19inputoutput.zip/content"},
    ),
    "economy-materials": (
        ("U.S. Census Bureau, Annual Survey of Manufactures 2021, tables AM1831BASIC01 and AM1831IVAL (inventories by stage of "
        "fabrication and cost of materials by NAICS industry); a work of the United States government, in the public domain "
        "(17 U.S.C. 105)."),
        {
            "AM1831BASIC01.zip": "https://www2.census.gov/programs-surveys/asm/data/2021/AM1831BASIC01.zip",
            "AM1831IVAL.zip": "https://www2.census.gov/programs-surveys/asm/data/2021/AM1831IVAL.zip",
        },
    ),
}
TED = (
    ("Publications Office of the European Union, TED contract award notices (CSV subset); legal notice of ted.europa.eu: the notices 'can "
    "be freely reused, for commercial or non-commercial purposes'."),
    "https://data.europa.eu/api/hub/store/data/ted-contract-award-notices-{year}.zip",
)


def raw_folder(name: str, extra: pathlib.Path | None = None) -> pathlib.Path:
    """Folder of a source: `data/raw/<name>` when it has the files, else the same folder under `extra` (downloads of a worktree
    before the merge), else under data/logs/chains/raw."""
    for root in (RAW, extra, ROOT / "data" / "logs" / "chains" / "raw"):
        if root is not None and (root / name).is_dir():
            return root / name
    return RAW / name


def get(url: str, path: pathlib.Path) -> None:
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    part = path.with_suffix(path.suffix + ".part")
    with urllib.request.urlopen(request, timeout=600) as response, part.open("wb") as out:
        while block := response.read(1 << 20):
            out.write(block)
    part.rename(path)


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while block := f.read(1 << 20):
            h.update(block)
    return h.hexdigest()


def fetch(folder: pathlib.Path, licence: str, files: dict[str, str]) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    lines = [licence, f"Fetched {datetime.date.today().isoformat()} by pipeline/chains_download.py"]
    for name, url in files.items():
        path = folder / name
        if not path.exists():
            try:
                get(url, path)
            except OSError as e:
                print(f"  {name}: FAILED {e}", file=sys.stderr, flush=True)
                continue
            print(f"  {name}: {path.stat().st_size // 1024} KB", flush=True)
        lines.append(f"{name}  {url}  sha256 {sha256(path)}")
    note = folder / "SOURCE.txt"
    old = note.read_text().split("\n") if note.exists() else []
    # Lines of files fetched by other scripts stay.
    keep = [line for line in old[2:] if line and line.split("  ")[0] not in files]
    note.write_text("\n".join(lines + keep) + "\n")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", type=pathlib.Path, default=RAW, help="root of the raw folders (default data/raw)")
    parser.add_argument("--folders", help="comma-separated folders (default: all without economy-ted)")
    parser.add_argument("--ted", help="comma-separated years of the TED award notices")
    args = parser.parse_args()
    if args.out.resolve() != args.out.absolute() and args.out == RAW:
        sys.exit(f"{RAW} is a link: give --out, so that nothing is written through it")
    for name in (args.folders.split(",") if args.folders else SOURCES):
        licence, files = (SOURCES | ON_REQUEST)[name]
        print(name, flush=True)
        fetch(args.out / name, licence, files)
    if args.ted:
        licence, url = TED
        print("economy-ted", flush=True)
        fetch(args.out / "economy-ted", licence, {f"awards-{y}.zip": url.format(year=y) for y in args.ted.split(",")})


if __name__ == "__main__":
    main()
