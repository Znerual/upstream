"""Download the DWD HYRAS-DE daily grids and keep the cut-out of a box (docs/modules/country.md, 1.4).

HYRAS-DE (Deutscher Wetterdienst, gridded daily observations over Germany and the catchments of its rivers, CC BY 4.0):
precipitation (pr, 1 km, from 1931), daily minimum and maximum air temperature (tasmin, tasmax, 1 km, from 1951),
relative humidity (hurs, 1 km, from 1951) and global radiation (rsds, 5 km, 1951 to 2020). The open-data server offers
whole yearly files of Germany only (60 to 150 MB each), so every file is streamed to a temporary file, cut to the box
(plus a margin) and stored compressed; the national file is deleted. One version per variable for all years (the
newest complete series: v6-0, radiation v3-1), so a series does not change its interpolation in the middle.

Format conversion only, no values change (the integer packing of the files is kept).

Usage: uv run --project pipeline python -I pipeline/hyras_download.py OUT --bbox LAT0,LON0,LAT1,LON1
       [--years 1950-2023] [--variables pr,tasmin,tasmax,hurs,rsds] [--workers 4]
Writes OUT/<variable>/<variable>_<year>.nc and OUT/SOURCE.txt; skips files that exist.
"""

import argparse
import concurrent.futures
import pathlib
import tempfile
import urllib.request

import numpy as np
import xarray as xr
from pyproj import Transformer

BASE = "https://opendata.dwd.de/climate_environment/CDC/grids_germany/daily/hyras_de"
# Folder, file name pattern, first and last year of each variable (version fixed for all years).
VARIABLES = {
    "pr": ("precipitation", "pr_hyras_1_{year}_v6-0_de.nc", 1931, 2024),
    "tasmin": ("air_temperature_min", "tasmin_hyras_1_{year}_v6-0_de.nc", 1951, 2024),
    "tasmax": ("air_temperature_max", "tasmax_hyras_1_{year}_v6-0_de.nc", 1951, 2024),
    "hurs": ("humidity", "hurs_hyras_1_{year}_v6-0_de.nc", 1951, 2024),
    "rsds": ("radiation_global", "rsds_hyras_5_{year}_v3-1_de.nc", 1951, 2020),
}
MARGIN_M = 10_000.0
SOURCE = """DWD HYRAS-DE daily grids (Deutscher Wetterdienst, Climate Data Center)
Server: {base}
Variables and files: {files}
Cut to the box {bbox} (lat0, lon0, lat1, lon1) plus {margin:.0f} km, by pipeline/hyras_download.py.

Licence (file attribute `license`): "The HYRAS data, produced by DWD, is licensed under a Creative Commons Attribution
4.0 International License (CC BY 4.0)".
Terms of use of the open-data server (https://opendata.dwd.de/climate_environment/CDC/Terms_of_use.txt, status May
2024): "The Creative Commons BY 4.0 - Licence "CC BY 4.0" apply. For detailed information see https://www.dwd.de/copyright"
CC BY 4.0 allows commercial use with attribution. Attribution: Deutscher Wetterdienst (DWD), HYRAS-DE.
References: Razafimaharo, C., Krähenmann, S., Höpp, S., Rauthe, M., Deutschländer, T. (2020): New high-resolution
gridded dataset of daily mean, minimum, and maximum temperature and relative humidity for Central Europe (HYRAS).
Theoretical and Applied Climatology 142, 1531-1553; Rauthe, M., Steiner, H., Riediger, U., Mazurkiewicz, A., Gratzki, A.
(2013): A Central European precipitation climatology - Part I: Generation and validation of a high-resolution gridded
daily data set (HYRAS). Meteorologische Zeitschrift 22, 235-256.
"""


def box_xy(bbox: list[float], crs: str) -> tuple[float, float, float, float]:
    """The box in the projected coordinates of the files, with the margin."""
    lat0, lon0, lat1, lon1 = bbox
    lons = np.concatenate([np.linspace(lon0, lon1, 50), np.full(50, lon1), np.linspace(lon1, lon0, 50), np.full(50, lon0)])
    lats = np.concatenate([np.full(50, lat0), np.linspace(lat0, lat1, 50), np.full(50, lat1), np.linspace(lat1, lat0, 50)])
    x, y = Transformer.from_crs(4326, crs, always_xy=True).transform(lons, lats)
    return x.min() - MARGIN_M, x.max() + MARGIN_M, y.min() - MARGIN_M, y.max() + MARGIN_M


def fetch(var: str, year: int, out: pathlib.Path, bbox: list[float]) -> str:
    folder, pattern, _, _ = VARIABLES[var]
    target = out / var / f"{var}_{year}.nc"
    if target.exists():
        return f"{target.name}: present"
    name = pattern.format(year=year)
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=out, suffix=".nc") as tmp:
        with urllib.request.urlopen(f"{BASE}/{folder}/{name}", timeout=600) as response:
            while block := response.read(1 << 22):
                tmp.write(block)
        tmp.flush()
        with xr.open_dataset(tmp.name, engine="h5netcdf", mask_and_scale=False, decode_times=False) as ds:
            x0, x1, y0, y1 = box_xy(bbox, "EPSG:3035")
            cut = ds.sel(x=slice(x0, x1), y=slice(y0, y1)).load()
        cut.attrs["source_file"] = name
        cut.attrs["cut_box"] = f"{bbox} plus {MARGIN_M / 1000:.0f} km"
        encoding = {v: {"zlib": True, "complevel": 4} for v in cut.data_vars if cut[v].ndim == 3}
        partial = target.with_suffix(".part")
        cut.to_netcdf(partial, engine="h5netcdf", encoding=encoding)
        partial.rename(target)
    return f"{target.name}: {cut.sizes['y']} x {cut.sizes['x']} cells"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True, help="lat0,lon0,lat1,lon1")
    parser.add_argument("--years", default="1950-2023")
    parser.add_argument("--variables", default=",".join(VARIABLES))
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    bbox = [float(v) for v in args.bbox.split(",")]
    y0, y1 = (int(v) for v in args.years.split("-"))
    variables = args.variables.split(",")
    args.out.mkdir(parents=True, exist_ok=True)
    files = ", ".join(f"{v}: {BASE}/{VARIABLES[v][0]}/{VARIABLES[v][1]}" for v in variables)
    (args.out / "SOURCE.txt").write_text(SOURCE.format(base=BASE, files=files, bbox=bbox, margin=MARGIN_M / 1000))
    jobs = [(v, y) for v in variables for y in range(y0, y1 + 1) if VARIABLES[v][2] <= y <= VARIABLES[v][3]]
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        for line in pool.map(lambda j: fetch(j[0], j[1], args.out, bbox), jobs):
            print(line, flush=True)


if __name__ == "__main__":
    main()
