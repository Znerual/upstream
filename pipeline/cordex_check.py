"""Seasonal precipitation and temperature change of the converted EURO-CORDEX runs, in the terms of the ÖKS15 report.

A check, not a pattern fit: for every run of `cordex_convert.py` the change of the seasonal mean (DJF, JJA, year) of
the RCP8.5 run in a future period against a reference period of the historical and RCP8.5 series (default 2071-2100
against 1971-2000, and 2021-2050), precipitation in percent, temperature in K, and the global warming of the driving
model between the same periods. Prints one row per run and the mean over the drivers (each driver counts once).
The fit with the per-K definition used by the game is `upstream-cli climate patterns-regional`.

With `--cmip6 DIR` the same numbers come from the monthly CMIP6 table of `cmip6_pangeo_monthly.py`
(`DIR/<model>/{historical,ssp585}.csv`, temperature as the mean of `tasmin_k` and `tasmax_k`, SSP5-8.5), for the
comparison of the global and the regional ensemble in the same terms.

Usage: uv run --project pipeline python -I pipeline/cordex_check.py CONVERTED_DIR [--ref 1971-2000]
         [--future 2071-2100 2021-2050] [--cmip6 DIR]
"""

import argparse
import pathlib

import pandas as pd

SEASONS = {"DJF": [12, 1, 2], "JJA": [6, 7, 8], "year": list(range(1, 13))}


def period_mean(frame: pd.DataFrame, years: tuple[int, int], months: list[int], column: str) -> float:
    sel = frame[(frame["year"] >= years[0]) & (frame["year"] <= years[1]) & (frame["month"].isin(months))]
    if len(sel) < 12 * (years[1] - years[0] + 1) * len(months) / 12 * 0.95:
        return float("nan")
    return float(sel[column].mean())


def load_runs(converted: pathlib.Path, cmip6: bool):
    """(name, driver, frame with year, month, gmt_k, tas_k, pr_kgm2s) of every run."""
    for run in sorted(p for p in converted.iterdir() if p.is_dir()):
        if cmip6:
            hist, scen = run / "historical.csv", run / "ssp585.csv"
        else:
            hist, scen = run / "historical.csv", run / "rcp85.csv"
        if not (hist.exists() and scen.exists()):
            continue
        frame = pd.concat([pd.read_csv(hist), pd.read_csv(scen)]).drop_duplicates(["year", "month"], keep="last")
        if cmip6:
            frame["tas_k"] = 0.5 * (frame["tasmin_k"] + frame["tasmax_k"])
        yield run.name, run.name.split("__")[0], frame


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("converted", type=pathlib.Path)
    parser.add_argument("--ref", default="1971-2000")
    parser.add_argument("--future", nargs="*", default=["2071-2100", "2021-2050"])
    parser.add_argument("--cmip6", action="store_true", help="CONVERTED_DIR is the monthly CMIP6 table (SSP5-8.5)")
    args = parser.parse_args()
    ref = tuple(int(v) for v in args.ref.split("-"))
    rows = []
    for name_, driver, frame in load_runs(args.converted, args.cmip6):
        for future in args.future:
            fut = tuple(int(v) for v in future.split("-"))
            row = {"run": name_, "driver": driver, "future": future,
                   "gmt_K": period_mean(frame, fut, SEASONS["year"], "gmt_k") - period_mean(frame, ref, SEASONS["year"], "gmt_k")}
            for name, months in SEASONS.items():
                p0 = period_mean(frame, ref, months, "pr_kgm2s")
                p1 = period_mean(frame, fut, months, "pr_kgm2s")
                row[f"P_{name}_%"] = 100 * (p1 / p0 - 1)
                row[f"T_{name}_K"] = period_mean(frame, fut, months, "tas_k") - period_mean(frame, ref, months, "tas_k")
            rows.append(row)
    table = pd.DataFrame(rows)
    pd.set_option("display.width", 200)
    print(table.round(2).to_string(index=False))
    for future, group in table.groupby("future"):
        driver_mean = group.drop(columns=["run", "future"]).groupby("driver").mean()
        print(f"\nmean over {len(driver_mean)} drivers, {future} against {args.ref}:")
        print(driver_mean.mean().round(2).to_string())


if __name__ == "__main__":
    main()
