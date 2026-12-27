"""Downloads the open data of the transport links (docs/research/transport.md, sections 1 and 9), no processing beyond a cut.

Folders (each with a SOURCE.txt: address, date, licence sentence and checksum of every file):

- transport-gip: main roads (functional classes 0 to 2), railways and their nodes from the GIP routing export of Austria (CC BY 4.0,
  "Datenquelle: gip.gv.at"). The archive has 5.5 GB; its two members are read by HTTP range and only the kept rows are stored.
- transport-eurostat: road and rail freight of Austria by region, goods, distance class and partner (CC BY 4.0).
- transport-comext: trade in tonnes between other countries, for the transit (Eurostat Comext DS-045409, CC BY 4.0).

Files that exist are kept. `--out DIR` writes into another root than data/raw (a worktree whose data/raw is a link into the main
checkout must not write through it). Usage:
  uv run --project pipeline python -I pipeline/transport_download.py [--out data/logs/transport/fetched] [--folders transport-gip]
"""

import argparse
import csv
import datetime
import gzip
import hashlib
import io
import pathlib
import sys
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw"
# A generic name: requests to other services carry no name of a project or a person.
USER_AGENT = "generic-data-fetch/0.1"
GIP = "https://open.gip.gv.at/ogd/A_routingexport_ogd_split.zip"
EUROSTAT = "https://ec.europa.eu/eurostat/api/dissemination/sdmx/3.0/data/dataflow/ESTAT"
COMEXT = "https://ec.europa.eu/eurostat/api/comext/dissemination/sdmx/2.1/data"
QUERY = "compress=false&format=csvdata&formatVersion=2.0"
# NUTS 3 regions of Austria (NUTS 2021).
REGIONS = ",".join(f"AT{r}" for r in (111, 112, 113, 121, 122, 123, 124, 125, 126, 127, 130, 211, 212, 213, 221, 222, 223, 224, 225,
                                      226, 311, 312, 313, 314, 315, 321, 322, 323, 331, 332, 333, 334, 335, 341, 342))
# Reporting countries, and their partners south of the Alps and in the east: imports and exports together give both directions.
REPORTERS = "DE+NL+BE+DK+SE+PL+CZ+SK+HU+SI+HR+RO+BG"
PARTNERS = "IT+SI+HR+HU+RO+BG+XS+BA+TR+GR+CH"
LICENCE = "Eurostat copyright notice: reuse authorised with the source acknowledged (CC BY 4.0)."
SOURCES: dict[str, tuple[str, dict[str, str]]] = {
    "transport-eurostat": (
        LICENCE,
        {f"{table}.csv": f"{EUROSTAT}/{table}/1.0/*?c[geo]={REGIONS if table in ('road_go_na_rl3g', 'road_go_na_ru3g') else 'AT'}"
                         f"&c[TIME_PERIOD]=ge:2022&{QUERY}"
         for table in ("road_go_na_rl3g", "road_go_na_ru3g", "road_go_na_dctg", "rail_go_grpgood", "rail_go_intcmgn", "rail_go_intgong",
                       "rail_go_trsorde")},
    ),
    "transport-comext": (
        f"{LICENCE} The exception for eight-digit data declared by Austria does not apply (totals of other countries).",
        {"trade-2022.csv": f"{COMEXT}/DS-045409/A.{REPORTERS}.{PARTNERS}.TOTAL.1+2.QUANTITY_IN_100KG?startPeriod=2022&endPeriod=2022"
                           "&format=SDMX-CSV"},
    ),
}
LINK_COLUMNS = ["SHORT_ID", "NODE_FROM_SHORT_ID", "NODE_TO_SHORT_ID", "SPEED_TOW_CAR", "SPEED_BKW_CAR", "ACCESS_TOW", "ACCESS_BKW", "LENGTH",
                "FUNCTIONAL_CLASS", "CONSTRUCTION_STATE", "LEVEL_INTERMEDIATE"]
RAIL_BIT = 16


class Remote(io.RawIOBase):
    """A file on a server that answers HTTP range requests, readable at any place."""

    def __init__(self, url: str):
        self.url, self.pos = url, 0
        head = urllib.request.Request(url, method="HEAD", headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(head, timeout=60) as answer:
            self.size, self.modified = int(answer.headers["Content-Length"]), answer.headers.get("Last-Modified", "unknown")

    def seekable(self) -> bool:
        return True

    def readable(self) -> bool:
        return True

    def tell(self) -> int:
        return self.pos

    def seek(self, offset: int, whence: int = 0) -> int:
        self.pos = (0, self.pos, self.size)[whence] + offset
        return self.pos

    def readinto(self, buffer) -> int:
        if self.pos >= self.size or not len(buffer):
            return 0
        end = min(self.pos + len(buffer), self.size) - 1
        request = urllib.request.Request(self.url, headers={"User-Agent": USER_AGENT, "Range": f"bytes={self.pos}-{end}"})
        with urllib.request.urlopen(request, timeout=300) as answer:
            block = answer.read()
        buffer[:len(block)] = block
        self.pos += len(block)
        return len(block)


def idf_rows(text):
    """Rows of a table in the IDF format of the GIP: `atr` names the columns, `rec` holds a record."""
    head: list[str] = []
    for row in csv.reader(text, delimiter=";", quotechar='"'):
        if row and row[0] == "atr":
            head = row[1:]
        elif row and row[0] == "rec":
            yield dict(zip(head, row[1:], strict=False))


def kept(link: dict) -> bool:
    """Main road (functional class 0 to 2) or railway."""
    access = int(link["ACCESS_TOW"] or 0) | int(link["ACCESS_BKW"] or 0)
    return bool(access & RAIL_BIT) or 0 <= int(link["FUNCTIONAL_CLASS"] or -1) <= 2


def fetch_gip(folder: pathlib.Path) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    links, nodes = folder / "links.csv.gz", folder / "nodes.csv.gz"
    if links.exists() and nodes.exists():
        return
    remote = Remote(GIP)
    archive = zipfile.ZipFile(io.BufferedReader(remote, 32 << 20))
    used = set()

    def rows(member: str):
        return idf_rows(io.TextIOWrapper(archive.open(member), "utf-8-sig", errors="replace"))

    with gzip.open(folder / "links.part", "wt", newline="") as f:
        out = csv.writer(f)
        out.writerow(LINK_COLUMNS)
        for link in rows("idf_LINK.txt"):
            if kept(link):
                out.writerow([link[c] for c in LINK_COLUMNS])
                used |= {link["NODE_FROM_SHORT_ID"], link["NODE_TO_SHORT_ID"]}
    with gzip.open(folder / "nodes.part", "wt", newline="") as f:
        out = csv.writer(f)
        out.writerow(["id", "lon", "lat", "z"])
        for node in rows("idf_NODE.txt"):
            if node["SHORT_ID"] in used:
                out.writerow([node["SHORT_ID"], node["X"], node["Y"], node["Z"]])
    (folder / "links.part").rename(links)
    (folder / "nodes.part").rename(nodes)
    (folder / "SOURCE.txt").write_text(
        "GIP.at, routing export of Austria (data set A, split). CC BY 4.0, attribution 'Datenquelle: gip.gv.at'. Cut: functional classes 0 to 2 "
        "and railways.\n"
        f"Fetched {datetime.date.today().isoformat()} by pipeline/transport_download.py; {GIP}, last modified {remote.modified}\n"
        + "".join(f"{p.name}  sha256 {sha256(p)}\n" for p in (links, nodes)))
    print(f"  {len(used)} nodes", flush=True)


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while block := f.read(1 << 20):
            h.update(block)
    return h.hexdigest()


def fetch(folder: pathlib.Path, licence: str, files: dict[str, str]) -> bool:
    """Fetches the missing files; false when one failed."""
    folder.mkdir(parents=True, exist_ok=True)
    lines, good = [licence, f"Fetched {datetime.date.today().isoformat()} by pipeline/transport_download.py"], True
    for name, url in files.items():
        path = folder / name
        if not path.exists():
            part = path.with_suffix(".part")
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": USER_AGENT}), timeout=600) as answer:
                    part.write_bytes(answer.read())
            except OSError as e:
                print(f"  {name}: FAILED {e}", file=sys.stderr, flush=True)
                good = False
                continue
            part.rename(path)
            print(f"  {name}: {path.stat().st_size // 1024} KB", flush=True)
        lines.append(f"{name}  {url}  sha256 {sha256(path)}")
    (folder / "SOURCE.txt").write_text("\n".join(lines) + "\n")
    return good


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", type=pathlib.Path, default=RAW, help="root of the raw folders (default data/raw)")
    parser.add_argument("--folders", help="comma-separated folders (default: all)")
    args = parser.parse_args()
    if args.out == RAW and args.out.resolve() != args.out.absolute():
        sys.exit(f"{RAW} is a link: give --out, so that nothing is written through it")
    good = True
    for name in args.folders.split(",") if args.folders else ["transport-gip", *SOURCES]:
        print(name, flush=True)
        if name == "transport-gip":
            fetch_gip(args.out / name)
        else:
            good &= fetch(args.out / name, *SOURCES[name])
    if not good:
        sys.exit(1)


if __name__ == "__main__":
    main()
