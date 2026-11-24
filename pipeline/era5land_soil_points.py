"""Download ERA5-Land soil temperature (levels 1-4) and snow depth as hourly point time series.

Same CDS dataset and node grid as `era5land_points.py` (`reanalysis-era5-land-timeseries`, 0.1 degree
nodes), for the nodes that the forcing download already holds (one directory `<lat>_<lon>` per
node in NODE_CACHE, so the soil record covers exactly the nodes of the catchments). Variables:
stl1..stl4 (soil temperature, K, layers 0-7, 7-28, 28-100 and 100-289 cm) and sde (snow depth, m).

Needs a CDS account, the accepted ERA5-Land licence and ~/.cdsapirc; this script never reads that
file itself. Existing nodes are skipped. A few requests run in parallel (the CDS queues them).

Usage: uv run --project pipeline python -I pipeline/era5land_soil_points.py NODE_CACHE OUT_DIR
       [--dates 1950-01-01/2023-12-31] [--workers 3] [--first PREFIX,...]
--first orders the nodes whose name starts with a prefix first (for example 47.7,47.8).
"""

import argparse
import concurrent.futures
import pathlib
import zipfile

VARIABLES = [
    "soil_temperature_level_1",
    "soil_temperature_level_2",
    "soil_temperature_level_3",
    "soil_temperature_level_4",
    "snow_depth",
]


def fetch(name: str, out: pathlib.Path, dates: str) -> str:
    import cdsapi

    lat, lon = (float(v) for v in name.split("_"))
    target = out / name
    archive = out / f"{name}.zip"
    cdsapi.Client(quiet=True).retrieve(
        "reanalysis-era5-land-timeseries",
        {
            "variable": VARIABLES,
            "location": {"longitude": lon, "latitude": lat},
            "date": [dates],
            "data_format": "netcdf",
        },
        str(archive),
    )
    partial = target.with_suffix(".part")
    with zipfile.ZipFile(archive) as zf:
        zf.extractall(partial)
    partial.rename(target)
    archive.unlink()
    return name


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("node_cache", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--dates", default="1950-01-01/2023-12-31")
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--first", default="")
    args = parser.parse_args()
    names = sorted(p.name for p in args.node_cache.iterdir() if p.is_dir() and "_" in p.name)
    first = [p for p in args.first.split(",") if p]
    names.sort(key=lambda n: (0 if any(n.startswith(p) for p in first) else 1, n))
    args.out.mkdir(parents=True, exist_ok=True)
    todo = [n for n in names if not (args.out / n).exists()]
    print(f"{len(names)} nodes, {len(todo)} to download", flush=True)
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        futures = [pool.submit(fetch, n, args.out, args.dates) for n in todo]
        for done in concurrent.futures.as_completed(futures):
            print(done.result(), "done", flush=True)


if __name__ == "__main__":
    main()
