"""Merge SPARTACUS and ERA5-Land into one daily forcing per elevation band, 1950 onward.

Sources per variable:
- Precipitation, minimum and maximum temperature: SPARTACUS from 1961 (1 km, station
  based). For 1950-1960, ERA5-Land corrected to SPARTACUS per band and calendar month
  over the calibration overlap (default 1961-1990): additive shift for temperatures,
  multiplicative factor for precipitation (linear scaling, as in Teutschbein and Seibert
  2012, Journal of Hydrology 456-457, 12-29).
- Vapour pressure, solar radiation, wind: ERA5-Land for all years, uncorrected (no
  station-based gridded reference was used yet).

ERA5-Land hourly values are aggregated to UTC calendar days; SPARTACUS precipitation days
run from 07:00 to 07:00 CET. The offset does not affect monthly scaling factors but
shifts a share of the ERA5-Land precipitation by up to one day in 1950-1960.

Writes OUT_DIR/forcing_bands.csv with columns date, band, precipitation_mm, t_min_c,
t_max_c, vapour_pressure_kpa, solar_radiation_mj, wind_2m_ms, source
(`spartacus` or `era5land-scaled`), and prints validation statistics for an independent
period (default 1991-2020).

Usage: uv run --project pipeline python -I pipeline/forcing_merge.py CATCHMENT_DIR
       SPARTACUS_BANDS_CSV ERA5LAND_DIR OUT_DIR [--overlap 1961-1990] [--check 1991-2020]
"""

import argparse
import csv
import pathlib

import numpy as np
import pandas as pd
import rasterio
import xarray as xr
from pyproj import Transformer

STEP = 0.1


def saturation_vapour_pressure(t_c):
    """FAO-56, eq. 11, kPa."""
    return 0.6108 * np.exp(17.27 * t_c / (t_c + 237.3))


def node_daily(node_dir: pathlib.Path) -> pd.DataFrame:
    """Daily ERA5-Land variables for one node, UTC days."""
    ds = xr.merge([xr.open_dataset(f) for f in sorted(node_dir.glob("*.nc"))], compat="override")
    hourly = pd.DataFrame(
        {
            "t2m": ds.t2m.values - 273.15,
            "ea": saturation_vapour_pressure(ds.d2m.values - 273.15),
            "tp": ds.tp.values * 1000.0,
            "ssrd": ds.ssrd.values / 1e6,
            "wind10": np.hypot(ds.u10.values, ds.v10.values),
        },
        index=pd.DatetimeIndex(ds.valid_time.values),
    )
    daily = hourly.resample("1D").agg(
        {"t2m": ["min", "max"], "ea": "mean", "tp": "sum", "ssrd": "sum", "wind10": "mean"}
    )
    daily.columns = ["t_min_c", "t_max_c", "vapour_pressure_kpa", "precipitation_mm", "solar_radiation_mj", "wind10"]
    # FAO-56, eq. 47: 10 m wind to 2 m.
    daily["wind_2m_ms"] = daily.pop("wind10") * 4.87 / np.log(67.8 * 10.0 - 5.42)
    return daily


def band_node_weights(catchment: pathlib.Path) -> dict[int, dict[str, float]]:
    """Per band, the share of its terrain cells nearest to each ERA5-Land node."""
    with rasterio.open(catchment / "bands.tif") as src:
        band = src.read(1)
        transform, crs = src.transform, src.crs
    rows, cols = np.nonzero(band != 255)
    xs, ys = rasterio.transform.xy(transform, rows, cols)
    lon, lat = Transformer.from_crs(crs, 4326, always_xy=True).transform(np.asarray(xs), np.asarray(ys))
    keys = np.array([f"{round(a / STEP) * STEP:.1f}_{round(o / STEP) * STEP:.1f}" for a, o in zip(lat, lon)])
    weights = {}
    for b in np.unique(band[rows, cols]):
        names, counts = np.unique(keys[band[rows, cols] == b], return_counts=True)
        weights[int(b)] = dict(zip(names, counts / counts.sum()))
    return weights


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catchment", type=pathlib.Path)
    parser.add_argument("spartacus_bands", type=pathlib.Path)
    parser.add_argument("era5land", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--overlap", default="1961-1990")
    parser.add_argument("--check", default="1991-2020")
    args = parser.parse_args()
    o0, o1 = args.overlap.split("-")
    c0, c1 = args.check.split("-")

    weights = band_node_weights(args.catchment)
    nodes = {name for w in weights.values() for name in w}
    missing = [n for n in nodes if not (args.era5land / n).is_dir()]
    if missing:
        raise SystemExit(f"missing ERA5-Land nodes: {sorted(missing)}")
    daily = {n: node_daily(args.era5land / n) for n in sorted(nodes)}
    print(f"read {len(daily)} ERA5-Land nodes", flush=True)

    spartacus = pd.read_csv(args.spartacus_bands, parse_dates=["date"])
    era_vars = ["precipitation_mm", "t_min_c", "t_max_c", "vapour_pressure_kpa", "solar_radiation_mj", "wind_2m_ms"]
    rows = []
    report = []
    for b, w in sorted(weights.items()):
        era = sum(daily[n][era_vars] * share for n, share in w.items())
        sp = spartacus[spartacus.band == b].set_index("date")[["precipitation_mm", "t_min_c", "t_max_c"]]

        # Monthly linear scaling fitted on the overlap.
        fit_e, fit_s = era.loc[o0:o1], sp.loc[o0:o1]
        months_e, months_s = fit_e.index.month, fit_s.index.month
        p_factor = fit_s.precipitation_mm.groupby(months_s).sum() / fit_e.precipitation_mm.groupby(months_e).sum()
        shift = {v: fit_s[v].groupby(months_s).mean() - fit_e[v].groupby(months_e).mean() for v in ("t_min_c", "t_max_c")}
        scaled = era.copy()
        m = scaled.index.month
        scaled["precipitation_mm"] = scaled.precipitation_mm * p_factor.reindex(m).values
        for v in ("t_min_c", "t_max_c"):
            scaled[v] = scaled[v] + shift[v].reindex(m).values

        # Independent check of the scaled ERA5-Land against SPARTACUS.
        chk_e, chk_s = scaled.loc[c0:c1], sp.loc[c0:c1]
        mon_e = chk_e.resample("MS").agg({"precipitation_mm": "sum", "t_min_c": "mean", "t_max_c": "mean"})
        mon_s = chk_s.resample("MS").agg({"precipitation_mm": "sum", "t_min_c": "mean", "t_max_c": "mean"})
        report.append({
            "band": b,
            "p_bias_pct": 100 * (chk_e.precipitation_mm.sum() / chk_s.precipitation_mm.sum() - 1),
            "p_monthly_r": mon_e.precipitation_mm.corr(mon_s.precipitation_mm),
            "p_daily_r": chk_e.precipitation_mm.corr(chk_s.precipitation_mm),
            "tmin_bias": (chk_e.t_min_c - chk_s.t_min_c).mean(),
            "tmax_bias": (chk_e.t_max_c - chk_s.t_max_c).mean(),
            "tmax_daily_r": chk_e.t_max_c.corr(chk_s.t_max_c),
        })

        first_sp = sp.index.min()
        merged = era.copy()
        merged[["precipitation_mm", "t_min_c", "t_max_c"]] = np.nan
        merged.update(sp)
        early = merged.index < first_sp
        merged.loc[early, ["precipitation_mm", "t_min_c", "t_max_c"]] = scaled.loc[early, ["precipitation_mm", "t_min_c", "t_max_c"]]
        merged["source"] = np.where(early, "era5land-scaled", "spartacus")
        merged = merged.loc[: sp.index.max()]
        for date, r in merged.iterrows():
            rows.append([date.date().isoformat(), b, *(f"{r[v]:.3f}" for v in era_vars), r.source])

    rows.sort(key=lambda r: (r[0], r[1]))
    args.out.mkdir(parents=True, exist_ok=True)
    with open(args.out / "forcing_bands.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["date", "band", *era_vars, "source"])
        writer.writerows(rows)
    print(f"wrote {len(rows)} rows, {rows[0][0]} to {rows[-1][0]}")
    print(f"check {args.check}, scaled ERA5-Land against SPARTACUS:")
    print(pd.DataFrame(report).round(3).to_string(index=False))


if __name__ == "__main__":
    main()
