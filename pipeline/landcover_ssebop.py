"""Basin-mean monthly actual evapotranspiration from USGS FEWS NET SSEBop (independent check).

Format conversion only. SSEBop (Operational Simplified Surface Energy Balance; Senay et al.
2013, JAWRA 49, 577-591; Senay et al. 2020 for the global product) estimates monthly actual
ET at 0.01 degree from MODIS thermal data, reference ET and a fixed land-surface
temperature scaling; it uses no precipitation or hydrological model and is independent of
the simulation. Published by USGS FEWS NET at edcintl.cr.usgs.gov, 2003 to mid-2021;
USGS data are in the public domain. The global monthly zip files are 120 MB each, so only the
window of the catchment is read, through HTTP range requests into the zip.

For each month the script averages the pixels inside the catchment (unit labels) and writes a
CSV `year,month,et_mm` for the units of the label grid, area-weighted over the catchment.

Usage: uv run --project pipeline python -I pipeline/landcover_ssebop.py LABELS OUT.csv --years 2005-2005
"""

import argparse
import json
import pathlib
import shutil
import tempfile
import time
import urllib.request
import zipfile

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.windows import Window

BASE = "https://edcintl.cr.usgs.gov/downloads/sciweb1/shared/fews/web/global/monthly/eta/downloads/m{year}{month:02d}.zip"


def month_mean(year: int, month: int, lon: np.ndarray, lat: np.ndarray, tmp: pathlib.Path) -> float:
    """Downloads one monthly zip (about 120 MB; the server is slow), reads the catchment's
    pixels and deletes the files again."""
    url = BASE.format(year=year, month=month)
    archive = tmp / f"m{year}{month:02d}.zip"
    try:
        for attempt in range(4):
            try:
                with urllib.request.urlopen(url, timeout=300) as r, open(archive, "wb") as out:
                    shutil.copyfileobj(r, out, 1 << 22)
                zipfile.ZipFile(archive).testzip()
                break
            except (OSError, zipfile.BadZipFile):
                time.sleep(10 * (attempt + 1))
        else:
            raise OSError("download failed")
        with zipfile.ZipFile(archive) as z:
            tif = next(m for m in z.namelist() if m.lower().endswith(".tif"))
            z.extract(tif, tmp)
        path = tmp / tif
        with rasterio.open(path) as src:
            rows, cols = rasterio.transform.rowcol(src.transform, lon, lat)
            r0, r1, c0, c1 = min(rows), max(rows) + 1, min(cols), max(cols) + 1
            data = src.read(1, window=Window(c0, r0, c1 - c0, r1 - r0)).astype("float64")
            values = data[np.array(rows) - r0, np.array(cols) - c0]
        path.unlink()
    finally:
        archive.unlink(missing_ok=True)
    good = values < 250
    return float(values[good].mean()) if good.any() else float("nan")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--years", default="2003-2020")
    parser.add_argument("--stride", type=int, default=40, help="sample every Nth label cell")
    args = parser.parse_args()
    header = json.loads(args.labels.with_suffix(".json").read_text())
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    s = args.stride
    rows, cols = np.where(labels[::s, ::s] != np.uint32(0xFFFFFFFF))
    t = header["transform"]
    x = t[0] + (cols * s + 0.5) * t[1]
    y = t[3] + (rows * s + 0.5) * t[5]
    lon, lat = Transformer.from_crs(header["crs"], 4326, always_xy=True).transform(x, y)
    y0, y1 = (int(v) for v in args.years.split("-"))
    lines = ["year,month,et_mm"]
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="ssebop-"))
    for year in range(y0, y1 + 1):
        for month in range(1, 13):
            if year == 2021 and month > 6:
                break
            try:
                et = month_mean(year, month, lon, lat, tmp)
            except Exception as error:  # a missing month stays missing
                print(f"{year}-{month:02d}: {error}", flush=True)
                et = float("nan")
            print(f"{year}-{month:02d}: {et:.1f} mm", flush=True)
            lines.append(f"{year},{month},{et:.2f}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
