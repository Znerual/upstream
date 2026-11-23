"""Annual glacier mass balance series from the WGMS Fluctuations of Glaciers database (never shipped).

Writes a CSV `hydro_year_end,balance_mm` (glacier-wide specific balance, mm w.e.; year the balance
year ends) for one glacier of `mass_balance.csv` of the FoG database, identified by its WGMS
glacier id. The database stores m w.e.; the script converts to mm w.e. The zip is cached in
`data/raw/wgms/`.

Data: WGMS (2026): Fluctuations of Glaciers Database, World Glacier Monitoring Service, Zurich,
doi:10.5904/wgms-fog-2026-02-10. Terms (wgms.ch, data_databaseversions, checked 2026-11):
"Open access under the requirement of correct citation". The data are used offline for the
calibration and validation of the model and not shipped with the game.

`--field ela` writes the equilibrium-line altitude instead (`hydro_year_end,ela_m`, m a.s.l., as
reported; years whose ELA lies above the glacier are reported by the WGMS as the top elevation), used to
check the satellite end-of-summer snowline (`upstream-cli glacier albedo --ela`).

Usage: uv run --project pipeline python -I pipeline/wgms_balance.py OUT.csv --glacier-id 489 [--field ela]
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
    parser.add_argument("--field", choices=["annual_balance", "ela"], default="annual_balance")
    args = parser.parse_args()
    if not CACHE.exists():
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        print(f"downloading {URL}")
        CACHE.write_bytes(urllib.request.urlopen(URL, timeout=300).read())
    with zipfile.ZipFile(CACHE) as archive:
        name = next(n for n in archive.namelist() if n.endswith("data/mass_balance.csv"))
        text = io.TextIOWrapper(archive.open(name), encoding="utf-8")
        factor = 1000.0 if args.field == "annual_balance" else 1.0
        rows = {
            int(r["year"]): factor * float(r[args.field])
            for r in csv.DictReader(text)
            if r["glacier_id"] == args.glacier_id and r[args.field]
        }
    if not rows:
        raise SystemExit(f"no {args.field} for WGMS glacier id {args.glacier_id}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["hydro_year_end", "balance_mm" if args.field == "annual_balance" else "ela_m"])
        for year in sorted(rows):
            writer.writerow([year, f"{rows[year]:.1f}"])
    print(f"{args.out}: {len(rows)} years {min(rows)}-{max(rows)}")


if __name__ == "__main__":
    main()
