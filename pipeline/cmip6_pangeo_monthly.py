"""Downloads CMIP6 monthly climate (table Amon) for a box and the global mean from the Pangeo archive.

A larger ensemble for the monthly pattern scaling coefficients of `upstream-cli climate patterns --monthly`:
the daily fields of `cmip6_pangeo_download.py` exist for few models, the monthly table for many. Per model
(one member, `r1i1p1f1` preferred) and scenario it writes `<out>/<model>/<scenario>.csv` with the columns
`year,month,gmt_k,tasmin_k,tasmax_k,pr_kgm2s,hurs_pct,rsds_wm2,sfcwind_ms`: the global mean `tas` (area
weighted) and the area-weighted box means of the other variables (cells inside the box widened by `--margin`
degrees; coarse grids have few cells). Missing optional variables (`rsds`, `sfcWind`) are written as empty.

Licences: WCRP-CMIP table of source licences, CC BY 4.0 for the models of `MODELS` (see
`cmip6_pangeo_download.py`); the per-store `license` attribute is recorded in `licences.json`. Raw output stays
offline; only the statistical summary (the pattern table) is a product.

Usage: uv run --project pipeline --with zarr --with fsspec --with aiohttp --with requests --with dask
         --with cftime python -I pipeline/cmip6_pangeo_monthly.py OUT_DIR --bbox S,W,N,E [--margin 1.0]
"""

import argparse
import concurrent.futures
import csv
import json
import pathlib
import socket
import urllib.request

import numpy as np
import pandas as pd
import xarray as xr

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

CATALOGUE = "https://storage.googleapis.com/cmip6/pangeo-cmip6.csv"
# One member per model family (near-duplicates such as the CNRM, EC-Earth, GFDL, INM, MPI and Met Office
# variants are represented once so that no family weighs twice).
MODELS = ["ACCESS-CM2", "CNRM-CM6-1", "CanESM5", "EC-Earth3", "FGOALS-g3", "FIO-ESM-2-0", "GFDL-ESM4",
          "GISS-E2-1-G", "INM-CM5-0", "IPSL-CM6A-LR", "KACE-1-0-G", "MIROC6", "MPI-ESM1-2-HR", "MRI-ESM2-0",
          "UKESM1-0-LL"]
SCENARIOS = ["historical", "ssp245", "ssp585"]
CORE = ["tas", "tasmin", "tasmax", "pr", "hurs"]
OPTIONAL = ["rsds", "sfcWind"]
COLUMNS = {"tasmin": "tasmin_k", "tasmax": "tasmax_k", "pr": "pr_kgm2s", "hurs": "hurs_pct", "rsds": "rsds_wm2",
           "sfcWind": "sfcwind_ms"}


def load_rows(cache: pathlib.Path) -> list[dict]:
    if not cache.exists():
        urllib.request.urlretrieve(CATALOGUE, cache)
    with open(cache, newline="") as handle:
        return [r for r in csv.DictReader(handle) if r["table_id"] == "Amon"]


def member_of(rows: list[dict], model: str) -> str:
    have: dict[str, set] = {}
    for r in rows:
        if r["source_id"] == model:
            have.setdefault(r["member_id"], set()).add((r["variable_id"], r["experiment_id"]))
    ok = sorted(m for m, h in have.items() if all((v, e) in h for v in CORE for e in SCENARIOS))
    if not ok:
        raise SystemExit(f"{model}: no member with all core variables")
    return "r1i1p1f1" if "r1i1p1f1" in ok else ok[0]


def stores(rows, model, member, scenario, variable) -> list[str]:
    found = [r["zstore"].replace("gs://", "https://storage.googleapis.com/") for r in rows
             if r["source_id"] == model and r["member_id"] == member and r["experiment_id"] == scenario
             and r["variable_id"] == variable]
    return found


def series(urls: list[str], variable: str, bbox, margin: float, first_year: int):
    cands = [xr.open_zarr(u, consolidated=True) for u in urls]
    ds = max(cands, key=lambda d: d.sizes["time"])
    da = ds[variable].sortby("time")  # a few stores (MPI-ESM1-2-HR historical) are not monotonic
    da = da.sel(time=slice(f"{first_year}-01-01", None))
    if variable == "tas":
        weights = np.cos(np.deg2rad(da["lat"]))
        s = da.weighted(weights).mean(("lat", "lon"))
    else:
        south, west, north, east = bbox
        lat = da["lat"]
        sub = da.sel(lat=slice(south - margin, north + margin), lon=slice((west - margin) % 360, (east + margin) % 360))
        if sub.sizes["lat"] == 0 or sub.sizes["lon"] == 0:
            sub = da.sel(lat=(south + north) / 2, lon=((west + east) / 2) % 360, method="nearest")
            s = sub
        else:
            s = sub.weighted(np.cos(np.deg2rad(sub["lat"]))).mean(("lat", "lon"))
    s = s.load()
    idx = s.indexes["time"]
    return pd.Series(s.values.astype(float), index=[(t.year, t.month) for t in idx]), ds.attrs.get("license", "")[:160]


def fetch(model, member, scenario, rows, out, bbox, margin, first_year):
    target = out / model / f"{scenario}.csv"
    if target.exists():
        return model, scenario, None
    data = {}
    lic = ""
    for var in CORE + OPTIONAL:
        urls = stores(rows, model, member, scenario, var)
        if not urls:
            if var in CORE:
                raise SystemExit(f"{model} {scenario}: no store for {var}")
            continue
        s, lic = series(urls, var, bbox, margin, first_year)
        data["gmt_k" if var == "tas" else COLUMNS[var]] = s
    frame = pd.DataFrame(data)
    frame.index = pd.MultiIndex.from_tuples(frame.index, names=["year", "month"])
    target.parent.mkdir(parents=True, exist_ok=True)
    frame.to_csv(target.with_suffix(".tmp"))
    target.with_suffix(".tmp").rename(target)
    return model, scenario, lic


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--margin", type=float, default=1.0)
    parser.add_argument("--models", nargs="*", default=MODELS)
    parser.add_argument("--first-year", type=int, default=1951)
    parser.add_argument("--workers", type=int, default=6)
    args = parser.parse_args()
    bbox = tuple(float(v) for v in args.bbox.split(","))
    args.out.mkdir(parents=True, exist_ok=True)
    rows = load_rows(args.out / "pangeo-cmip6-amon.csv")
    members = {m: member_of(rows, m) for m in args.models}
    print(members, flush=True)
    jobs = [(m, members[m], s) for m in args.models for s in SCENARIOS]
    licences = {}
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        futures = [pool.submit(fetch, m, mem, s, rows, args.out, bbox, args.margin, args.first_year) for m, mem, s in jobs]
        for n, f in enumerate(concurrent.futures.as_completed(futures), 1):
            model, scenario, lic = f.result()
            if lic is not None:
                licences[f"{model}_{scenario}"] = lic
            print(f"{n}/{len(jobs)} {model} {scenario}", flush=True)
    record = args.out / "licences.json"
    old = json.loads(record.read_text()) if record.exists() else {"members": {}, "stores": {}}
    record.write_text(json.dumps({"members": {**old["members"], **members}, "stores": {**old["stores"], **licences}}, indent=1))


if __name__ == "__main__":
    main()
