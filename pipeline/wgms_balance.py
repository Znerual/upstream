"""Annual glacier mass balance series from the WGMS Fluctuations of Glaciers database (never shipped).

Writes a CSV `hydro_year_end,balance_mm` (glacier-wide specific balance, mm w.e.; year the balance
year ends) for one glacier of `mass_balance.csv` of the FoG database, identified by its WGMS
glacier id. The database stores m w.e.; the script converts to mm w.e. The zip is cached in
`data/raw/wgms/`.

Data: WGMS (2026): Fluctuations of Glaciers Database, World Glacier Monitoring Service, Zurich,
doi:10.5904/wgms-fog-2026-02-10. Terms (wgms.ch, data_databaseversions, checked 2026-11):
"Open access under the requirement of correct citation". The data are used offline for the
calibration and validation of the model and not shipped with the game.

Usage: uv run --project pipeline python -I pipeline/wgms_balance.py OUT.csv --glacier-id 489
"""

import argparse
import csv
import io
import pathlib
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
URL = "https://wgms.ch/downloads/DOI-WGMS-FoG-2026-02-10.zip"
CACHE = ROOT / "data/raw/wgms/DOI-WGMS-FoG-2026-02-10.zip"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--glacier-id", required=True)
    args = parser.parse_args()
    if not CACHE.exists():
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        print(f"downloading {URL}")
        CACHE.write_bytes(urllib.request.urlopen(URL, timeout=300).read())
    with zipfile.ZipFile(CACHE) as archive:
        name = next(n for n in archive.namelist() if n.endswith("data/mass_balance.csv"))
        text = io.TextIOWrapper(archive.open(name), encoding="utf-8")
        rows = {
            int(r["year"]): 1000.0 * float(r["annual_balance"])
            for r in csv.DictReader(text)
            if r["glacier_id"] == args.glacier_id and r["annual_balance"]
        }
    if not rows:
        raise SystemExit(f"no annual balance for WGMS glacier id {args.glacier_id}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["hydro_year_end", "balance_mm"])
        for year in sorted(rows):
            writer.writerow([year, f"{rows[year]:.1f}"])
    print(f"{args.out}: {len(rows)} years {min(rows)}-{max(rows)}")


if __name__ == "__main__":
    main()
