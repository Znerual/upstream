"""Downloads EURO-CORDEX (EUR-11) monthly precipitation and 2 m temperature for a box, and the global mean
temperature of the driving CMIP5 model, from the ESGF (OPeNDAP subsetting, no login).

Input of the regional precipitation patterns (`upstream-cli climate patterns-regional`, config switch
`[climate_patterns] precipitation_source = "euro-cordex"`, docs/modules/climate-layer.md). Python only
downloads and converts; the fit is in Rust.

Per run (driving GCM, RCM, ensemble member) and experiment the cut-out of the model cells inside the box
(widened by `--margin`) is written to `<out>/<gcm>__<rcm>__<member>/<experiment>/<variable>_<period>.nc`,
the global-mean `tas` of the driving GCM member (area weighted) to `<out>/gcm-global/<model>_<member>_<experiment>.csv`.
`<out>/runs.json` records the dataset ids, data nodes and versions that were read. `cordex_convert.py` turns this
into the table the fit reads.

Licences: the ESGF index carries no licence field. The terms of a run follow the CORDEX terms of use (2013):
unrestricted (commercial use allowed) or non-commercial, set by the modelling centre. The Copernicus Climate Data
Store lists the runs it hosts as unrestricted except BOUN-RegCM4-3 and RU-CORE-RegCM4-3; `LICENCE_CDS_UNRESTRICTED`
below names the RCMs this script accepts on that basis. See docs/verification.md.

Usage: uv run --project pipeline --with netcdf4 python -I pipeline/cordex_download.py OUT_DIR --bbox S,W,N,E
         [--margin 1.5] [--runs gcm:rcm:member ...] [--experiments historical rcp85] [--workers 8] [--tas-http]
"""

import argparse
import concurrent.futures
import csv
import json
import pathlib
import sys
import threading
import time
import urllib.parse
import urllib.request

import numpy as np
import xarray as xr

INDEX = "https://esgf-data.dkrz.de/esg-search/search"
# Run list: ESGF driving_model:rcm_name:ensemble, CMIP5 model for the global mean.
# EC-EARTH-driven runs are left out: its CMIP5 global temperature is only on the ESGF node of ICHEC, which did not
# answer on 2026-11-23.
# In order of priority: the runs with the most distinct driving models and RCMs first. The transfer of whole files
# from the DKRZ and CEDA nodes is slow (about 2 MB/s in total on 2026-11-23, 0.9 GB of precipitation per run), the
# DMI node (HIRHAM5) subsets by OPeNDAP and is cheap.
RUNS = [
    "CNRM-CERFACS-CNRM-CM5:HIRHAM5:r1i1p1", "MOHC-HadGEM2-ES:HIRHAM5:r1i1p1",
    "MPI-M-MPI-ESM-LR:HIRHAM5:r1i1p1", "NCC-NorESM1-M:HIRHAM5:r1i1p1", "IPSL-IPSL-CM5A-MR:HIRHAM5:r1i1p1",
    "CNRM-CERFACS-CNRM-CM5:RACMO22E:r1i1p1", "MOHC-HadGEM2-ES:RACMO22E:r1i1p1",
    "MPI-M-MPI-ESM-LR:RACMO22E:r1i1p1", "NCC-NorESM1-M:RACMO22E:r1i1p1",
    "CNRM-CERFACS-CNRM-CM5:CCLM4-8-17:r1i1p1", "MPI-M-MPI-ESM-LR:CCLM4-8-17:r1i1p1",
    "MOHC-HadGEM2-ES:CCLM4-8-17:r1i1p1", "MOHC-HadGEM2-ES:HadREM3-GA7-05:r1i1p1",
    "MPI-M-MPI-ESM-LR:REMO2015:r3i1p1", "NCC-NorESM1-M:REMO2015:r1i1p1", "CNRM-CERFACS-CNRM-CM5:REMO2015:r1i1p1",
]
# CMIP5 model name of the driving model (as the ESGF names it for project CMIP5).
CMIP5 = {"CNRM-CERFACS-CNRM-CM5": "CNRM-CM5", "ICHEC-EC-EARTH": "EC-EARTH", "IPSL-IPSL-CM5A-MR": "IPSL-CM5A-MR",
         "MOHC-HadGEM2-ES": "HadGEM2-ES", "MPI-M-MPI-ESM-LR": "MPI-ESM-LR", "NCC-NorESM1-M": "NorESM1-M"}
EXPERIMENTS = ["historical", "rcp85"]
VARIABLES = {"pr": "pr", "tas": "tas"}
# RCMs of the CORDEX runs accepted here: all hosted unrestricted by the Copernicus Climate Data Store.
LICENCE_CDS_UNRESTRICTED = {"CCLM4-8-17", "HIRHAM5", "RACMO22E", "HadREM3-GA7-05", "COSMO-crCLIM-v1-1", "REMO2015"}


def search(params: dict, tries=4) -> list[dict]:
    query = urllib.parse.urlencode({**params, "format": "application/solr+json", "latest": "true",
                                    "distrib": "true", "limit": 400})
    for attempt in range(tries):
        try:
            with urllib.request.urlopen(f"{INDEX}?{query}", timeout=120) as response:
                return json.load(response)["response"]["docs"]
        except Exception as error:
            print(f"  search retry {attempt + 1}: {error}", file=sys.stderr, flush=True)
            time.sleep(10 * (attempt + 1))
    raise RuntimeError(f"ESGF search failed: {params}")


# Data nodes whose OPeNDAP service works (checked 2026-11-23; the DKRZ service answers 404, CEDA 503): only these are
# subsetted remotely, the others are downloaded whole by HTTP.
DAP_NODES = {"cordexesg.dmi.dk"}


def opendap_urls(doc: dict) -> str | None:
    if doc.get("data_node") not in DAP_NODES:
        return None
    for u in doc.get("url", []):
        if u.endswith("|application/opendap-html|OPENDAP"):
            return u.split("|")[0].removesuffix(".html")
    return None


def http_url(doc: dict) -> str | None:
    for u in doc.get("url", []):
        if u.endswith("|application/netcdf|HTTPServer"):
            return u.split("|")[0]
    return None


def open_doc(doc: dict, cache: pathlib.Path) -> xr.Dataset:
    """Opens a file of the ESGF: OPeNDAP (only the requested part is transferred), and when the data node's
    OPeNDAP service is down the whole file by HTTP into `cache`, which the caller removes afterwards."""
    dap = opendap_urls(doc)
    if dap:
        try:
            return open_remote(dap)
        except OSError as error:
            print(f"    OPeNDAP failed ({str(error)[-120:]}), trying HTTP", flush=True)
    url = http_url(doc)
    if url is None:
        raise OSError("no access method")
    cache.mkdir(parents=True, exist_ok=True)
    local = cache / doc["title"]
    if not local.exists():
        urllib.request.urlretrieve(url, local.with_suffix(".part"))
        local.with_suffix(".part").rename(local)
    return xr.open_dataset(local, engine="netcdf4", decode_times=False)


def file_groups(params: dict) -> dict[str, list[dict]]:
    """File documents of the search, grouped by dataset id without the data node: files of each replica."""
    docs = search({"type": "File", **params})
    groups: dict[str, list[dict]] = {}
    for d in docs:
        groups.setdefault(d["dataset_id"], []).append(d)
    return groups


def open_remote(url: str, tries=3) -> xr.Dataset:
    for attempt in range(tries):
        try:
            return xr.open_dataset(url, engine="netcdf4", decode_times=False)
        except Exception as error:
            last = error
            time.sleep(5 * (attempt + 1))
    raise OSError(f"{url}: {last}")


def cutout(ds: xr.Dataset, variable: str, bbox, margin: float) -> xr.Dataset:
    """The model cells inside the box widened by `margin`, as a rectangular index window of the grid."""
    south, west, north, east = bbox
    lat, lon = ds["lat"].values, ds["lon"].values
    lon = np.where(lon > 180, lon - 360, lon)
    mask = (lat >= south - margin) & (lat <= north + margin) & (lon >= west - margin) & (lon <= east + margin)
    rows, cols = np.where(mask)
    ydim, xdim = ds[variable].dims[1], ds[variable].dims[2]
    window = ds[[variable]].isel({ydim: slice(rows.min(), rows.max() + 1), xdim: slice(cols.min(), cols.max() + 1)})
    coords = ds[["lat", "lon"]].isel({ydim: slice(rows.min(), rows.max() + 1), xdim: slice(cols.min(), cols.max() + 1)})
    window = window.assign_coords(lat=coords["lat"], lon=coords["lon"])
    window.attrs = {k: v for k, v in ds.attrs.items() if k in ("institution", "institute_id", "model_id", "driving_model_id",
                                                                 "driving_experiment_name", "driving_model_ensemble_member",
                                                                 "CORDEX_domain", "contact", "references", "project_id")}
    return window.load()


LOCK = threading.Lock()  # the netCDF library is not thread safe; downloads run in parallel, reads one at a time


def plan_cordex(gcm, rcm, member, experiment, variable):
    """File documents of one run, experiment and variable (one dataset: the original copy before replicas)."""
    # The rcm_name facet of some DKRZ datasets is wrong in the index (for example RACMO22E and CCLM4-8-17
    # runs listed as ICON-2024-01): select the datasets by the RCM in their id instead.
    datasets = search({"type": "Dataset", "project": "CORDEX", "domain": "EUR-11", "driving_model": gcm,
                       "ensemble": member, "experiment": experiment, "time_frequency": "mon", "variable": variable})
    wanted = sorted(d["id"] for d in datasets if f".{member}.{rcm}." in d["id"])
    if not wanted:
        return None, []
    dataset_id = wanted[-1]  # the newest version
    return dataset_id, sorted(search({"type": "File", "dataset_id": dataset_id}), key=lambda d: d["title"])


def fetch_part(doc, target: pathlib.Path, variable, bbox, margin, cache: pathlib.Path):
    if target.exists():
        return
    dap = opendap_urls(doc)
    ds = None
    if dap:
        try:
            with LOCK:
                ds = open_remote(dap)
        except OSError:
            ds = None
    if ds is None:
        url = http_url(doc)
        if url is None:
            raise OSError(f"{doc['title']}: no access method")
        cache.mkdir(parents=True, exist_ok=True)
        local = cache / doc["title"]
        urllib.request.urlretrieve(url, local.with_suffix(".part"))
        local.with_suffix(".part").rename(local)
        with LOCK:
            ds = xr.open_dataset(local, engine="netcdf4", decode_times=False)
    with LOCK:
        part = cutout(ds, variable, bbox, margin)
        ds.close()
    part.to_netcdf(target.with_suffix(".tmp"))
    target.with_suffix(".tmp").rename(target)
    (cache / doc["title"]).unlink(missing_ok=True)


def fetch_global(out: pathlib.Path, gcm, member, experiment, record):
    """Area-weighted global mean tas by month of the driving GCM member (CMIP5, table Amon)."""
    model = CMIP5[gcm]
    target = out / "gcm-global" / f"{model}_{member}_{experiment}.csv"
    if target.exists():
        return True
    groups = file_groups({"project": "CMIP5", "model": model, "experiment": experiment, "ensemble": member,
                          "time_frequency": "mon", "cmor_table": "Amon", "variable": "tas"})
    ordered = sorted(groups.items(), key=lambda kv: (all(d.get("replica") for d in kv[1]), kv[0]))
    for dataset_id, docs in ordered:
        rows = []
        try:
            for doc in sorted(docs, key=lambda d: d["title"]):
                if doc["title"].rsplit("_", 1)[-1][:6] > "210012":
                    continue  # extension runs after 2100 are not needed
                cache = out / "cache"
                local = None
                dap = opendap_urls(doc)
                ds = None
                if dap:
                    try:
                        with LOCK:
                            ds = open_remote(dap)
                    except OSError:
                        ds = None
                if ds is None:
                    cache.mkdir(parents=True, exist_ok=True)
                    local = cache / doc["title"]
                    urllib.request.urlretrieve(http_url(doc), local.with_suffix(".part"))
                    local.with_suffix(".part").rename(local)
                    with LOCK:
                        ds = xr.open_dataset(local, engine="netcdf4", decode_times=False)
                with LOCK:
                    dec = xr.decode_cf(ds, decode_times=xr.coders.CFDatetimeCoder(use_cftime=True))
                    weights = np.cos(np.deg2rad(dec["lat"]))
                    series = dec["tas"].weighted(weights).mean(("lat", "lon")).load()
                    ds.close()
                if local:
                    local.unlink(missing_ok=True)
                for t, v in zip(series["time"].values, series.values):
                    rows.append((t.year, t.month, float(v)))
        except Exception as error:
            print(f"  {dataset_id}: {error}; trying next copy", flush=True)
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        rows = sorted(set(rows))
        with open(target.with_suffix(".tmp"), "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["year", "month", "gmt_k"])
            writer.writerows(rows)
        target.with_suffix(".tmp").rename(target)
        record[f"gcm-global__{model}_{member}_{experiment}"] = dataset_id
        return True
    print(f"  no usable global tas: {model} {member} {experiment}", flush=True)
    return False


def rcm_on_dap(gcm: str, rcm: str) -> bool:
    return rcm == "HIRHAM5"  # hosted by the DMI node


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True, help="S,W,N,E of the catchment box")
    parser.add_argument("--margin", type=float, default=1.5)
    parser.add_argument("--runs", nargs="*", default=RUNS)
    parser.add_argument("--experiments", nargs="*", default=EXPERIMENTS)
    parser.add_argument("--workers", type=int, default=12)
    parser.add_argument("--tas-http", action="store_true", help="also fetch 2 m temperature of runs on the slow nodes")
    args = parser.parse_args()
    bbox = tuple(float(v) for v in args.bbox.split(","))
    args.out.mkdir(parents=True, exist_ok=True)
    record_file = args.out / "runs.json"
    record = json.loads(record_file.read_text()) if record_file.exists() else {}
    jobs, markers, globals_ = [], [], set()
    for run in args.runs:
        gcm, rcm, member = run.split(":")
        if rcm not in LICENCE_CDS_UNRESTRICTED:
            print(f"skip {run}: RCM not on the unrestricted list", flush=True)
            continue
        for experiment in args.experiments:
            globals_.add((gcm, member, experiment))
            for variable in VARIABLES:
                if variable == "tas" and not args.tas_http and not rcm_on_dap(gcm, rcm):
                    continue  # temperature only where the subsetting is cheap
                folder = args.out / f"{gcm}__{rcm}__{member}" / experiment
                if (folder / f"{variable}.done").exists():
                    continue
                dataset_id, docs = plan_cordex(gcm, rcm, member, experiment, variable)
                if not docs:
                    print(f"  no dataset: {run} {experiment} {variable}", flush=True)
                    continue
                folder.mkdir(parents=True, exist_ok=True)
                for doc in docs:
                    target = folder / f"{variable}_{doc['title'].rsplit('_', 1)[-1]}"
                    jobs.append((doc, target, variable))
                markers.append((folder / f"{variable}.done", dataset_id, [t for d, t, v in jobs if t.parent == folder
                                                                          and t.name.startswith(variable + "_")],
                                f"{gcm}__{rcm}__{member}__{experiment}__{variable}"))
    print(f"{len(jobs)} files to fetch", flush=True)
    failed = set()
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        gfutures = {pool.submit(fetch_global, args.out, g, m, e, record): (g, m, e) for g, m, e in sorted(globals_)}
        futures = {pool.submit(fetch_part, doc, target, variable, bbox, args.margin, args.out / "cache"): target
                   for doc, target, variable in jobs}
        for n, future in enumerate(concurrent.futures.as_completed(list(futures) + list(gfutures)), 1):
            try:
                future.result()
            except Exception as error:
                target = futures.get(future) or gfutures.get(future)
                failed.add(str(target))
                print(f"  FAILED {target}: {str(error)[:200]}", flush=True)
            if n % 20 == 0:
                print(f"{n}/{len(futures) + len(gfutures)} done", flush=True)
    for marker, dataset_id, targets, key in markers:
        if all(t.exists() for t in targets):
            marker.write_text(dataset_id)
            record[key] = dataset_id
    record_file.write_text(json.dumps(record, indent=1, sort_keys=True))
    print(f"finished, {len(failed)} failures", flush=True)


if __name__ == "__main__":
    main()
