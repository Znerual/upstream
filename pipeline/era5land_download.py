"""Download ERA5-Land hourly fields from the Copernicus Climate Data Store, one file per month.

Needs a CDS account, the accepted ERA5-Land licence and ~/.cdsapirc (see
https://cds.climate.copernicus.eu/how-to-api). This script never reads that file itself;
the cdsapi client does.

Usage: uv run --project pipeline python -I pipeline/era5land_download.py OUT_DIR
       --area N,W,S,E --months 1950-01:1950-12 [--variables 2m_temperature,total_precipitation]
       [--test]
--test requests one hour of 2 m temperature to check access quickly.
"""

import argparse
import calendar
import pathlib

import cdsapi

DATASET = "reanalysis-era5-land"
DEFAULT_VARIABLES = [
    "2m_temperature",
    "2m_dewpoint_temperature",
    "total_precipitation",
    "surface_solar_radiation_downwards",
    "10m_u_component_of_wind",
    "10m_v_component_of_wind",
    "surface_pressure",
]


def month_range(spec: str) -> list[tuple[int, int]]:
    start, end = spec.split(":")
    (y0, m0), (y1, m1) = (tuple(int(p) for p in s.split("-")) for s in (start, end))
    months = []
    y, m = y0, m0
    while (y, m) <= (y1, m1):
        months.append((y, m))
        y, m = (y + 1, 1) if m == 12 else (y, m + 1)
    return months


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out_dir", type=pathlib.Path)
    parser.add_argument("--area", required=True, help="N,W,S,E in degrees")
    parser.add_argument("--months", default="1950-01:1950-01")
    parser.add_argument("--variables", default=",".join(DEFAULT_VARIABLES))
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    area = [float(v) for v in args.area.split(",")]
    args.out_dir.mkdir(parents=True, exist_ok=True)
    client = cdsapi.Client()

    if args.test:
        request = {
            "variable": ["2m_temperature"],
            "year": "1950", "month": "01", "day": ["01"], "time": ["12:00"],
            "area": area, "data_format": "netcdf", "download_format": "unarchived",
        }
        client.retrieve(DATASET, request, str(args.out_dir / "test.nc"))
        return

    for year, month in month_range(args.months):
        target = args.out_dir / f"era5land-{year}-{month:02d}.nc"
        if target.exists():
            continue
        days = calendar.monthrange(year, month)[1]
        request = {
            "variable": args.variables.split(","),
            "year": str(year),
            "month": f"{month:02d}",
            "day": [f"{d:02d}" for d in range(1, days + 1)],
            "time": [f"{h:02d}:00" for h in range(24)],
            "area": area,
            "data_format": "netcdf",
            "download_format": "unarchived",
        }
        partial = target.with_suffix(".part")
        client.retrieve(DATASET, request, str(partial))
        partial.rename(target)
        print(f"{year}-{month:02d}: {target.stat().st_size / 1e6:.1f} MB", flush=True)


if __name__ == "__main__":
    main()
