"""Download ERA5-Land hourly point time series for every grid node that covers a catchment.

Uses the CDS dataset `reanalysis-era5-land-timeseries`, which returns the full hourly
record of one 0.1 degree grid node per request (about 2.5 minutes and 37 MB each).
The nodes are those nearest to at least one terrain-model cell inside the catchment mask.

Needs a CDS account, the accepted ERA5-Land licence and ~/.cdsapirc; this script never
reads that file itself.

Usage: uv run --project pipeline python -I pipeline/era5land_points.py CATCHMENT_DIR OUT_DIR
       [--dates 1950-01-01/2023-12-31] [--list]
Each node lands in OUT_DIR/<lat>_<lon>/ as the unzipped NetCDF files. Existing nodes are
skipped, so the script can be rerun after an interruption.
"""

import argparse
import pathlib
import zipfile

import numpy as np
import rasterio
from pyproj import Transformer

VARIABLES = [
    "2m_temperature",
    "2m_dewpoint_temperature",
    "total_precipitation",
    "surface_solar_radiation_downwards",
    "10m_u_component_of_wind",
    "10m_v_component_of_wind",
    "surface_pressure",
]
STEP = 0.1


def catchment_nodes(catchment: pathlib.Path) -> list[tuple[float, float]]:
    """Return (lat, lon) of the ERA5-Land nodes nearest to the catchment cells."""
    with rasterio.open(catchment / "mask.tif") as src:
        mask = src.read(1)
        transform, crs = src.transform, src.crs
    rows, cols = np.nonzero(mask)
    xs, ys = rasterio.transform.xy(transform, rows, cols)
    lon, lat = Transformer.from_crs(crs, 4326, always_xy=True).transform(np.asarray(xs), np.asarray(ys))
    nodes = {(round(round(a / STEP) * STEP, 1), round(round(o / STEP) * STEP, 1)) for a, o in zip(lat, lon)}
    return sorted(nodes)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catchment", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--dates", default="1950-01-01/2023-12-31")
    parser.add_argument("--list", action="store_true", help="only list the nodes")
    args = parser.parse_args()
    nodes = catchment_nodes(args.catchment)
    print(f"{len(nodes)} nodes", flush=True)
    if args.list:
        for node in nodes:
            print(*node)
        return

    import cdsapi

    client = cdsapi.Client(quiet=True)
    for lat, lon in nodes:
        target = args.out / f"{lat:.1f}_{lon:.1f}"
        if target.exists():
            continue
        archive = args.out / f"{lat:.1f}_{lon:.1f}.zip"
        args.out.mkdir(parents=True, exist_ok=True)
        client.retrieve(
            "reanalysis-era5-land-timeseries",
            {
                "variable": VARIABLES,
                "location": {"longitude": lon, "latitude": lat},
                "date": [args.dates],
                "data_format": "netcdf",
            },
            str(archive),
        )
        partial = target.with_suffix(".part")
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(partial)
        partial.rename(target)
        archive.unlink()
        print(f"{lat:.1f} {lon:.1f} done", flush=True)


if __name__ == "__main__":
    main()
