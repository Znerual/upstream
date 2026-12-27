"""Download ERA5-Land hourly point time series for every grid node that covers a catchment.

Uses the CDS dataset `reanalysis-era5-land-timeseries`, which returns the full hourly
record of one 0.1 degree grid node per request (about 2.5 minutes and 37 MB each).
The nodes are those nearest to at least one cell of the catchment, given either as a mask
GeoTIFF or as a raw label grid from the simulation (PREFIX.json + PREFIX.bin, uint32,
2^32-1 outside).

Needs a CDS account, the accepted ERA5-Land licence and ~/.cdsapirc; this script never
reads that file itself.

Usage: uv run --project pipeline python -I pipeline/era5land_points.py CATCHMENT OUT_DIR
       (CATCHMENT: a directory with mask.tif, or a label grid prefix such as units-40/labels)
       [--dates 1950-01-01/2023-12-31] [--list] [--lattice LAT_STEP,LON_STEP] [--workers N]
`--lattice 0.2,0.3` takes the nodes of a coarser lattice (multiples of the steps, still nodes of the 0.1 degree
grid) nearest to the cells, for a country model with a few hundred nodes instead of more than a thousand
(docs/modules/country.md); export_era5land.py maps the cells with the same lattice. `--workers N` sends N
requests at a time. `--nodes FILE` takes the nodes of a file (one `lat lon` a line) instead of those of CATCHMENT.
Each node lands in OUT_DIR/<lat>_<lon>/ as the unzipped NetCDF files. Existing nodes are
skipped, so the script can be rerun after an interruption.
"""

import argparse
import json
import pathlib
import zipfile

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.transform import Affine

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


def read_catchment(catchment: pathlib.Path):
    """Mask, transform and CRS from a mask GeoTIFF directory or a raw label grid prefix."""
    if catchment.is_dir():
        with rasterio.open(catchment / "mask.tif") as src:
            return src.read(1) > 0, src.transform, src.crs
    header = json.loads(catchment.with_suffix(".json").read_text())
    labels = np.fromfile(catchment.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    return labels != 2**32 - 1, Affine.from_gdal(*header["transform"]), header["crs"]


def node_name(lat: float, lon: float, lattice: tuple[float, float] = (STEP, STEP)) -> str:
    """Name `<lat>_<lon>` of the lattice node nearest to a point (the node directory name)."""
    a, o = lattice
    return f"{round(round(lat / a) * a, 1):.1f}_{round(round(lon / o) * o, 1):.1f}"


def catchment_nodes(catchment: pathlib.Path, lattice: tuple[float, float] = (STEP, STEP)) -> list[tuple[float, float]]:
    """Return (lat, lon) of the ERA5-Land nodes (of `lattice`) nearest to the catchment cells."""
    mask, transform, crs = read_catchment(catchment)
    rows, cols = np.nonzero(mask)
    xs, ys = rasterio.transform.xy(transform, rows, cols)
    lon, lat = Transformer.from_crs(crs, 4326, always_xy=True).transform(np.asarray(xs), np.asarray(ys))
    names = {node_name(a, o, lattice) for a, o in zip(lat, lon)}
    return sorted(tuple(float(v) for v in n.split("_")) for n in names)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catchment", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--dates", default="1950-01-01/2023-12-31")
    parser.add_argument("--list", action="store_true", help="only list the nodes")
    parser.add_argument("--lattice", default=f"{STEP},{STEP}", help="node spacing LAT,LON in degrees")
    parser.add_argument("--workers", type=int, default=1)
    parser.add_argument("--nodes", type=pathlib.Path, help="file with the nodes, one `lat lon` a line")
    args = parser.parse_args()
    lattice = tuple(float(v) for v in args.lattice.split(","))
    if args.nodes:
        nodes = [(float(a), float(o)) for a, o in (line.split() for line in args.nodes.read_text().splitlines())]
    else:
        nodes = catchment_nodes(args.catchment, lattice)
    print(f"{len(nodes)} nodes", flush=True)
    if args.list:
        for node in nodes:
            print(*node)
        return

    from concurrent.futures import ThreadPoolExecutor

    import cdsapi

    def fetch(node: tuple[float, float]) -> None:
        lat, lon = node
        target = args.out / f"{lat:.1f}_{lon:.1f}"
        if target.exists():
            return
        archive = args.out / f"{lat:.1f}_{lon:.1f}.zip"
        args.out.mkdir(parents=True, exist_ok=True)
        cdsapi.Client(quiet=True, progress=False).retrieve(
            "reanalysis-era5-land-timeseries",
            {
                "variable": VARIABLES,
                "location": {"longitude": lon, "latitude": lat},
                "date": [args.dates],
                "data_format": "netcdf",
            },
            str(archive),
        )
        # Not `with_suffix`: "47.4_13.5" and "47.4_13.8" would share "47.4_13.part" between workers.
        partial = target.parent / f"{target.name}.part"
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(partial)
        partial.rename(target)
        archive.unlink()
        print(f"{lat:.1f} {lon:.1f} done", flush=True)

    with ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
        for result in [pool.submit(fetch, n) for n in nodes]:
            result.result()

if __name__ == "__main__":
    main()
