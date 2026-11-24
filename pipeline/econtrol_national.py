"""National electricity balance of Austria by year from the E-Control operating statistics (format conversion).

Input: data/raw/e-control/BStGes-JR1_Bilanz.xlsx (Betriebsstatistik, Gesamte Versorgung, Datenstand July 2024), sheet
DiaDat_1_2 (annual 1920-2023: hydro, thermal, wind/PV/geothermal, other, generation, physical imports and exports,
pumping consumption, domestic consumption) and sheet Erz (run-of-river and storage generation, every fifth year to
1985, annual from 1990). E-Control states no licence ("Please reference E-Control as the data-source"); the table is
used offline for validation only and is not shipped in a game package.

Output columns: year,hydro_gwh,run_of_river_gwh,storage_gwh,thermal_gwh,wind_pv_geo_gwh,other_gwh,generation_gwh,
imports_gwh,exports_gwh,pumping_gwh,consumption_gwh (empty where the sheet has no value).

Usage: uv run --project pipeline python -I pipeline/econtrol_national.py XLSX OUT.csv
"""

import argparse
import csv
import pathlib
import re
import xml.etree.ElementTree as ET
import zipfile

NS = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
      "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships"}


def sheet_rows(book: zipfile.ZipFile, name: str) -> list[dict[str, str]]:
    """Cells of a sheet as {column letter: text} per row."""
    shared = []
    if "xl/sharedStrings.xml" in book.namelist():
        for si in ET.fromstring(book.read("xl/sharedStrings.xml")).findall("m:si", NS):
            shared.append("".join(t.text or "" for t in si.iter(f"{{{NS['m']}}}t")))
    wb = ET.fromstring(book.read("xl/workbook.xml"))
    rels = {r.get("Id"): r.get("Target") for r in ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))}
    for sh in wb.find("m:sheets", NS):
        if sh.get("name") != name:
            continue
        target = rels[sh.get(f"{{{NS['r']}}}id")].lstrip("/").removeprefix("xl/")
        out = []
        for row in ET.fromstring(book.read("xl/" + target)).iter(f"{{{NS['m']}}}row"):
            cells = {}
            for c in row.findall("m:c", NS):
                v = c.find("m:v", NS)
                text = "" if v is None or v.text is None else v.text
                if c.get("t") == "s" and text:
                    text = shared[int(text)]
                cells[re.sub(r"\d", "", c.get("r"))] = text.strip()
            out.append(cells)
        return out
    raise SystemExit(f"no sheet {name}")


def value(text: str) -> str:
    try:
        return f"{float(text):.1f}"
    except ValueError:
        return ""


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("xlsx", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    args = p.parse_args()
    book = zipfile.ZipFile(args.xlsx)
    split = {}
    for r in sheet_rows(book, "Erz"):
        if r.get("A", "").isdigit():
            # D: Laufkraftwerke total, I: Speicherkraftwerke total.
            split[int(r["A"])] = (value(r.get("D", "")), value(r.get("I", "")))
    rows = []
    for r in sheet_rows(book, "DiaDat_1_2"):
        if not r.get("A", "").isdigit():
            continue
        y = int(r["A"])
        ror, sto = split.get(y, ("", ""))
        rows.append([y, value(r.get("B", "")), ror, sto, value(r.get("C", "")), value(r.get("D", "")), value(r.get("E", "")),
                     value(r.get("F", "")), value(r.get("G", "")), value(r.get("H", "")), value(r.get("I", "")),
                     value(r.get("J", ""))])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["year", "hydro_gwh", "run_of_river_gwh", "storage_gwh", "thermal_gwh", "wind_pv_geo_gwh", "other_gwh",
                    "generation_gwh", "imports_gwh", "exports_gwh", "pumping_gwh", "consumption_gwh"])
        w.writerows(rows)
    print(f"{len(rows)} years ({rows[0][0]}-{rows[-1][0]}) -> {args.out}")


if __name__ == "__main__":
    main()
