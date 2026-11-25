"""Downloads EURO-CORDEX (EUR-11) monthly precipitation and 2 m temperature for a box, and the global mean
temperature of the driving CMIP5 model, from the ESGF (no login).

Input of the regional precipitation patterns (`upstream-cli climate patterns-regional`, config switch
`[climate_patterns] precipitation_source = "euro-cordex"`, docs/modules/climate-layer.md). Python only
downloads and converts; the fit is in Rust.

Per run (driving GCM, RCM, ensemble member) and experiment the cut-out of the model cells inside the box
(widened by `--margin`) is written to `<out>/<gcm>__<rcm>__<member>/<experiment>/<variable>_<period>.nc`, the
global-mean `tas` of the driving GCM member (area weighted) to `<out>/gcm-global/<model>_<member>_<experiment>.csv`.
`<out>/runs.json` records the dataset ids that were read. `cordex_convert.py` turns this into the table the fit reads.

Access: the data nodes of the DKRZ and CEDA offer only whole files (their OPeNDAP services were down on 2026-11-23:
DKRZ answers 404, CEDA 503), downloaded by HTTP with a few parallel streams (more streams were throttled) and cut out
locally; the DMI node (HIRHAM5) subsets by OPeNDAP, which is done one file at a time (the netCDF library is not
thread safe). Temperature is fetched for the OPeNDAP runs only unless `--tas-http` is given.

Licences: the ESGF index carries no licence field. The terms of a run follow the CORDEX terms of use (2013):
unrestricted (commercial use allowed) or non-commercial, set by the modelling centre. The Copernicus Climate Data
Store lists the CORDEX runs it hosts as unrestricted except BOUN-RegCM4-3 and RU-CORE-RegCM4-3 (not used);
`LICENCE_CDS_UNRESTRICTED` names the RCMs this script accepts on that basis, and every pair of `RUNS` is in the CDS
catalogue of EUR-11 runs (checked against its constraints file, 2026-11-23). CMIP5 output is unrestricted since May
2020 (PCMDI terms of use). See docs/verification.md.

Usage: uv run --project pipeline --with netcdf4 --with cftime python -I pipeline/cordex_download.py OUT_DIR
         --bbox S,W,N,E [--margin 1.5] [--runs gcm:rcm:member ...] [--experiments historical rcp85]
         [--workers 5] [--tas-http]
"""

import argparse
import concurrent.futures
import csv
import http.client
import json
import os
import pathlib
import socket
import sys
import time
import urllib.parse
import urllib.request

import numpy as np
import xarray as xr

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

# ESGF search indexes (federated: each answers for the data nodes of all), tried in this order. On 2026-11-25
# esgf-data.dkrz.de took no connection and esgf.ceda.ac.uk answered 503, while the indexes of LIU (Sweden) and NCI
# (Australia) answered with the same datasets; the files themselves come from the data nodes (DKRZ, CEDA, DMI).
INDEXES = ["https://esgf-data.dkrz.de/esg-search/search", "https://esg-dn1.nsc.liu.se/esg-search/search",
           "https://esgf.nci.org.au/esg-search/search", "https://esgf.ceda.ac.uk/esg-search/search"]
INDEX = INDEXES[0]  # the index in use, set by `pick_index`
# Errors of a request that a retry or the next server may cure: connection and HTTP errors (URLError and timeouts
# are OSError), a cut-off transfer (http.client), an answer that is not the expected JSON.
NETWORK_ERRORS = (OSError, http.client.HTTPException, ValueError, KeyError)
# Seconds a connection to the index may take before the index counts as unreachable.
PROBE_S = 20
# Run list: ESGF driving_model:rcm_name:ensemble. EC-EARTH-driven runs are left out: its CMIP5 global temperature is
# only on the ESGF node of ICHEC, which did not answer on 2026-11-23. In order of priority; the transfer of whole files
# is slow (about 2-3 MB/s on 2026-11-23, 0.9 GB of precipitation per run), the DMI node (HIRHAM5) is cheap.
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
VARIABLES = ["pr", "tas"]
# RCMs of the CORDEX runs accepted here: all hosted unrestricted by the Copernicus Climate Data Store.
LICENCE_CDS_UNRESTRICTED = {"CCLM4-8-17", "HIRHAM5", "RACMO22E", "HadREM3-GA7-05", "COSMO-crCLIM-v1-1", "REMO2015"}
# Data nodes whose OPeNDAP service works (checked 2026-11-23).
DAP_NODES = {"cordexesg.dmi.dk"}


def pick_index(candidates: list[str]) -> str | None:
    """The first index that accepts a connection within PROBE_S seconds and answers a one-row search."""
    query = urllib.parse.urlencode({"project": "CORDEX", "type": "Dataset", "limit": 1, "distrib": "false",
                                    "format": "application/solr+json"})
    for url in candidates:
        try:
            with urllib.request.urlopen(f"{url}?{query}", timeout=PROBE_S) as response:
                json.load(response)["response"]["docs"]
            return url
        except NETWORK_ERRORS as error:
            print(f"ESGF index {url} not usable ({str(error)[:80]})", flush=True)
    return None


def search(params: dict, tries=4) -> list[dict]:
    query = urllib.parse.urlencode({**params, "format": "application/solr+json", "latest": "true",
                                    "distrib": "true", "limit": 400})
    for attempt in range(tries):
        try:
            with urllib.request.urlopen(f"{INDEX}?{query}", timeout=120) as response:
                return json.load(response)["response"]["docs"]
        except NETWORK_ERRORS as error:
            print(f"  search retry {attempt + 1}: {error}", file=sys.stderr, flush=True)
            time.sleep(10 * (attempt + 1))
    raise RuntimeError(f"ESGF search failed: {params}")


def link(doc: dict, kind: str) -> str | None:
    """The access URL of a File document: `HTTPServer` or `OPENDAP` (without the .html of the form page)."""
    for u in doc.get("url", []):
        if u.endswith(f"|{kind}"):
            return u.split("|")[0].removesuffix(".html")
    return None


def download(url: str, target: pathlib.Path, tries=4) -> pathlib.Path:
    """Whole-file download with a socket timeout (a stalled connection is dropped and retried)."""
    if target.exists():
        return target
    part = target.with_suffix(".part")
    for attempt in range(tries):
        try:
            with urllib.request.urlopen(url, timeout=60) as response, open(part, "wb") as handle:
                while chunk := response.read(1 << 20):
                    handle.write(chunk)
            part.rename(target)
            return target
        except (OSError, http.client.HTTPException) as error:
            print(f"  download retry {attempt + 1} ({target.name}): {str(error)[:100]}", flush=True)
            time.sleep(10 * (attempt + 1))
    raise OSError(f"{url}: download failed")


def cutout(ds: xr.Dataset, variable: str, bbox, margin: float) -> xr.Dataset:
    """The model cells inside the box widened by `margin`, as a rectangular index window of the grid."""
    south, west, north, east = bbox
    # The 2-D coordinates are called lat/lon, or latitude/longitude (HadREM3).
    latname, lonname = ("lat", "lon") if "lat" in ds.variables else ("latitude", "longitude")
    lat, lon = ds[latname].values, ds[lonname].values
    lon = np.where(lon > 180, lon - 360, lon)
    mask = (lat >= south - margin) & (lat <= north + margin) & (lon >= west - margin) & (lon <= east + margin)
    rows, cols = np.where(mask)
    ydim, xdim = ds[variable].dims[1], ds[variable].dims[2]
    window = {ydim: slice(rows.min(), rows.max() + 1), xdim: slice(cols.min(), cols.max() + 1)}
    out = ds[[variable]].isel(window)
    out = out.assign_coords(lat=ds[latname].isel(window), lon=ds[lonname].isel(window))
    out.attrs = {k: v for k, v in ds.attrs.items() if k in ("institution", "institute_id", "model_id", "driving_model_id",
                                                              "driving_experiment_name", "driving_model_ensemble_member",
                                                              "CORDEX_domain", "contact", "references", "project_id")}
    return out.load()


def write_cutout(source, target: pathlib.Path, variable, bbox, margin) -> None:
    ds = xr.open_dataset(source, engine="netcdf4", decode_times=False)
    try:
        part = cutout(ds, variable, bbox, margin)
    finally:
        ds.close()
    part.to_netcdf(target.with_suffix(".tmp"))
    target.with_suffix(".tmp").rename(target)


def global_mean_series(paths: list[pathlib.Path]) -> list[tuple[int, int, float]]:
    rows = []
    for path in paths:
        with xr.open_dataset(path, engine="netcdf4", decode_times=False) as raw:
            ds = xr.decode_cf(raw, decode_times=xr.coders.CFDatetimeCoder(use_cftime=True))
            weights = np.cos(np.deg2rad(ds["lat"]))
            series = ds["tas"].weighted(weights).mean(("lat", "lon")).load()
        rows += [(t.year, t.month, float(v)) for t, v in zip(series["time"].values, series.values)]
    return sorted(set(rows))


def fetch_global_files(copies, cache: pathlib.Path):
    """Downloads the tas files of the first copy of the CMIP5 dataset that works: (dataset id, local files)."""
    for dataset_id, docs in copies:
        # The CMIP5 dataset holds all variables of the table: tas only, and no extension runs after 2100.
        docs = [d for d in docs if d["title"].startswith("tas_") and d["title"].rsplit("_", 1)[-1][:6] <= "210012"]
        try:
            return dataset_id, [download(link(d, "application/netcdf|HTTPServer"), cache / d["title"], tries=2) for d in docs]
        except OSError as error:
            print(f"  {dataset_id}: {error}; next copy", flush=True)
    raise OSError("no usable copy")


def dataset_files(params: dict, id_part: str | None = None):
    """[(dataset id, file documents)] of the datasets matching the search, originals before replicas."""
    datasets = search({"type": "Dataset", **params})
    if id_part:
        datasets = [d for d in datasets if id_part in d["id"]]
    out = []
    for dataset_id in sorted({d["id"] for d in datasets}, reverse=True):
        docs = sorted(search({"type": "File", "dataset_id": dataset_id}), key=lambda d: d["title"])
        if docs:
            out.append((dataset_id, docs))
    return sorted(out, key=lambda item: all(d.get("replica") for d in item[1]))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True, help="S,W,N,E of the catchment box")
    parser.add_argument("--margin", type=float, default=1.5)
    parser.add_argument("--runs", nargs="*", default=RUNS)
    parser.add_argument("--experiments", nargs="*", default=EXPERIMENTS)
    parser.add_argument("--workers", type=int, default=5)
    parser.add_argument("--tas-http", action="store_true", help="also fetch 2 m temperature of runs on the slow nodes")
    parser.add_argument("--index", action="append", help="ESGF search URL to try (repeatable; default INDEXES)")
    args = parser.parse_args()
    bbox = tuple(float(v) for v in args.bbox.split(","))
    out, cache = args.out, args.out / "cache"
    out.mkdir(parents=True, exist_ok=True)
    cache.mkdir(exist_ok=True)
    # Timeouts of the netCDF library's OPeNDAP client (it hangs otherwise on a dead server).
    rc = out / "dodsrc"
    rc.write_text("HTTP.TIMEOUT=120\nHTTP.CONNECTTIMEOUT=60\n")
    os.environ["DODSRC"] = str(rc)
    # The search index first: an index that does not accept a connection within PROBE_S seconds is skipped at once, and
    # when none answers the run ends (exit code 2) instead of letting every search retry its timeouts (on 2026-11-25
    # the DKRZ index answered no SYN for 42 minutes). The runs already on disk stay usable.
    global INDEX
    chosen = pick_index(args.index or INDEXES)
    if chosen is None:
        print("no ESGF index reachable; no download, the runs on disk stay as they are", flush=True)
        sys.exit(2)
    INDEX = chosen
    print(f"ESGF index: {INDEX}", flush=True)
    record_file = out / "runs.json"
    record = json.loads(record_file.read_text()) if record_file.exists() else {}
    runs = []
    for run in args.runs:
        gcm, rcm, member = run.split(":")
        if rcm not in LICENCE_CDS_UNRESTRICTED:
            print(f"skip {run}: RCM not on the unrestricted list", flush=True)
            continue
        runs.append((gcm, rcm, member))

    todo = []  # (futures, kind, payload), finished in this order
    pool = concurrent.futures.ThreadPoolExecutor(args.workers)
    # The global mean temperature of the driving models first (all files of the first copy of the dataset).
    for gcm, member, experiment in sorted({(g, m, e) for g, _, m in runs for e in args.experiments}):
        target = out / "gcm-global" / f"{CMIP5[gcm]}_{member}_{experiment}.csv"
        if target.exists():
            continue
        try:
            copies = dataset_files({"project": "CMIP5", "model": CMIP5[gcm], "experiment": experiment,
                                    "ensemble": member, "time_frequency": "mon", "cmor_table": "Amon",
                                    "variable": "tas"})
        except RuntimeError as error:
            # An index that does not answer leaves this run for a later attempt; the others go on.
            print(f"  search failed, skipped: {error}", flush=True)
            continue
        if not copies:
            print(f"  no CMIP5 dataset: {gcm} {member} {experiment}", flush=True)
            continue
        todo.append(([pool.submit(fetch_global_files, copies, cache)], "global", (target,)))
    # The CORDEX files.
    dap_items = []
    for gcm, rcm, member in runs:
        for experiment in args.experiments:
            for variable in VARIABLES:
                if variable == "tas" and rcm != "HIRHAM5" and not args.tas_http:
                    continue
                folder = out / f"{gcm}__{rcm}__{member}" / experiment
                if (folder / f"{variable}.done").exists():
                    continue
                try:
                    found = dataset_files({"project": "CORDEX", "domain": "EUR-11", "driving_model": gcm,
                                           "ensemble": member, "experiment": experiment, "time_frequency": "mon",
                                           "variable": variable}, f".{member}.{rcm}.")
                except RuntimeError as error:
                    print(f"  search failed, skipped: {error}", flush=True)
                    continue
                if not found:
                    print(f"  no dataset: {gcm} {rcm} {member} {experiment} {variable}", flush=True)
                    continue
                dataset_id, docs = found[0]
                folder.mkdir(parents=True, exist_ok=True)
                targets = []
                for doc in docs:
                    target = folder / f"{variable}_{doc['title'].rsplit('_', 1)[-1]}"
                    targets.append(target)
                    if target.exists():
                        continue
                    if doc.get("data_node") in DAP_NODES:
                        dap_items.append((doc, target, variable))
                    else:
                        local = cache / doc["title"]
                        future = pool.submit(download, link(doc, "application/netcdf|HTTPServer"), local)
                        todo.append(([future], "cordex", (local, target, variable)))
                record[f"{gcm}__{rcm}__{member}__{experiment}__{variable}"] = dataset_id
                todo.append(([], "marker", (folder / f"{variable}.done", dataset_id, targets)))
    print(f"{len(todo)} jobs, {len(dap_items)} OPeNDAP files", flush=True)

    # OPeNDAP files in this thread (the netCDF library is not thread safe) while the downloads run in the background.
    for doc, target, variable in dap_items:
        try:
            ds = xr.open_dataset(link(doc, "application/opendap-html|OPENDAP"), engine="netcdf4", decode_times=False)
            part = cutout(ds, variable, bbox, args.margin)
            ds.close()
            part.to_netcdf(target.with_suffix(".tmp"))
            target.with_suffix(".tmp").rename(target)
        except Exception as error:  # noqa: BLE001 - one failed remote file (netCDF, OPeNDAP or xarray error of any kind) must not stop the others; reported, and the run's marker stays unset
            print(f"  FAILED (OPeNDAP) {target.name}: {str(error)[:150]}", flush=True)
    failed = 0
    for futures, kind, payload in todo:
        try:
            results = [f.result() for f in futures]
            if kind == "cordex":
                local, target, variable = payload
                write_cutout(local, target, variable, bbox, args.margin)
                local.unlink(missing_ok=True)
            elif kind == "global":
                (target,) = payload
                dataset_id, locals_ = results[0]
                rows = global_mean_series(locals_)
                target.parent.mkdir(exist_ok=True)
                with open(target.with_suffix(".tmp"), "w", newline="") as handle:
                    writer = csv.writer(handle)
                    writer.writerow(["year", "month", "gmt_k"])
                    writer.writerows(rows)
                target.with_suffix(".tmp").rename(target)
                record[f"gcm-global__{target.stem}"] = dataset_id
                for p in locals_:
                    p.unlink(missing_ok=True)
            else:
                marker, dataset_id, targets = payload
                if all(t.exists() for t in targets):
                    marker.write_text(dataset_id)
        except Exception as error:  # noqa: BLE001 - a failed job (download, cut-out or global mean) must not stop the others; counted, reported and left for the next run
            failed += 1
            print(f"  FAILED {kind} {payload[0].name}: {str(error)[:150]}", flush=True)
            if kind == "cordex" and isinstance(error, OSError):
                # A whole file that netCDF cannot read is truncated (an interrupted transfer of an older version of
                # this script left such files in the cache on 2026-11-23): drop it so that the next run fetches it.
                payload[0].unlink(missing_ok=True)
        record_file.write_text(json.dumps(record, indent=1, sort_keys=True))
    pool.shutdown()
    print(f"finished, {failed} failures", flush=True)


if __name__ == "__main__":
    main()
