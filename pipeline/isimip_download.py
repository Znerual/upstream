"""Downloads ISIMIP3b bias-adjusted CMIP6 daily climate for a bounding box and the global mean.

ISIMIP3b atmospheric input data (bias-adjusted, trend-preserving, 0.5 degree, daily) of five
CMIP6 models under historical, SSP1-2.6, SSP3-7.0 and SSP5-8.5. Licence: CC0 1.0 (DataCite
rights field of 10.48364/ISIMIP.842396, see docs/verification.md). The files are global and about
1 GB per variable and decade, so the cut-out runs on the ISIMIP files API (operations
`cutout_bbox` for the box and `select_bbox` with `compute_mean` for the global mean). The
API needs no account. Jobs are queued on the server: the script submits them once (job ids in
`jobs.json`) and `--poll` collects the results; run it again until everything is downloaded.

Only downloads and unpacks; the conversion to the formats read by the Rust code is
`export_climate_patterns.py`.

Usage: uv run --project pipeline python -I pipeline/isimip_download.py OUT_DIR
         --bbox S,W,N,E [--gcms ...] [--scenarios ...] [--variables ...] [--first-year 1951]
"""

import argparse
import json
import pathlib
import socket
import time
import urllib.parse
import urllib.request
import zipfile

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

SEARCH = "https://data.isimip.org/api/v1/datasets/?"
FILES_API = "https://files.isimip.org/api/v2"
GCMS = ["gfdl-esm4", "ipsl-cm6a-lr", "mpi-esm1-2-hr", "mri-esm2-0", "ukesm1-0-ll"]
SCENARIOS = ["historical", "ssp126", "ssp370", "ssp585"]
# Regional fields needed for the patterns; the global mean uses tas only.
REGIONAL = ["tasmin", "tasmax", "pr", "hurs"]


def get_json(url: str, data: dict | None = None) -> dict:
    request = urllib.request.Request(url)
    body = None
    if data is not None:
        body = json.dumps(data).encode()
        request.add_header("Content-Type", "application/json")
    with urllib.request.urlopen(request, body, timeout=120) as response:
        return json.load(response)


def dataset_files(gcm: str, scenario: str, variable: str, first_year: int) -> list[str]:
    query = urllib.parse.urlencode(
        {"simulation_round": "ISIMIP3b", "product": "InputData", "climate_forcing": gcm, "climate_scenario": scenario,
         "climate_variable": variable, "time_step": "daily", "bias_adjustment": "w5e5", "page_size": 5}
    )
    results = get_json(SEARCH + query)["results"]
    if len(results) != 1:
        raise SystemExit(f"expected one dataset for {gcm} {scenario} {variable}, got {len(results)}")
    out = []
    for f in results[0]["files"]:
        last_year = int(f["name"].removesuffix(".nc").split("_")[-1])
        if last_year >= first_year:
            out.append(f["path"])
    return out


def submit(paths: list[str], kind: str, bbox: tuple[float, float, float, float]) -> str:
    south, west, north, east = bbox
    if kind == "global-mean":
        op = {"operation": "select_bbox", "bbox": [-180, 180, -90, 90], "compute_mean": True, "output_csv": True}
    else:
        op = {"operation": "cutout_bbox", "bbox": [west, east, south, north]}
    return get_json(FILES_API, {"paths": paths, "operations": [op]})["id"]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True, help="south,west,north,east in degrees")
    parser.add_argument("--gcms", nargs="*", default=GCMS)
    parser.add_argument("--scenarios", nargs="*", default=SCENARIOS)
    parser.add_argument("--variables", nargs="*", default=REGIONAL)
    parser.add_argument("--first-year", type=int, default=1951)
    parser.add_argument("--wait", type=int, default=0, help="seconds to keep polling (0: one pass)")
    args = parser.parse_args()
    bbox = tuple(float(v) for v in args.bbox.split(","))
    args.out.mkdir(parents=True, exist_ok=True)
    jobs_file = args.out / "jobs.json"
    jobs = json.loads(jobs_file.read_text()) if jobs_file.exists() else {}

    wanted = [(g, s, "tas", "global-mean") for g in args.gcms for s in args.scenarios]
    wanted += [(g, s, v, "bbox") for g in args.gcms for s in args.scenarios for v in args.variables]
    for gcm, scenario, variable, kind in wanted:
        key = f"{gcm}_{scenario}_{variable}_{kind}"
        if key in jobs:
            continue
        # The box is part of the key through the job record: a different box needs a new out dir.
        paths = dataset_files(gcm, scenario, variable, args.first_year)
        jobs[key] = {"id": submit(paths, kind, bbox), "files": len(paths), "done": False}
        jobs_file.write_text(json.dumps(jobs, indent=1))
        print(f"submitted {key}: {len(paths)} files", flush=True)
        time.sleep(1)

    deadline = time.time() + args.wait
    while True:
        for key, job in jobs.items():
            if job["done"]:
                continue
            status = get_json(f"{FILES_API}/{job['id']}")
            if status["status"] == "finished":
                target = args.out / key
                target.mkdir(exist_ok=True)
                archive = target / "result.zip"
                urllib.request.urlretrieve(status["file_url"], archive)
                with zipfile.ZipFile(archive) as zf:
                    zf.extractall(target)
                archive.unlink()
                job["done"] = True
                jobs_file.write_text(json.dumps(jobs, indent=1))
                print(f"downloaded {key}", flush=True)
            elif status["status"] == "failed":
                print(f"FAILED {key}: {status}", flush=True)
        pending = [k for k, j in jobs.items() if not j["done"]]
        print(f"{len(jobs) - len(pending)}/{len(jobs)} done", flush=True)
        if not pending or time.time() >= deadline:
            break
        time.sleep(60)


if __name__ == "__main__":
    main()
