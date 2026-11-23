"""Download annual glacier mass balance series from PANGAEA for validation (never shipped).

Writes a CSV `hydro_year_end,balance_mm` (specific balance, mm w.e.; year the hydrological year
ends) from either
- `--table ID`: one PANGAEA table with a column "MB [mm w.e./a]" and the year in "Date/Time"
  (for example Reinwarth et al. 2015, Vernagtferner 1964-2014, doi:10.1594/PANGAEA.854639), or
- `--yearly FIRST LAST --title TEXT`: a series of one-year datasets (ids FIRST..LAST) whose
  citation contains TEXT, with the glacier-wide specific balance "b [kg/m**2]" in the first row
  (for example Fischer et al. 2013, Hintereisferner 1952/53-2010/11, doi:10.1594/PANGAEA.818898).
Both collections are licensed CC BY 3.0 (PANGAEA metadata). The year of "Date/Time" is the start
of the balance year (fixed date system, 1 October to 30 September).

Usage: uv run --project pipeline python -I pipeline/pangaea_balance.py OUT.csv (--table ID | --yearly FIRST LAST --title TEXT)
"""

import argparse
import csv
import pathlib
import re
import urllib.error
import urllib.request


def fetch(dataset: int) -> tuple[str, list[dict]]:
    url = f"https://doi.pangaea.de/10.1594/PANGAEA.{dataset}?format=textfile"
    try:
        text = urllib.request.urlopen(url, timeout=120).read().decode("utf-8", errors="replace")
    except urllib.error.HTTPError:  # ids in a range may not exist
        return "", []
    if "*/\n" not in text:
        return text, []
    header, body = text.split("*/\n", 1)
    lines = body.splitlines()
    names = lines[0].split("\t")
    return header, [dict(zip(names, line.split("\t"))) for line in lines[1:] if line.strip()]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--table", type=int)
    parser.add_argument("--yearly", type=int, nargs=2)
    parser.add_argument("--title")
    args = parser.parse_args()
    rows: dict[int, float] = {}
    if args.table:
        _, data = fetch(args.table)
        column = next(k for k in data[0] if k.startswith("MB"))
        for row in data:
            rows[int(row["Date/Time"][:4]) + 1] = float(row[column])
    elif args.yearly and args.title:
        for dataset in range(args.yearly[0], args.yearly[1] + 1):
            header, data = fetch(dataset)
            match = re.search(re.escape(args.title) + r", (\d{4})/(\d{4})", header)
            if match and data:
                rows[int(match.group(2))] = float(data[0]["b [kg/m**2]"])  # 1 kg m-2 = 1 mm w.e.
    else:
        raise SystemExit("give --table or --yearly with --title")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["hydro_year_end", "balance_mm"])
        writer.writerows(sorted(rows.items()))
    print(f"{args.out}: {len(rows)} years")


if __name__ == "__main__":
    main()
