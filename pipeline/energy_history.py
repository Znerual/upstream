"""Electricity record of a country for the game (`regions/<country>/energy_history.csv`, format conversion).

Input: the table of pipeline/statistik_electricity.py (Statistik Austria energy balances, CC BY 4.0). Output columns
(GWh a year): year,demand_gwh (final use + energy sector use + transport losses),hydro_gwh,wind_solar_gwh (wind,
PV, geothermal),biomass_gwh (renewables and waste of the power plants),hard_coal_gwh,lignite_gwh,oil_gwh,gas_gwh,
net_imports_gwh (imports - exports),source. Years up to --last.

Usage: uv run --project pipeline python -I pipeline/energy_history.py IN.csv OUT.csv [--last 2023]
"""

import argparse
import csv
import pathlib

SOURCE = "Datenquelle: Statistik Austria - Energiebilanzen Oesterreich 1970-2025 (CC BY 4.0)"


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("src", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--last", type=int, default=2023)
    args = p.parse_args()
    rows = list(csv.DictReader(args.src.read_text().splitlines()))
    with open(args.out, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["year", "demand_gwh", "hydro_gwh", "wind_solar_gwh", "biomass_gwh", "hard_coal_gwh", "lignite_gwh",
                    "oil_gwh", "gas_gwh", "net_imports_gwh", "source"])
        for r in rows:
            if int(r["year"]) > args.last:
                continue
            v = {k: float(x) for k, x in r.items() if k != "year"}
            w.writerow([r["year"], f"{v['final_use'] + v['energy_sector'] + v['losses']:.0f}", f"{v['hydro']:.0f}",
                        f"{v['wind_pv_geo']:.0f}", f"{v['biomass'] + v['waste']:.0f}", f"{v['hard_coal']:.0f}",
                        f"{v['lignite']:.0f}", f"{v['oil']:.0f}", f"{v['gas']:.0f}",
                        f"{v['imports'] - v['exports']:.0f}", SOURCE])
    print(f"-> {args.out}")


if __name__ == "__main__":
    main()
