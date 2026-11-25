"""Exports the facility and release tables of one country from the EEA Industrial Reporting database (v16) as CSV.

Format conversion only: the two tables are written unchanged (the source's column names), restricted to the
facilities of one country, as the input of `eprtr_convert.py`.

Source: the EEA dataset "Industrial Reporting under the Industrial Emissions Directive 2010/75/EU and European
Pollutant Release and Transfer Register Regulation (EC) No 166/2006", version 16 (2007-2024), DOI
10.2909/657ac3cb-affa-4295-a4a9-27b4f539adab, CC BY 4.0, copyright holder the European Environment Agency. The EEA
hosts (sdi.eea.europa.eu, discodata) were unreachable in November 2026; the file read here is the unchanged copy of
the same tables as one DuckDB database on Zenodo (A. A. Eftekhari, "EPRTR dataset ver. 16 as a DuckDB file", DOI
10.5281/zenodo.19151109, CC BY 4.0; docs/verification.md section 10).

Tables read: `2_ProductionFacility` (one row per facility: Facility_INSPIRE_ID, nameOfFeature, countryCode,
pointGeometryLat/Lon, mainActivityCode, ...) and `2f_PollutantRelease` (Facility_INSPIRE_ID, reportingYear,
pollutantCode, pollutantName, medium, totalPollutantQuantityKg, accidentalPollutantQuantityKG, ...). The transfer
tables (`2g`, `2h`) are not exported (see eprtr_convert.py).

Writes OUT_DIR/facilities.csv and OUT_DIR/releases.csv.

Usage: uv run --project pipeline --with duckdb python -I pipeline/eprtr_duckdb_export.py DB OUT_DIR [--country AT]
The database is an untrusted download: it is opened read only and only queried.
"""

import argparse
import pathlib
import re

import duckdb

FACILITIES = "2_ProductionFacility"
RELEASES = "2f_PollutantRelease"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("db", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--country", default="AT", help="ISO2 code of the country to keep")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z]{2}", args.country):
        raise SystemExit(f"--country must be an ISO2 code, not {args.country!r}")
    country = args.country.upper()
    args.out.mkdir(parents=True, exist_ok=True)
    con = duckdb.connect(str(args.db), read_only=True)
    con.execute(f"""copy (select * from "{FACILITIES}" where countryCode = ? order by Facility_INSPIRE_ID)
                    to '{args.out / "facilities.csv"}' (header, delimiter ',')""", [country])
    con.execute(f"""copy (select r.* from "{RELEASES}" r join "{FACILITIES}" f using (Facility_INSPIRE_ID)
                          where f.countryCode = ? order by r.Facility_INSPIRE_ID, r.reportingYear, r.PollutantReleaseId)
                    to '{args.out / "releases.csv"}' (header, delimiter ',')""", [country])
    n_fac = con.execute(f'select count(*) from "{FACILITIES}" where countryCode = ?', [country]).fetchone()[0]
    n_rel = con.execute(f"""select count(*) from "{RELEASES}" r join "{FACILITIES}" f using (Facility_INSPIRE_ID)
                            where f.countryCode = ?""", [country]).fetchone()[0]
    print(f"{country}: {n_fac} facilities, {n_rel} release rows (all media) -> {args.out}")


if __name__ == "__main__":
    main()
