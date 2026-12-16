"""Flood peaks of country runs (`upstream-cli country run --peaks-out`) against the eHYD maxima, per class of upstream
area and period, as a Markdown table: the median ratio of the annual instantaneous maximum to the annual maximum of the
daily means (observed and simulated), the mean absolute logarithm of their quotient (the error of the shape), and the
height of peak and daily maximum over the observed (medians over the gauges).

Usage: uv run --project pipeline python -I pipeline/compare_peaks.py RUN_DIR [RUN_DIR ...] [--periods 1976-1992,2006-2019]
       [--ehyd data/raw/ehyd/owf]
A RUN_DIR holds `peaks.csv` and the `validation.csv` of the same run. Observed: monthly maxima of the instantaneous
discharge and daily means, eHYD (CC BY 4.0); a gauge needs ten years of both in the period.
"""
import argparse
import csv
import math
import pathlib
import statistics
from functools import lru_cache

CLASSES = [(0, 150), (150, 1000), (1000, 10000)]
MIN_YEARS = 10


@lru_cache(maxsize=None)
def annual_maxima(path: pathlib.Path) -> dict[int, float]:
    """Maximum per calendar year of an eHYD series (`dd.mm.yyyy hh:mm:ss; value` after the line `Werte:`)."""
    out: dict[int, float] = {}
    if not path.exists():
        return out
    _, _, body = path.read_bytes().decode("latin-1").partition("Werte:")
    for line in body.splitlines():
        date, _, value = line.partition(";")
        try:
            year, q = int(date.strip()[6:10]), float(value.strip().replace(",", "."))
        except ValueError:  # gaps ("Luecke") and blank lines
            continue
        out[year] = max(out.get(year, q), q)
    return out


def gauges(run: pathlib.Path, ehyd: pathlib.Path, first: int, last: int) -> list[dict]:
    with open(run / "validation.csv", newline="") as handle:
        area = {r["hzb"]: float(r["unit_area_km2"]) for r in csv.DictReader(handle) if r["unit_area_km2"]}
    years: dict[str, dict[int, tuple[float, float]]] = {}
    with open(run / "peaks.csv", newline="") as handle:
        for r in csv.DictReader(handle):
            if first <= int(r["year"]) <= last:
                years.setdefault(r["hzb"], {})[int(r["year"])] = (float(r["hourly_m3s"]), float(r["daily_m3s"]))
    out = []
    for hzb, sim in years.items():
        peak, day = (annual_maxima(ehyd / f"{n}/{n}-{hzb}.csv") for n in ("Q-Monatsmaxima", "Q-Tagesmittel"))
        common = [y for y in sim if y in peak and day.get(y, 0.0) > 0.0 and sim[y][1] > 0.0]
        if hzb not in area or len(common) < MIN_YEARS:
            continue

        def mean(values):
            return sum(values) / len(common)
        out.append({"area": area[hzb],
                    "observed": statistics.median(peak[y] / day[y] for y in common),
                    "simulated": statistics.median(sim[y][0] / sim[y][1] for y in common),
                    "peak": mean(sim[y][0] for y in common) / mean(peak[y] for y in common),
                    "day": mean(sim[y][1] for y in common) / mean(day[y] for y in common)})
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("runs", nargs="+", type=pathlib.Path)
    parser.add_argument("--periods", default="1976-1992,2006-2019")
    parser.add_argument("--ehyd", type=pathlib.Path, default=pathlib.Path("data/raw/ehyd/owf"))
    args = parser.parse_args()
    print("| Run | Period | Upstream area | Gauges | Ratio observed | Ratio simulated | Shape error | Peak / observed | "
          "Daily maximum / observed |")
    print("|---|---|---|---:|---:|---:|---:|---:|---:|")
    for period in args.periods.split(","):
        first, last = map(int, period.split("-"))
        for run in args.runs:
            rows = gauges(run, args.ehyd, first, last)
            for low, high in CLASSES:
                part = [g for g in rows if low < g["area"] <= high]
                if not part:
                    continue

                def median(key):
                    return statistics.median(g[key] for g in part)
                error = sum(abs(math.log(g["simulated"] / g["observed"])) for g in part) / len(part)
                print(f"| {run.name} | {period} | {low} to {high:,} km2 | {len(part)} | {median('observed'):.2f} | "
                      f"{median('simulated'):.2f} | {error:.3f} | {median('peak'):.2f} | {median('day'):.2f} |")


if __name__ == "__main__":
    main()
