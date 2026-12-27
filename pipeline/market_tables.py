"""Record of the listed shares of a country for the share market of the game (docs/modules/market.md), from the raw Eurostat folders.

The financial accounts give the stock of listed shares at the end of a quarter and the net issues in it. Their difference is the change of
prices: r = (stock - issues) / stock before - 1. The result is an index computed by this project, not an official one: it holds all listed
shares and takes a change of the group (a company that leaves the exchange or its sector) for a change of prices.

Writes `regions/<region>/market_record.csv`, in log points (100 x natural logarithm):
total           change of prices of all listed shares over the consumer prices
relative        the change of the shares of financial corporations over that of the others
valuation       real price over the real gross profits of the non-financial corporations of the last four quarters, against the mean

Usage: uv run --project pipeline python -I pipeline/market_tables.py austria AT [--shares DIR] [--prices DIR]
"""

import argparse
import pathlib

import numpy as np
import pandas as pd

ROOT = pathlib.Path(__file__).resolve().parents[1]


def quarters(d: pd.DataFrame) -> pd.Series:
    """Values of a selection of one series by quarter."""
    index = pd.PeriodIndex([str(t).replace("-", "") for t in d.TIME_PERIOD], freq="Q")
    if not index.is_unique:
        raise SystemExit("the selection holds more than one series")
    return pd.Series(d.OBS_VALUE.to_numpy(float), index).sort_index()


def implicit(stock: pd.Series, issues: pd.Series) -> pd.Series:
    """Change of prices behind two stocks and the net issues between them, log points."""
    return (100 * np.log((stock - issues) / stock.shift(1))).dropna()


def record(stock: dict, issues: dict, consumer: pd.Series, profits: pd.Series) -> pd.DataFrame:
    """The table by quarter; `stock` and `issues` hold the sectors S1 (all), S11 (non-financial) and S12 (financial)."""
    total = implicit(stock["S1"], issues["S1"]) - 100 * np.log(consumer).diff()
    relative = implicit(stock["S12"], issues["S12"]) - implicit(stock["S11"], issues["S11"])
    real = 100 * np.log(profits.rolling(4).sum() / consumer)
    level = total.dropna().cumsum() - real
    out = pd.DataFrame({"total": total, "relative": relative, "valuation": level - level.mean()})
    return out[out.total.notna()]


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("region")
    a.add_argument("geo")
    a.add_argument("--shares", type=pathlib.Path, default=ROOT / "data/raw/market-eurostat")
    a.add_argument("--prices", type=pathlib.Path, default=ROOT / "data/raw/economy-eurostat")
    o = a.parse_args()

    def table(folder: pathlib.Path, name: str, **keys: str) -> pd.Series:
        d = pd.read_csv(folder / f"{name}-{o.geo}.csv", low_memory=False)
        for k, v in keys.items():
            d = d[d[k] == v]
        return d

    def shares(kind: str, sector: str) -> pd.Series:
        return quarters(table(o.shares, f"nasq_10_f_{kind}", unit="MIO_EUR", sector=sector, finpos="LIAB", na_item="F511"))

    sectors = ("S1", "S11", "S12")
    d = table(o.prices, "prc_hicp_midx", coicop="CP00")
    d = d[d.unit == next(u for u in ("I15", "I25") if (d.unit == u).any())]
    monthly = pd.Series(d.OBS_VALUE.to_numpy(float), pd.PeriodIndex(d.TIME_PERIOD, freq="M"))
    groups = monthly.groupby(monthly.index.asfreq("Q"))
    d = table(o.shares, "nasq_10_nf_tr", unit="CP_MEUR", sector="S11", na_item="B2A3G", s_adj="SCA")
    d = d[d.direct == next(x for x in ("PAID", "RECV") if d[d.direct == x].OBS_VALUE.notna().any())]
    out = record({s: shares("bs", s) for s in sectors}, {s: shares("tr", s) for s in sectors}, groups.mean()[groups.count() == 3], quarters(d))
    path = ROOT / "regions" / o.region / "market_record.csv"
    out.round(3).to_csv(path, index_label="quarter", lineterminator="\n")
    print(f"{path}: {len(out)} quarters, {out.index[0]} to {out.index[-1]}")


if __name__ == "__main__":
    main()
