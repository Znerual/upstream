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

Usage: uv run --project pipeline python -I pipeline/landcover_ssebop.py LABELS OUT.csv --years 2003-2020
"""

import argparse
import io
import json
import pathlib
import urllib.request
import zipfile

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.windows import Window

BASE = "https://edcintl.cr.usgs.gov/downloads/sciweb1/shared/fews/web/global/monthly/eta/downloads/m{year}{month:02d}.zip"


class HttpFile(io.RawIOBase):
    """Seekable read-only view of a remote file through HTTP range requests."""

    def __init__(self, url):
        self.url, self.pos = url, 0
        self.size = int(urllib.request.urlopen(urllib.request.Request(url, method="HEAD")).headers["Content-Length"])

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.pos

    def seek(self, offset, whence=0):
        self.pos = {0: offset, 1: self.pos + offset, 2: self.size + offset}[whence]
        return self.pos

    def readinto(self, buffer):
        if not len(buffer) or self.pos >= self.size:
            return 0
        end = min(self.pos + len(buffer), self.size) - 1
        data = urllib.request.urlopen(
            urllib.request.Request(self.url, headers={"Range": f"bytes={self.pos}-{end}"})
        ).read()
        buffer[: len(data)] = data
        self.pos += len(data)
        return len(data)


def month_mean(year: int, month: int, lon: np.ndarray, lat: np.ndarray) -> float:
    url = BASE.format(year=year, month=month)
    members = zipfile.ZipFile(HttpFile(url)).namelist()
    tif = next(m for m in members if m.lower().endswith(".tif"))
    with rasterio.open(f"/vsizip//vsicurl/{url}/{tif}") as src:
        rows, cols = rasterio.transform.rowcol(src.transform, lon, lat)
        r0, r1, c0, c1 = min(rows), max(rows) + 1, min(cols), max(cols) + 1
        data = src.read(1, window=Window(c0, r0, c1 - c0, r1 - r0)).astype("float64")
        values = data[np.array(rows) - r0, np.array(cols) - c0]
        nodata = src.nodata
    good = values < 250 if nodata is None else (values != nodata) & (values < 250)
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
    for year in range(y0, y1 + 1):
        for month in range(1, 13):
            if year == 2021 and month > 6:
                break
            try:
                et = month_mean(year, month, lon, lat)
            except Exception as error:  # a missing month stays missing
                print(f"{year}-{month:02d}: {error}", flush=True)
                et = float("nan")
            print(f"{year}-{month:02d}: {et:.1f} mm", flush=True)
            lines.append(f"{year},{month},{et:.2f}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
