"""Fuel and electricity prices by year for the hourly electricity balance of a country (format and unit conversion).

Sources:
- World Bank, Commodity Price Data ("The Pink Sheet"), annual nominal prices (CC BY 4.0): natural gas Europe (Dutch TTF from
  April 2015, before it the import price), coal South Africa (f.o.b. Richards Bay, 6,000 kcal/kg net), Brent crude oil.
- Eurostat, dataset ert_bil_eur_a: annual mean exchange rate, US dollars per euro (CC BY 4.0).
- Ember, European wholesale electricity prices, monthly day-ahead means by country (CC BY 4.0; Ember takes them from ENTSO-E):
  the price of the NEIGHBOUR given on the command line, mean of the twelve months.

Conversion to EUR per MWh of lower heating value, as efficiencies are stated:
- gas: 1 mmbtu = 0.293071 MWh of higher heating value; lower over higher heating value of natural gas 0.90;
- coal: 6,000 kcal/kg = 6.978 MWh/t;
- oil: 1 barrel = 5.8 mmbtu of higher heating value; lower over higher heating value of oil 0.94.
Freight, grid fees and taxes are not included. Prices are nominal.

Writes OUT.csv: year, gas_eur_mwh, hard_coal_eur_mwh, oil_eur_mwh, foreign_eur_mwh, source. Years with every value only; the
current year is left out.

Usage: uv run --project pipeline --with openpyxl python -I pipeline/energy_prices.py RAW_DIR NEIGHBOUR_ISO3 OUT.csv
       The three files are downloaded into RAW_DIR when missing. The World Bank changes the address every year (link "Annual
       prices" on https://www.worldbank.org/en/research/commodity-markets).
"""

import argparse
import csv
import datetime
import json
import pathlib
import urllib.request

PINK_SHEET = ("https://thedocs.worldbank.org/en/doc/74e8be41ceb20fa0da750cda2f6b9e4e-0050012026/related/"
              "CMO-Historical-Data-Annual.xlsx")
EXCHANGE = ("https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/ert_bil_eur_a"
            "?format=JSON&currency=USD&statinfo=AVG&unit=NAC")
EMBER = ("https://files.ember-energy.org/public-downloads/price/outputs/"
         "european_wholesale_electricity_price_data_monthly.csv")
FILES = {"CMO-Historical-Data-Annual.xlsx": PINK_SHEET, "ert_bil_eur_a-USD.json": EXCHANGE,
         "ember-wholesale-monthly.csv": EMBER}
USER_AGENT = "upstream-pipeline/0.1 (reproducible data fetch)"
SOURCE = "World Bank Pink Sheet; Eurostat ert_bil_eur_a; Ember wholesale prices (all CC BY 4.0)"

MWH_PER_MMBTU = 0.293071
# Column of the Pink Sheet and MWh of lower heating value per unit of its price.
FUELS = {
    "gas": ("Natural gas, Europe", MWH_PER_MMBTU * 0.90),
    "hard_coal": ("Coal, South African", 6.978),
    "oil": ("Crude oil, Brent", 5.8 * MWH_PER_MMBTU * 0.94),
}


def pink_sheet(rows: list[tuple]) -> dict[str, dict[int, float]]:
    """US dollars per unit of the source by fuel and year, from the rows of the sheet "Annual Prices (Nominal)"."""
    header = next(r for r in rows if "Crude oil, Brent" in r)
    out: dict[str, dict[int, float]] = {}
    for fuel, (name, _) in FUELS.items():
        column = header.index(name)
        out[fuel] = {int(r[0]): float(r[column]) for r in rows
                     if str(r[0]).isdigit() and isinstance(r[column], (int, float))}
    return out


def exchange_rate(data: dict) -> dict[int, float]:
    """US dollars per euro by year, from a JSON-stat answer with one value per year."""
    years = data["dimension"]["time"]["category"]["index"]
    return {int(y): float(data["value"][str(i)]) for y, i in years.items() if str(i) in data["value"]}


def neighbour_price(rows: list[dict[str, str]], iso3: str) -> dict[int, float]:
    """Mean of the monthly prices of the years with twelve months, EUR/MWh."""
    months: dict[int, list[float]] = {}
    for r in rows:
        if r["ISO3 Code"] == iso3:
            months.setdefault(int(r["Date"][:4]), []).append(float(r["Price (EUR/MWhe)"]))
    return {y: sum(v) / 12 for y, v in months.items() if len(v) == 12}


def prices(fuels: dict[str, dict[int, float]], dollars: dict[int, float], foreign: dict[int, float],
           before: int) -> list[list]:
    years = set(dollars) & set(foreign)
    for series in fuels.values():
        years &= set(series)
    return [[y, *(round(fuels[f][y] / dollars[y] / FUELS[f][1], 2) for f in FUELS), round(foreign[y], 2), SOURCE]
            for y in sorted(years) if y < before]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("neighbour")
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    import openpyxl
    args.raw.mkdir(parents=True, exist_ok=True)
    for name, url in FILES.items():
        path = args.raw / name
        if not path.exists():
            request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(request, timeout=300) as r:
                content = r.read()
            path.write_bytes(content)
    sheet, rate, ember = (args.raw / name for name in FILES)
    book = openpyxl.load_workbook(sheet, data_only=True)
    fuels = pink_sheet(list(book["Annual Prices (Nominal)"].iter_rows(values_only=True)))
    with open(ember, newline="", encoding="utf-8") as f:
        foreign = neighbour_price(list(csv.DictReader(f)), args.neighbour)
    table = prices(fuels, exchange_rate(json.loads(rate.read_text())), foreign, datetime.date.today().year)
    if not table:
        raise SystemExit("no year with every price")
    with open(args.out, "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["year", *(f"{fuel}_eur_mwh" for fuel in FUELS), "foreign_eur_mwh", "source"])
        writer.writerows(table)
    print(f"{args.out}: {table[0][0]} to {table[-1][0]}")


if __name__ == "__main__":
    main()
