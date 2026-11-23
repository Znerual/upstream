"""Monthly ERA5-Land evapotranspiration for a box, as an independent check of simulated ET.

Downloads `total_evaporation` from the ERA5-Land monthly means (Copernicus CDS dataset
reanalysis-era5-land-monthly-means; Munoz Sabater 2019, doi:10.24381/cds.68d2bb30; licence
Copernicus, free with attribution). ERA5-Land is a land-surface model (HTESSEL) run with ERA5
forcing and its own vegetation map, 9 km; it shares no code or calibration with this simulation.
Needs a CDS account and ~/.cdsapirc, which this script never reads (the cdsapi client does).
Writes CSV year,month,et_mm: mean over the box, evapotranspiration positive, mm per month.

Usage: uv run --project pipeline python -I pipeline/landcover_era5land_et.py OUT.csv --area N,W,S,E --years 1991-2020
"""

import argparse
import calendar
import pathlib
import tempfile

import cdsapi
import numpy as np
import xarray as xr


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--area", required=True)
    parser.add_argument("--years", default="1991-2020")
    args = parser.parse_args()
    y0, y1 = (int(v) for v in args.years.split("-"))
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="era5et-"))
    target = tmp / "et.nc"
    cdsapi.Client().retrieve(
        "reanalysis-era5-land-monthly-means",
        {
            "product_type": "monthly_averaged_reanalysis",
            "variable": ["total_evaporation"],
            "year": [str(y) for y in range(y0, y1 + 1)],
            "month": [f"{m:02d}" for m in range(1, 13)],
            "time": "00:00",
            "area": [float(v) for v in args.area.split(",")],
            "data_format": "netcdf",
            "download_format": "unarchived",
        },
        str(target),
    )
    ds = xr.open_dataset(target)
    var = ds["e"]
    time = "valid_time" if "valid_time" in ds.coords else "time"
    lines = ["year,month,et_mm"]
    for t in ds[time].values:
        stamp = np.datetime64(t)
        year, month = int(str(stamp)[:4]), int(str(stamp)[5:7])
        mean = float(var.sel({time: t}).mean())
        # Monthly means of the accumulated hourly flux are in m per day, negative upward.
        lines.append(f"{year},{month},{-mean * calendar.monthrange(year, month)[1] * 1000.0:.2f}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n")
    target.unlink()
    tmp.rmdir()


if __name__ == "__main__":
    main()
