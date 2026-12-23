"""Exports of a country by partner and activity, and output by country and activity, from the OECD ICIO tables 2026.

The archives are a manual download (raw_sources.toml, folder oecd-icio-2026). Their terms are not settled, so the tables
stay in data/processed/<country>/economy/offline/ and no package step reads them.

    uv run --project pipeline python -I pipeline/economy_icio.py austria AUT

Values are million US dollars at current basic prices. Purchases of foreign visitors in the country count as exports
(category DPABR of the partner).
"""

import argparse
import pathlib
import re
import zipfile
from collections.abc import Iterable

import pandas as pd

ROOT = pathlib.Path(__file__).resolve().parents[1]


# Three letters for a country, two parts for a group of countries (A7_X); activities may contain an underscore too (C17_18).
CODE = re.compile(r"([A-Z]{3}|[A-Z]\d?_[A-Z])_(\w+)")


def split_code(code: str) -> tuple[str, str]:
    """`AUT_C17_18` to `("AUT", "C17_18")`."""
    match = CODE.fullmatch(code)
    if match is None:
        raise ValueError(f"unknown code {code}")
    return match[1], match[2]


def read_year(lines: Iterable[str], country: str) -> tuple[dict, dict]:
    """`{(partner, activity): exports}` of `country` and `{(country, activity): output}` of one table."""
    rows = iter(lines)
    header = next(rows).strip().split(",")
    if header[-1] != "OUT":
        raise ValueError("the last column is not OUT")
    partners = [split_code(c)[0] for c in header[1:-1]]
    exports, output = {}, {}
    for line in rows:
        name, _, rest = line.strip().partition(",")
        if name in ("TLS", "VA", "OUT"):
            continue
        supplier, activity = split_code(name)
        output[supplier, activity] = float(rest.rpartition(",")[2])
        if supplier != country:
            continue
        for partner, value in zip(partners, rest.split(",")[:-1], strict=True):
            if partner != country:
                key = (partner, activity)
                exports[key] = exports.get(key, 0.0) + float(value)
    return exports, output


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("country", help="folder in data/processed/")
    parser.add_argument("code", help="three-letter code of the country in the tables")
    args = parser.parse_args()
    raw = ROOT / "data/raw/oecd-icio-2026"
    out = ROOT / "data/processed" / args.country / "economy/offline"
    out.mkdir(parents=True, exist_ok=True)
    exports, output = [], []
    for archive in sorted(raw.glob("*_SML.zip")):
        with zipfile.ZipFile(archive) as z:
            for name in sorted(z.namelist()):
                year = int(name[:4])
                with z.open(name) as file:
                    e, o = read_year((line.decode() for line in file), args.code)
                exports += [(year, *key, round(v, 3)) for key, v in e.items() if v > 0.0]
                output += [(year, *key, round(v, 1)) for key, v in o.items()]
                print(f"{year}: exports {sum(e.values()):,.0f}, world output {sum(o.values()):,.0f} million USD", flush=True)
    pd.DataFrame(exports, columns=["year", "partner", "activity", "exports_musd"]).to_csv(out / "icio_exports.csv", index=False)
    pd.DataFrame(output, columns=["year", "country", "activity", "output_musd"]).to_csv(out / "icio_output.csv", index=False)


if __name__ == "__main__":
    main()
