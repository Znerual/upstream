"""List eHYD discharge gauges that suit model validation.

Reads the eHYD surface-water bundle (download:
https://ehyd.gv.at/services/AreaSelection/download?cat=owf&reg=10, unzipped) and prints
gauges with daily discharge, filtered by catchment area and record length.

Usage: uv run --no-project python -I pipeline/ehyd_stations.py <bundle_dir> [--river NAME]
       [--min-area KM2] [--max-area KM2] [--start-before YEAR] [--end-after YEAR]
"""

import argparse
import csv
import datetime as dt
import pathlib


def read_latin1_lines(path: pathlib.Path) -> list[str]:
    return path.read_text(encoding="latin-1").splitlines()


def parse_number(text: str) -> float | None:
    text = text.strip().replace(",", ".")
    try:
        return float(text)
    except ValueError:
        return None


def series_summary(path: pathlib.Path) -> dict:
    """Return first date, last date, day count and missing-value count of a Q file."""
    lines = read_latin1_lines(path)
    start = next(i for i, line in enumerate(lines) if line.startswith("Werte:")) + 1
    first = last = None
    count = missing = 0
    for line in lines[start:]:
        if ";" not in line:
            continue
        stamp, value = line.split(";", 1)
        day = dt.datetime.strptime(stamp.strip(), "%d.%m.%Y %H:%M:%S").date()
        first = first or day
        last = day
        count += 1
        if parse_number(value) is None:
            missing += 1
    return {"first": first, "last": last, "days": count, "missing": missing}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("bundle", type=pathlib.Path)
    parser.add_argument("--river", default="")
    parser.add_argument("--min-area", type=float, default=0.0)
    parser.add_argument("--max-area", type=float, default=1e9)
    parser.add_argument("--start-before", type=int, default=9999)
    parser.add_argument("--end-after", type=int, default=0)
    args = parser.parse_args()

    stations = csv.DictReader(
        read_latin1_lines(args.bundle / "messstellen_owf.csv"), delimiter=";"
    )
    rows = []
    for station in stations:
        hzb = station["hzbnr01"].strip()
        river = station["gew03"].strip()
        area = parse_number(station["egarea05"])
        q_file = args.bundle / "Q-Tagesmittel" / f"Q-Tagesmittel-{hzb}.csv"
        if not q_file.exists() or area is None:
            continue
        if args.river.lower() not in river.lower():
            continue
        if not args.min_area <= area <= args.max_area:
            continue
        summary = series_summary(q_file)
        if summary["first"] is None:
            continue
        if summary["first"].year > args.start_before or summary["last"].year < args.end_after:
            continue
        rows.append((river, station["mstnam02"].strip(), hzb, area, summary))

    print("river;station;hzb;area_km2;first;last;years;missing_days")
    for river, name, hzb, area, s in sorted(rows, key=lambda r: (r[0], -r[3])):
        years = (s["last"] - s["first"]).days / 365.25
        print(f"{river};{name};{hzb};{area:.0f};{s['first']};{s['last']};{years:.0f};{s['missing']}")


if __name__ == "__main__":
    main()
