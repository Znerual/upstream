"""Downloads CMIP6 daily climate for a box and the global mean from the Pangeo Google Cloud archive.

Fallback of `isimip_download.py` when the ISIMIP files API queue is too slow: the raw CMIP6 model
output (not bias-adjusted; pattern scaling only needs the change per K of global warming, which
the ISIMIP3b bias adjustment preserves) is read lazily from the public zarr stores listed in
https://storage.googleapis.com/cmip6/pangeo-cmip6.csv, and only the box is kept. Writes netCDF
cut-outs in the layout of `isimip_download.py` (`<model>_<scenario>_<variable>_bbox/<...>.nc`,
`<model>_<scenario>_tas_global-mean/<...>.csv`; the global mean is the area-weighted
monthly mean of `tas` (table Amon), which the export repeats for each day of the month), so `export_climate_patterns.py` reads both.

Licences: the `license` attribute of each archived store (recorded in `licences.json`) still carries the
original text for some centres (CC BY-SA 4.0 for NOAA-GFDL, MRI, NCC and CSIRO, CC BY-NC-SA 4.0 for IPSL),
but the WCRP-CMIP table of source licences (CMIP6_CVs, https://wcrp-cmip.github.io/CMIP6_CVs/docs/CMIP6_source_id_licenses.html,
read 2026-11-23) lists CC BY 4.0 for GFDL-ESM4, IPSL-CM6A-LR, MRI-ESM2-0, NorESM2-MM, ACCESS-CM2, MPI-ESM1-2-HR and
UKESM1-0-LL (relaxed in 2021-2022). The table governs: derived coefficients are shippable with attribution
(data citation of each model). The raw output stays offline by the project's policy; see docs/verification.md
section 7.2 and docs/modules/climate-layer.md.

Usage: uv run --project pipeline --with zarr --with fsspec --with aiohttp --with requests --with dask
         --with cftime python -I pipeline/cmip6_pangeo_download.py OUT_DIR --bbox S,W,N,E
"""

import argparse
import concurrent.futures
import csv
import json
import multiprocessing
import pathlib
import socket
import urllib.request

import dask
import numpy as np
import pandas as pd
import xarray as xr

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

CATALOGUE = "https://storage.googleapis.com/cmip6/pangeo-cmip6.csv"
MODELS = ["GFDL-ESM4", "IPSL-CM6A-LR", "ACCESS-CM2", "MRI-ESM2-0", "NorESM2-MM", "MPI-ESM1-2-HR"]
SCENARIOS = ["historical", "ssp126", "ssp370", "ssp585"]
REGIONAL = ["tasmin", "tasmax", "pr", "hurs"]


def table_of(variable: str) -> str:
    """Daily fields for the regional climate, monthly near-surface temperature for the global mean."""
    return "Amon" if variable == "tas" else "day"


def load_catalogue(cache: pathlib.Path) -> list[dict]:
    if not cache.exists():
        urllib.request.urlretrieve(CATALOGUE, cache)
    with open(cache, newline="") as handle:
        return [r for r in csv.DictReader(handle) if r["table_id"] in ("day", "Amon")]


def choose_member(rows: list[dict], model: str) -> str:
    """The first member (r1i1p1f1 preferred) that has every variable in every scenario."""
    need = {(v, s) for v in REGIONAL + ["tas"] for s in SCENARIOS}
    members: dict[str, set] = {}
    for r in rows:
        if r["source_id"] == model and r["table_id"] == table_of(r["variable_id"]):
            members.setdefault(r["member_id"], set()).add((r["variable_id"], r["experiment_id"]))
    ok = sorted(m for m, have in members.items() if need <= have)
    if not ok:
        raise SystemExit(f"{model}: no member with all variables and scenarios")
    return "r1i1p1f1" if "r1i1p1f1" in ok else ok[0]


def store(rows: list[dict], model: str, member: str, scenario: str, variable: str) -> list[str]:
    found = [
        r for r in rows
        if r["source_id"] == model and r["member_id"] == member and r["experiment_id"] == scenario
        and r["variable_id"] == variable and r["table_id"] == table_of(variable)
    ]
    if not found:
        raise SystemExit(f"no store for {model} {member} {scenario} {variable}")
    return [r["zstore"].replace("gs://", "https://storage.googleapis.com/") for r in found]


def open_longest(urls: list[str]) -> tuple[xr.Dataset, str]:
    """Several stores of one run exist when a model split it (extensions to 2300, other versions): the
    one with the most time steps is the full run to 2100 or longer. The others are closed."""
    candidates = [(xr.open_zarr(u, consolidated=True), u) for u in urls]
    ds, url = max(candidates, key=lambda c: c[0].sizes["time"])
    for other, _ in candidates:
        if other is not ds:
            other.close()
    return ds, url


def fetch(job: tuple, out: pathlib.Path, bbox: tuple, first_year: int) -> dict:
    """Reads one store. Runs in its own short-lived process (see main), so the memory of the global
    chunks read for the box is returned to the system when the store is done."""
    model, scenario, variable, urls = job
    # One chunk at a time: the threaded scheduler held several global daily chunks per store at once.
    dask.config.set(scheduler="synchronous")
    ds, url = open_longest(urls)
    da = ds[variable]
    # Some stores carry time steps out of order or twice (appended segments); a date slice on such
    # an index fails, so sort it and keep the first copy of each step.
    if not da.indexes["time"].is_monotonic_increasing or da.indexes["time"].has_duplicates:
        da = da.sortby("time")
        da = da.isel(time=~da.indexes["time"].duplicated())
    if scenario == "historical":
        da = da.sel(time=slice(f"{first_year}-01-01", None))
    name = f"{model.lower()}_{scenario}_{variable}"
    if variable == "tas":
        weights = np.cos(np.deg2rad(da["lat"]))
        series = da.weighted(weights).mean(("lat", "lon")).load()
        folder = out / f"{name}_global-mean"
        folder.mkdir(parents=True, exist_ok=True)
        dates = series.indexes["time"].strftime("%Y-%m-%d")
        pd.DataFrame({"time": dates, variable: series.values}).to_csv(folder / f"{name}.tmp", index=False)
        (folder / f"{name}.tmp").rename(folder / f"{name}.csv")
    else:
        south, west, north, east = bbox
        sub = da.sel(lat=slice(south, north), lon=slice(west, east)).load()
        folder = out / f"{name}_bbox"
        folder.mkdir(parents=True, exist_ok=True)
        # Written under a temporary name: a folder with a .nc file is a finished download.
        sub.to_dataset(name=variable).to_netcdf(folder / f"{name}.tmp")
        (folder / f"{name}.tmp").rename(folder / f"{name}.nc")
    info = {"key": name, "license": ds.attrs.get("license", "")[:160], "store": url}
    ds.close()
    return info


def licence_of(job: tuple) -> dict:
    """Licence entry of a store whose cut-out exists already; reads only the consolidated metadata."""
    model, scenario, variable, urls = job
    ds, url = open_longest(urls)
    info = {"key": f"{model.lower()}_{scenario}_{variable}", "license": ds.attrs.get("license", "")[:160], "store": url}
    ds.close()
    return info


def write_licences(record: pathlib.Path, members: dict, licences: dict) -> None:
    """Merges into the existing record and replaces it atomically, after every store, so an
    interrupted run keeps the licences of what it finished."""
    old = json.loads(record.read_text()) if record.exists() else {"members": {}, "stores": {}}
    tmp = record.with_suffix(".tmp")
    tmp.write_text(json.dumps({"members": {**old["members"], **members}, "stores": {**old["stores"], **licences}}, indent=1))
    tmp.rename(record)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True, help="south,west,north,east, longitudes 0-360 or -180-180")
    parser.add_argument("--models", nargs="*", default=MODELS)
    parser.add_argument("--scenarios", nargs="*", default=SCENARIOS)
    parser.add_argument("--first-year", type=int, default=1951)
    parser.add_argument("--workers", type=int, default=6)
    args = parser.parse_args()
    south, west, north, east = (float(v) for v in args.bbox.split(","))
    bbox = (south, west % 360, north, east % 360)  # CMIP6 grids use 0-360
    args.out.mkdir(parents=True, exist_ok=True)
    rows = load_catalogue(args.out / "pangeo-cmip6-day.csv")
    record = args.out / "licences.json"
    recorded = json.loads(record.read_text())["stores"] if record.exists() else {}
    jobs = []
    finished = []
    members = {}
    for model in args.models:
        members[model] = choose_member(rows, model)
        for scenario in args.scenarios:
            for variable in REGIONAL + ["tas"]:
                kind = "global-mean" if variable == "tas" else "bbox"
                done = args.out / f"{model.lower()}_{scenario}_{variable}_{kind}"
                job = (model, scenario, variable, store(rows, model, members[model], scenario, variable))
                if done.is_dir() and (any(done.glob("*.nc")) or any(done.glob("*.csv"))):
                    if f"{model.lower()}_{scenario}_{variable}" not in recorded:
                        finished.append(job)
                else:
                    jobs.append(job)
    # Cut-outs from an earlier run that stopped before writing the record get their licence entry
    # from the store metadata.
    licences = {info["key"]: info for info in map(licence_of, finished)}
    write_licences(record, members, licences)
    print(f"members: {members}; {len(jobs)} stores to read; {len(finished)} licence entries recovered", flush=True)
    # One process per store (max_tasks_per_child=1): a long-lived worker kept the freed chunk memory
    # in its heap, and the run grew to 16 GB of resident memory for 160 MB of output.
    context = multiprocessing.get_context("spawn")
    with concurrent.futures.ProcessPoolExecutor(args.workers, mp_context=context, max_tasks_per_child=1) as pool:
        futures = {pool.submit(fetch, j, args.out, bbox, args.first_year): j for j in jobs}
        failed = []
        for n, f in enumerate(concurrent.futures.as_completed(futures), 1):
            model, scenario, variable, _ = futures[f]
            try:
                info = f.result()
            except Exception as error:  # noqa: BLE001 - any error of one store must not stop the others
                failed.append(f"{model} {scenario} {variable}: {error!r}")
                print(f"{n}/{len(jobs)} FAILED {model} {scenario} {variable}: {error!r}", flush=True)
                continue
            licences[info["key"]] = info
            write_licences(record, members, {info["key"]: info})
            print(f"{n}/{len(jobs)} {info['key']}", flush=True)
    if failed:
        raise SystemExit(f"{len(failed)} stores failed (rerun to retry them):\n" + "\n".join(failed))


if __name__ == "__main__":
    main()
