"""Builds the real GDP series of a country for the game's economy (regions/<region>/gdp.csv).

Austria (the only region so far):

- 1960 to the last observed year: European Commission AMECO, series AUT.1.1.0.0.OVGD "Gross domestic
  product at 2020 reference levels" (national accounts, ESA 2010 chain-linked, EUR at 2020 prices).
  Years after the last national-accounts year (2025 to 2027) are the Commission forecast of the
  same file and are marked "forecast".
- 1950 to 1959: growth rates of the Maddison Project Database 2023 (Bolt and van Zanden 2024;
  GDP per head in 2011 USD times population), chained backwards from the AMECO level of 1960, so
  the series has one level (EUR at 2020 prices) and the Maddison growth before 1960.
- After the last forecast year: a trend projection (the compound annual growth rate of the last
  `--trend-years` years of observed output, constant to 2100), marked "projection".

Files are downloaded into data/raw/gdp-at/ when missing (AMECO zip from ec.europa.eu, Maddison
xlsx from dataverse.nl). Usage:
  uv run --project pipeline --with openpyxl python -I pipeline/gdp_series.py \
      [--out regions/austria/gdp.csv] [--end 2100] [--trend-years 20]
"""

import argparse
import csv
import io
import pathlib
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw" / "gdp-at"
AMECO_URL = "https://ec.europa.eu/economy_finance/db_indicators/ameco/documents/ameco0_CSV.zip"
MADDISON_URL = "https://dataverse.nl/api/access/datafile/421302"
AMECO_CODE = "AUT.1.1.0.0.OVGD"
LAST_OBSERVED = 2024  # AMECO autumn 2025: 2024 is the last national-accounts year


def fetch(url: str, path: pathlib.Path) -> None:
    if path.exists():
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with urllib.request.urlopen(url, timeout=120) as r:
        path.write_bytes(r.read())


def ameco() -> dict[int, float]:
    """Austrian real GDP, million EUR at 2020 prices, by year."""
    z = RAW / "ameco0_CSV.zip"
    fetch(AMECO_URL, z)
    with zipfile.ZipFile(z) as zf:
        for name in zf.namelist():
            text = zf.read(name).decode("latin-1")
            if AMECO_CODE not in text:
                continue
            rows = list(csv.reader(io.StringIO(text)))
            head = rows[0]
            for r in rows[1:]:
                if r[0] == AMECO_CODE:
                    return {
                        int(y): float(v) * 1000.0
                        for y, v in zip(head, r)
                        if y.isdigit() and v not in ("NA", "")
                    }
    raise SystemExit(f"{AMECO_CODE} not found in {z}")


def maddison() -> dict[int, float]:
    """Austrian GDP in the units of the MPD (gdppc 2011 USD * population), by year."""
    import openpyxl

    x = RAW / "mpd2023.xlsx"
    fetch(MADDISON_URL, x)
    wb = openpyxl.load_workbook(x, read_only=True)
    out = {}
    for r in wb["Full data"].iter_rows(values_only=True):
        if r[0] == "AUT" and r[4] and r[5] and 1940 <= r[3] <= 1970:
            out[int(r[3])] = float(r[4]) * float(r[5])
    return out


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(ROOT / "regions/austria/gdp.csv"))
    ap.add_argument("--start", type=int, default=1950)
    ap.add_argument("--end", type=int, default=2100)
    ap.add_argument("--trend-years", type=int, default=20)
    a = ap.parse_args()
    am, mp = ameco(), maddison()
    first = min(am)
    rows = []
    for y in range(a.start, first):
        level = am[first] * mp[y] / mp[first]
        rows.append((y, level, "Maddison Project Database 2023 growth, chained to AMECO 1960", "observed"))
    for y in sorted(am):
        if y <= LAST_OBSERVED:
            rows.append((y, am[y], f"AMECO {AMECO_CODE}", "observed"))
        else:
            rows.append((y, am[y], f"AMECO {AMECO_CODE}, Commission forecast", "forecast"))
    last = rows[-1][0]
    obs = {y: v for y, v, _, s in rows if s == "observed"}
    n = a.trend_years
    g = (obs[LAST_OBSERVED] / obs[LAST_OBSERVED - n]) ** (1.0 / n) - 1.0
    level = rows[-1][1]
    for y in range(last + 1, a.end + 1):
        level *= 1.0 + g
        rows.append((y, level, f"projection: {100 * g:.2f} % a year, compound growth {LAST_OBSERVED - n} to {LAST_OBSERVED}", "projection"))
    out = pathlib.Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["year", "gdp_meur_2020", "source", "status"])
        for y, v, s, st in rows:
            w.writerow([y, f"{v:.0f}", s, st])
    print(f"{out}: {len(rows)} years {rows[0][0]}-{rows[-1][0]}, projection growth {100 * g:.3f} %/yr")
    for y in (1950, 1951, 1955, 1960, 1973, 1990, 2000, 2008, 2009, 2020, 2024, 2027, 2100):
        for r in rows:
            if r[0] == y:
                print(y, round(r[1]), r[3])


if __name__ == "__main__":
    main()
