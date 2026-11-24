"""Industrial releases to water from the EEA Industrial Reporting database (IED and E-PRTR).

Format conversion and filtering only; the loads are computed in Rust
(`upstream_sim::quality::industry`, `upstream_godot::sites_export`).

Source: European Environment Agency, Industrial Reporting under the Industrial Emissions
Directive 2010/75/EU and European Pollutant Release and Transfer Register Regulation (EC) No
166/2006, CC BY 4.0 (docs/verification.md). The tables are read from the CSV export of the
dataset: a facility table and a pollutant release table. Column names differ between versions
of the dataset, so every column is looked up under a list of known names (case insensitive);
`--map role=COLUMN` overrides a name. The roles are
  facility: facility id             name: facility name            country: ISO2 country code
  lat, lon: WGS84 position          activity: main activity code or text
  pollutant: pollutant code or name  medium: release medium         year: reporting year
  kg: total released quantity, kg   accidental_kg: accidental part of it, kg

What is kept
- Releases to the medium WATER only. The pollutant transfer table (off-site transfers of waste
  water, "indirect" discharges) is another table and is never read: such water is treated by a
  municipal plant and is already part of that plant's load (HydroWASTE).
- Facilities whose main activity is urban waste-water treatment (E-PRTR activity 5(f)) are
  dropped: they are the municipal plants of HydroWASTE.
- Pollutants the quality model uses or the inspector reports (nitrogen, phosphorus, organic
  carbon, oxygen demand, chloride, heavy metals), named by a short code (see POLLUTANTS).

Writes OUT.csv (the region table of industrial releases to water):
facility, name, lat, lon, sector, pollutant, year, kg_yr, accidental_kg, accidental
(`accidental` is 1 if any of the quantity of that row was an accident).

Usage: uv run --project pipeline python -I pipeline/eprtr_convert.py --facilities CSV
         --releases CSV --country AT OUT.csv [--map role=COLUMN ...]
The input files are untrusted downloads: they are only parsed as text.
"""

import argparse
import csv
import pathlib
import re
import sys

ALIASES = {
    "facility": ["facility_inspire_id", "facilityinspireid", "facilityid", "facility_id", "facilityreportid"],
    "name": ["facilityname", "facility_name", "nameofthefeature", "name"],
    "country": ["countrycode", "country_code", "countryid", "country"],
    "lat": ["pointgeometrylat", "lat", "latitude", "geometry_lat"],
    "lon": ["pointgeometrylon", "lon", "long", "longitude", "geometry_lon"],
    "activity": ["eprtranneximainactivitycode", "mainactivitycode", "mainactivity", "eprtrannexiactivitycode",
                 "mainiaactivitycode"],
    "pollutant": ["pollutantcode", "pollutant_code", "pollutantname", "pollutant"],
    "medium": ["releasemediumcode", "medium", "mediumcode", "releasemedium", "targetmedium"],
    "year": ["reportingyear", "reporting_year", "year"],
    "kg": ["totalpollutantquantitykg", "totalquantity", "quantitykg", "totalpollutantquantity", "kg"],
    "accidental_kg": ["accidentalpollutantquantitykg", "accidentalquantity", "accidentalquantitykg"],
}

# Short code of the model's pollutant groups; matched against the lower-case code or name of the
# release table, first match wins. Codes: tn, tp, toc, cod, chloride and metal symbols.
POLLUTANTS = [
    ("tn", r"total nitrogen|^n total|^tn$"),
    ("tp", r"total phosphorus|^p total|^tp$"),
    ("toc", r"total organic carbon|\btoc\b"),
    ("cod", r"chemical oxygen demand|\bcod\b"),
    ("chloride", r"chlorides|chloride"),
    ("as", r"arsenic"), ("cd", r"cadmium"), ("cr", r"chromium"), ("cu", r"copper"),
    ("hg", r"mercury"), ("ni", r"nickel"), ("pb", r"\blead\b"), ("zn", r"\bzinc\b"),
]
WATER = {"water", "wat", "to water", "w"}


def pick(header: list[str], role: str, overrides: dict[str, str]) -> str | None:
    lowered = {h.strip().lower(): h for h in header}
    for name in [overrides[role]] if role in overrides else ALIASES[role]:
        if name.lower() in lowered:
            return lowered[name.lower()]
    return None


def number(text: str) -> float | None:
    try:
        v = float(text.strip().replace(",", "."))
    except ValueError:
        return None
    return v if v == v else None


def pollutant_code(text: str) -> str | None:
    t = text.strip().lower()
    for code, pattern in POLLUTANTS:
        if re.search(pattern, t):
            return code
    return None


def is_waste_water_plant(activity: str) -> bool:
    a = activity.strip().lower().replace(" ", "")
    return a in ("5(f)", "5f", "5.f") or "urbanwaste" in a


def read_table(path: pathlib.Path, roles: list[str], overrides: dict[str, str], required: list[str]):
    handle = open(path, encoding="utf-8-sig", newline="")
    sample = handle.read(4096)
    handle.seek(0)
    try:
        dialect = csv.Sniffer().sniff(sample, delimiters=",;\t")
    except csv.Error:
        dialect = csv.excel
    reader = csv.DictReader(handle, dialect=dialect)
    cols = {r: pick(reader.fieldnames or [], r, overrides) for r in roles}
    missing = [r for r in required if cols[r] is None]
    if missing:
        sys.exit(f"{path}: no column for {missing}; columns are {reader.fieldnames}; use --map role=COLUMN")
    return reader, cols


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--facilities", type=pathlib.Path, required=True)
    parser.add_argument("--releases", type=pathlib.Path, required=True)
    parser.add_argument("--country", default="AT", help="ISO2 code of the country to keep")
    parser.add_argument("--map", action="append", default=[], help="role=COLUMN")
    args = parser.parse_args()
    overrides = dict(m.split("=", 1) for m in args.map)

    reader, c = read_table(args.facilities, ["facility", "name", "country", "lat", "lon", "activity"],
                           overrides, ["facility", "lat", "lon"])
    facilities: dict[str, dict] = {}
    for row in reader:  # later rows (newer reporting years) overwrite earlier ones
        if c["country"] and row[c["country"]].strip().upper() != args.country.upper():
            continue
        lat, lon = number(row[c["lat"]]), number(row[c["lon"]])
        if lat is None or lon is None or not (-90 <= lat <= 90 and -180 <= lon <= 180):
            continue
        facilities[row[c["facility"]].strip()] = {
            "name": row[c["name"]].strip().replace(",", " ") if c["name"] else "",
            "lat": lat, "lon": lon,
            "activity": row[c["activity"]].strip() if c["activity"] else "",
        }
    dropped_plants = {k for k, v in facilities.items() if is_waste_water_plant(v["activity"])}

    reader, r = read_table(args.releases, ["facility", "pollutant", "medium", "year", "kg", "accidental_kg"],
                           overrides, ["facility", "pollutant", "year", "kg"])
    rows: dict[tuple, list] = {}
    for row in reader:
        fid = row[r["facility"]].strip()
        if fid not in facilities or fid in dropped_plants:
            continue
        if r["medium"] and row[r["medium"]].strip().lower() not in WATER:
            continue
        code = pollutant_code(row[r["pollutant"]])
        kg, year = number(row[r["kg"]]), number(row[r["year"]])
        if code is None or kg is None or year is None or kg < 0:
            continue
        accident = number(row[r["accidental_kg"]]) if r["accidental_kg"] else None
        accident = min(max(accident or 0.0, 0.0), kg)
        slot = rows.setdefault((fid, code, int(year)), [0.0, 0.0])
        slot[0] += kg
        slot[1] += accident

    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["facility", "name", "lat", "lon", "sector", "pollutant", "year", "kg_yr", "accidental_kg",
                    "accidental"])
        for (fid, code, year), (kg, accident) in sorted(rows.items()):
            f = facilities[fid]
            w.writerow([fid, f["name"], f"{f['lat']:.6f}", f"{f['lon']:.6f}", f["activity"], code, year,
                        f"{kg:.3f}", f"{accident:.3f}", int(accident > 0)])
    kept = {k[0] for k in rows}
    print(f"{len(kept)} facilities with releases to water, {len(rows)} rows, "
          f"{len(dropped_plants)} waste-water plants dropped")


if __name__ == "__main__":
    main()
