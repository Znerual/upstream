"""Electricity balance of Austria by year from the Statistik Austria energy balances (format conversion).

Input: data/raw/statistik-austria-energiebilanz/EnergyBalancesAustria.ods (Energy balances Austria 1970-2025;
"STATISTIK AUSTRIA" open data, CC BY 4.0: reproduction and distribution, also commercial, with the source cited).
The sheet `Electricity` is read in its MWh block: imports, exports, the transformation output by fuel (the rows
"from <fuel>" of every producer type summed; the aggregate rows "from wind, PV, geothermal", "from renewables" and
"from waste" are used, not their sub-rows, and "from hydropower" without its size classes), the energy sector use,
the transport losses and the final energy use. The 420 MB content.xml of the file is streamed, not unpacked.

Output columns (GWh): year,generation,hydro,wind_pv_geo,hard_coal,lignite,oil,gas,waste,biomass,imports,exports,
energy_sector,losses,final_use. Source line: "Datenquelle: Statistik Austria, Energiebilanzen Oesterreich 1970-2025".

Usage: uv run --project pipeline python -I pipeline/statistik_electricity.py ODS OUT.csv
"""

import argparse
import csv
import pathlib
import xml.etree.ElementTree as ET
import zipfile

T = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}"
OFFICE = "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}"
FUELS = {"from hydropower": "hydro", "from wind, PV, geothermal": "wind_pv_geo", "from hard coal": "hard_coal",
         "from lignite": "lignite", "from oil": "oil", "from natural gas": "gas", "from waste": "waste",
         "from renewables": "biomass"}
SINGLE = {"Imports": "imports", "Exports": "exports", "Energy sector use": "energy_sector", "Transport losses": "losses",
          "Final energy use": "final_use", "Transformation output": "generation"}
COLUMNS = ["generation", "hydro", "wind_pv_geo", "hard_coal", "lignite", "oil", "gas", "waste", "biomass", "imports",
           "exports", "energy_sector", "losses", "final_use"]


def rows_of(ods: pathlib.Path, sheet: str):
    inside = False
    with zipfile.ZipFile(ods).open("content.xml") as f:
        for event, el in ET.iterparse(f, events=("start", "end")):
            if event == "start" and el.tag == T + "table":
                inside = el.get(T + "name") == sheet
            elif event == "end" and el.tag == T + "table":
                if inside:
                    return
                el.clear()
            elif event == "end" and el.tag == T + "table-row":
                if inside:
                    vals = []
                    for c in el:
                        if c.tag in (T + "table-cell", T + "covered-table-cell"):
                            rep = min(int(c.get(T + "number-columns-repeated", "1")), 80)
                            vals.extend([c.get(OFFICE + "value") or "".join(c.itertext())] * rep)
                    yield vals
                el.clear()


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("ods", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    args = p.parse_args()
    years, data, block, section = [], {}, False, False
    for vals in rows_of(args.ods, "Electricity"):
        if not vals:
            continue
        label = vals[0].strip()
        if label.startswith("Energy balances") and "MWh" in label:
            block = True
            years = [int(float(v)) for v in vals[1:] if v.strip()]
            data = {y: {c: 0.0 for c in COLUMNS} for y in years}
            continue
        if not block:
            continue
        if label.startswith("Energy balances"):
            break
        if label == "Transformation output":
            section = True
        elif label in ("Gas production", "Energy sector use"):
            section = False
        key = SINGLE.get(label) or (FUELS.get(label) if section else None)
        if key is None:
            continue
        for y, v in zip(years, vals[1:]):
            try:
                data[y][key] += float(v) / 1000.0
            except ValueError:
                pass
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["year", *COLUMNS])
        for y in years:
            w.writerow([y, *(f"{data[y][c]:.1f}" for c in COLUMNS)])
    print(f"{len(years)} years ({years[0]}-{years[-1]}) -> {args.out}")


if __name__ == "__main__":
    main()
