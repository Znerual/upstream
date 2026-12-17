"""Downloads the response of the regional climate to a weaker Atlantic overturning circulation (AMOC).

Two open data sets (both CC BY 4.0), read with HTTP range requests so that only the needed members and
months of the archives are transferred (the four default models: about 1.5 GB instead of 45 GB):

- NAHosMIP, monthly surface air temperature and precipitation v3 (Jackson et al. 2023, Geoscientific Model
  Development 16, 1975-1995; doi:10.5281/zenodo.14884357): CMIP6 models, `piControl` and `u03-hos` (0.3 Sv of
  fresh water over the North Atlantic, pre-industrial greenhouse gases). Writes
  `OUT/<model>/{control,hosing}.csv` with the columns `year,month,gmt_k,tas_k,pr_kgm2s`: the area-weighted global
  mean temperature and the area-weighted box means; `year` counts from the start of the hosing (the control runs
  in parallel), control years 1 to `--control-years`, hosing years `--hosing-from` to `--years`. `OUT/amoc.csv`:
  `model,experiment,year,sv`, the annual maximum of the stream function at 26.5 N.
- CESM1 (van Westen, van der Wiel, Falkena and Selten 2025, Hydrology and Earth System Sciences 29, 6607-6630;
  doi:10.5281/zenodo.16905376): eight equilibrium runs, the circulation on or collapsed, with pre-industrial,
  RCP4.5 and RCP8.5 forcing. The archive holds the means of the whole year and of April to September. Writes
  `OUT/cesm1.csv`: `run,half_year,tas_k,pr_mm_day,rh,sw_wm2,wind_ms` (means of 100 years) and `sv`.

EC-Earth3 of NAHosMIP is left out: its archives are compressed as a whole, so nothing can be read without the
complete 3.6 GB. CESM2, HadGEM3-GC31-MM and MPI-ESM1-2-HR can be named with `--models`; their finer grids are several
GB more, and two of them are of a family that the default models hold. Nothing here is fitted: the pattern comes from `upstream-cli climate amoc`.

Usage: uv run --project pipeline python -I pipeline/amoc_download.py OUT_DIR --bbox S,W,N,E [--margin 1.0]
         [--years 100] [--control-years 100] [--hosing-from 51] [--workers 3] [--models NAME ...]
"""

import argparse
import collections
import concurrent.futures
import csv
import io
import pathlib
import re
import struct
import tarfile
import threading
import time
import urllib.error
import urllib.request
import zipfile

import numpy as np
import xarray as xr

NAHOSMIP, CESM1 = "14884357", "16905376"
# Archive names of the two variables; None where the archive has no member suffix.
MODELS = {"CESM2": "", "CanESM5": "_r1i1p2f1_gn", "HadGEM3-GC31-LL": "_r1i1p1f1_gn", "HadGEM3-GC31-MM": "_r1i1p1f1_gn",
          "IPSL-CM6A-LR": "_r1i1p1f1_gn", "MPI-ESM1-2-LR": "", "MPI-ESM1-2-HR": ""}
EXPERIMENTS = {"control": "piControl", "hosing": "u03-hos"}
# Run folders of the CESM1 archive: name, circulation state, forcing (Table 1 of the paper).
CESM_RUNS = {"pi_on_18": "CESM_0600_PI", "pi_off_18": "CESM_3800_PI", "pi_on_45": "CESM_1500_PI",
             "pi_off_45": "CESM_2900_PI", "rcp45_on_18": "CESM_0600_RCP45", "rcp45_off_45": "CESM_1500_RCP45",
             "rcp85_off_18": "CESM_0600_RCP85", "rcp85_off_45": "CESM_1500_RCP85"}
DEFAULT_MODELS = ["CanESM5", "HadGEM3-GC31-LL", "IPSL-CM6A-LR", "MPI-ESM1-2-LR"]
BLOCK = 4 << 20
KEPT_BLOCKS = 4


class Remote(io.RawIOBase):
    """A file on a server, read in blocks with range requests."""

    total = 0
    lock = threading.Lock()

    def __init__(self, record: str, name: str, block: int = BLOCK):
        self.url = f"https://zenodo.org/api/records/{record}/files/{name}/content"
        self.block, self.position = block, 0
        self.blocks: collections.OrderedDict[int, bytes] = collections.OrderedDict()
        with self._open(urllib.request.Request(self.url, method="HEAD")) as answer:
            self.size = int(answer.headers["Content-Length"])

    def _open(self, request):
        for attempt in range(8):
            try:
                return urllib.request.urlopen(request, timeout=120)
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                if attempt == 7:
                    raise
                time.sleep(5 * (attempt + 1))
        raise AssertionError("unreachable")

    def readable(self):
        return True

    def seekable(self):
        return True

    def tell(self):
        return self.position

    def seek(self, offset, whence=0):
        self.position = offset + {0: 0, 1: self.position, 2: self.size}[whence]
        return self.position

    def _block(self, k: int) -> bytes:
        if k in self.blocks:
            self.blocks.move_to_end(k)
            return self.blocks[k]
        first, last = k * self.block, min((k + 1) * self.block, self.size) - 1
        for attempt in range(8):
            try:
                with self._open(urllib.request.Request(self.url, headers={"Range": f"bytes={first}-{last}"})) as answer:
                    if answer.status != 206:
                        raise SystemExit(f"{self.url}: no range requests ({answer.status})")
                    data = answer.read()
                if len(data) == last - first + 1:
                    break
            except (OSError, TimeoutError):
                pass
            time.sleep(5 * (attempt + 1))
        else:
            raise SystemExit(f"{self.url}: bytes {first} to {last} cannot be read")
        with Remote.lock:
            Remote.total += len(data)
        self.blocks[k] = data
        if len(self.blocks) > KEPT_BLOCKS:
            self.blocks.popitem(last=False)
        return data

    def readinto(self, buffer):
        want = min(len(buffer), self.size - self.position)
        done = 0
        while done < want:
            k, offset = divmod(self.position + done, self.block)
            part = self._block(k)[offset:offset + want - done]
            buffer[done:done + len(part)] = part
            done += len(part)
        self.position += done
        return done


def box_of(ds, bbox, margin):
    """The cells within the box widened by `margin` degrees (latitudes may run either way)."""
    south, west, north, east = bbox
    lon = (ds["lon"] + 180) % 360 - 180
    inside = (ds["lat"] >= south - margin) & (ds["lat"] <= north + margin)
    return ds.isel(lat=np.flatnonzero(inside), lon=np.flatnonzero((lon >= west - margin) & (lon <= east + margin)))


def mean_of(da):
    return da.weighted(np.cos(np.deg2rad(da["lat"]))).mean(("lat", "lon"))


def months(model: str, variable: str, experiment: str, years: range, bbox, margin):
    """`{(year, month): (global mean, box mean)}` of one run; the years count from its first file's first year."""
    archive = Remote(NAHOSMIP, f"{variable}_Amon_{model}{MODELS[model]}.tar")
    heads = Remote(NAHOSMIP, f"{variable}_Amon_{model}{MODELS[model]}.tar", 4096)
    with tarfile.open(fileobj=heads, mode="r:") as tar:
        members = [(m.name, m.offset_data, m.size) for m in tar.getmembers()
                   if m.isfile() and f"_{experiment}" in m.name and "/._" not in m.name and m.name.endswith(".nc")]
    out, cells, start = {}, 0, None
    # The names end with the first and last month, so the order of the names is the order of time.
    for name, offset, size in sorted(members, key=lambda m: (re.findall(r"_(\d{5,7})-", m[0]) or [""])[-1]):
        n, load = opened(Part(archive, offset, size), variable)
        first = 0 if start is None else start
        steps = np.arange(n) + first
        take = np.flatnonzero((steps // 12 + 1 >= years[0]) & (steps // 12 + 1 <= years[-1]))
        start = first + n
        if take.size == 0:
            continue
        for k in np.array_split(take, max(1, take.size // 120)):
            field = load(k)
            sub = box_of(field, bbox, margin)
            cells = sub.sizes["lat"] * sub.sizes["lon"]
            for s, g, b in zip(steps[k], mean_of(field).values, mean_of(sub).values):
                out[(int(s) // 12 + 1, int(s) % 12 + 1)] = (float(g), float(b))
    if len(out) != 12 * len(years):
        raise SystemExit(f"{model} {variable} {experiment}: {len(out)} months, expected {12 * len(years)}")
    return out, cells


class Part(io.RawIOBase):
    """A byte range of a file as a file of its own."""

    def __init__(self, whole, offset, size):
        self.whole, self.offset, self.size, self.position = whole, offset, size, 0

    def readable(self):
        return True

    def seekable(self):
        return True

    def tell(self):
        return self.position

    def seek(self, offset, whence=0):
        self.position = offset + {0: 0, 1: self.position, 2: self.size}[whence]
        return self.position

    def readinto(self, buffer):
        want = min(len(buffer), self.size - self.position)
        if want <= 0:
            return 0
        self.whole.seek(self.offset + self.position)
        done = self.whole.readinto(memoryview(buffer)[:want])
        self.position += done
        return done


def classic(part, variable):
    """`variable` of a classic netCDF file (CDF-1 or CDF-2) whose months are records, read month by month: the
    libraries read every record of such a file. Layout: netCDF classic format specification of Unidata."""
    def number(code=">i"):
        return struct.unpack(code, part.read(struct.calcsize(code)))[0]

    def name():
        n = number()
        return part.read(n + -n % 4)[:n].decode()

    def attributes():
        number()
        for _ in range(number()):
            name()
            size = {1: 1, 2: 1, 3: 2, 4: 4, 5: 4, 6: 8}[number()] * number()
            part.seek(size + -size % 4, 1)

    offset = ">q" if part.read(4)[3] == 2 else ">i"
    records = number()
    number()
    dims = [(name(), number()) for _ in range(number())]
    attributes()
    number()
    found = {}
    for _ in range(number()):
        key, shape = name(), [dims[number()] for _ in range(number())]
        attributes()
        found[key] = (shape, {5: ">f4", 6: ">f8"}.get(number()), number(), number(offset))
    stride = sum(size for shape, _, size, _ in found.values() if shape and shape[0][1] == 0)

    def read(key, first=0, count=1):
        shape, kind, _, begin = found[key]
        sizes = [n for _, n in shape if n]
        rows = []
        for k in range(first, first + count):
            part.seek(begin + k * stride)
            rows.append(np.frombuffer(part.read(int(np.prod(sizes)) * int(kind[-1])), kind).reshape(sizes).astype(float))
        return np.stack(rows)

    axes = {"lat": read("lat")[0], "lon": read("lon")[0]}
    return records, lambda steps: xr.DataArray(read(variable, int(steps[0]), len(steps)), dims=("time", "lat", "lon"), coords=axes)


def opened(part, variable):
    """Number of months of a file and a function that loads consecutive ones."""
    start = part.read(3)
    part.seek(0)
    if start == b"CDF":
        return classic(io.BufferedReader(part, 1 << 16), variable)
    ds = xr.open_dataset(part, engine="h5netcdf", decode_times=False)
    return ds.sizes["time"], lambda steps: ds[variable].isel(time=steps).load()


def fetch(model, experiment, years, out, bbox, margin):
    target = out / model / f"{experiment}.csv"
    if target.exists():
        return f"{model} {experiment}: kept"
    tas, cells = months(model, "tas", EXPERIMENTS[experiment], years, bbox, margin)
    pr, _ = months(model, "pr", EXPERIMENTS[experiment], years, bbox, margin)
    target.parent.mkdir(parents=True, exist_ok=True)
    with open(target.with_suffix(".tmp"), "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["year", "month", "gmt_k", "tas_k", "pr_kgm2s"])
        w.writerows([y, m, f"{g:.4f}", f"{t:.4f}", f"{pr[(y, m)][1]:.6e}"] for (y, m), (g, t) in sorted(tas.items()))
    target.with_suffix(".tmp").rename(target)
    return f"{model} {experiment}: {len(years)} years, {cells} cells"


def overturning(out: pathlib.Path) -> None:
    """The annual overturning at 26.5 N of every model and run."""
    remote = Remote(NAHOSMIP, "M26.tar", 1 << 20)
    rows = []
    with tarfile.open(fileobj=remote, mode="r:") as tar:
        for member in tar.getmembers():
            model = member.name.split("M26_")[-1].removesuffix(".nc").replace("GC3-1", "GC31-")
            with xr.open_dataset(io.BytesIO(tar.extractfile(member).read()), decode_times=False) as ds:
                for experiment, prefix in {"control": "con_", "hosing": "hos_"}.items():
                    found = [v for v in ds.data_vars if v.startswith(prefix)]
                    if len(found) != 1:
                        raise SystemExit(f"{model}: {prefix} matches {found} of {list(ds.data_vars)}")
                    values = np.asarray(ds[found[0]].values, dtype=float).ravel()
                    rows += [[model, experiment, y, f"{v:.3f}"] for y, v in enumerate(values, 1) if abs(v) < 1e3]  # fill 1e36
    with open(out / "amoc.csv", "w", newline="") as handle:
        csv.writer(handle).writerows([["model", "experiment", "year", "sv"], *rows])


def cesm1(out: pathlib.Path, bbox, margin) -> None:
    remote = Remote(CESM1, "AMOC-Hydroclimate.zip", 8 << 20)
    rows = []
    with zipfile.ZipFile(remote) as archive:
        def dataset(run, path):
            return xr.open_dataset(io.BytesIO(archive.read(f"Data/{run}/{path}")), engine="h5netcdf", decode_times=False)
        for name, run in CESM_RUNS.items():
            with dataset(run, "Ocean/AMOC_transport_depth_0-1000m.nc") as ds:
                sv = float(ds["Transport"].values[-100:].mean())
            part = {}
            for key, span in {"year": "1-12", "summer": "4-9"}.items():
                with dataset(run, f"Atmosphere/PREC_POT_EVAP_fields_month_{span}.nc") as ds:
                    part[key] = mean_of(box_of(ds, bbox, margin)).mean("time").load()
            # The two halves of the year have the same weight in the annual mean (183 and 182 days).
            part["winter"] = 2.0 * part["year"] - part["summer"]
            for key, d in part.items():
                t, dew = float(d["TEMP_2m"]), float(d["TEMP_dew_2m"])
                if max(abs(t), abs(dew)) > 100.0:
                    raise SystemExit(f"{name}: temperatures are expected in degrees C (the files label them K)")
                vapour = [np.exp(17.27 * x / (x + 237.3)) for x in (dew, t)]
                rows.append([name, key, f"{t + 273.15:.3f}", f"{float(d['PREC']):.4f}", f"{vapour[0] / vapour[1]:.4f}",
                             f"{float(d['SW']):.2f}", f"{float(d['U10']):.3f}", f"{sv:.2f}"])
    with open(out / "cesm1.csv", "w", newline="") as handle:
        csv.writer(handle).writerows([["run", "half_year", "tas_k", "pr_mm_day", "rh", "sw_wm2", "wind_ms", "sv"], *rows])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--margin", type=float, default=1.0)
    parser.add_argument("--years", type=int, default=100)
    parser.add_argument("--control-years", type=int, default=100)
    parser.add_argument("--hosing-from", type=int, default=51)
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--models", nargs="*", default=DEFAULT_MODELS, choices=list(MODELS))
    args = parser.parse_args()
    bbox = tuple(float(v) for v in args.bbox.split(","))
    args.out.mkdir(parents=True, exist_ok=True)
    if not (args.out / "amoc.csv").exists():
        overturning(args.out)
    if not (args.out / "cesm1.csv").exists():
        cesm1(args.out, bbox, args.margin)
    spans = {"control": range(1, args.control_years + 1), "hosing": range(args.hosing_from, args.years + 1)}
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        jobs = [pool.submit(fetch, m, e, spans[e], args.out, bbox, args.margin) for m in args.models for e in EXPERIMENTS]
        for job in concurrent.futures.as_completed(jobs):
            print(f"{job.result()} ({Remote.total / 1e6:.0f} MB read)", flush=True)


if __name__ == "__main__":
    main()
